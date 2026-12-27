import Foundation
import ChaozCore
import WebKit
@testable import ChaozEditor
import Testing

/// The page loads again after its web content process ended, as iOS ends it under memory
/// pressure (F110), and keeps the text, the selection, and the outline. Run with --no-parallel.
@MainActor
@Suite(.serialized) struct RestoreTests {
    func until(_ condition: () -> Bool, seconds: Double = 10) -> Bool {
        let end = Date().addingTimeInterval(seconds)
        while !condition() && Date() < end { RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.002)) }
        return condition()
    }

    /// Ends the web content process with SIGKILL, as the system does under memory pressure. The
    /// process id is a private key of WebKit: tests only. (_killWebContentProcess of WebKit does
    /// not tell the navigation delegate.) On a device, the sandbox does not let the app end a
    /// different process: then the test makes the call of the system to the navigation delegate,
    /// and the page loads again with no state, as after a real end.
    func kill(_ e: WebEditor) -> Bool {
        let pid = (e.webView.value(forKey: "_webProcessIdentifier") as? NSNumber)?.int32Value ?? 0
        if pid <= 0 || Darwin.kill(pid, SIGKILL) != 0 {
            e.webView.navigationDelegate?.webViewWebContentProcessDidTerminate?(e.webView)
        }
        return until { e.restarts == 1 }
    }

    @Test func theTextAndTheSelectionComeBack() async {
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor as! WebEditor
            e.open("hello world", at: 0)
            e.selection = EditorSelection(location: 6, length: 5)
            _ = e.takeChanges()
            #expect(kill(e), "the page loads again")
            #expect(e.text == "hello world")
            #expect(e.selection == EditorSelection(location: 6, length: 5))
            // The page has the text and the selection: the typed text replaces "world".
            e.simulate(.type("there"))
            #expect(e.text == "hello there")
            // The changes after the restart apply to the text from before it.
            let copy = NSMutableString(string: "hello world")
            for c in e.takeChanges() { copy.replaceCharacters(in: NSRange(location: c.at, length: c.delete), with: c.insert) }
            #expect(copy as String == "hello there")
        }
    }

    final class Owner: WebOutlineDelegate {
        let store: ChaozStore
        let note: String
        init(_ store: ChaozStore, _ note: String) {
            self.store = store
            self.note = note
        }
        func outlineEdit(_ steps: String) throws -> [String] { try store.outlineEdit(steps: steps) }
        func outlineRows() -> String? { try? store.outlineJson(id: note) }
        func outlineChanged() {}
        func outlineFailed(_ message: String) {}
        func outlineOpen(_ id: String) {}
    }

    @Test func theOutlineComesBack() async throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("outline.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Packing")
        _ = try store.outlineEdit(steps: #"[["create","last","\#(note)","shirts",""],["create","last","\#(note)","socks",""]]"#)
        await onRunLoop {
            let h = Host()
            defer { h.close() }
            let e = h.editor as! WebEditor
            let owner = Owner(store, note)
            e.outlineDelegate = owner
            e.openOutline(try! store.outlineJson(id: note))
            #expect(e.outlineSnapshot()?["lines"] as? [String] == ["shirts", "socks"])
            #expect(kill(e), "the page loads again")
            #expect(e.showsOutline)
            #expect(e.outlineSnapshot()?["lines"] as? [String] == ["shirts", "socks"])
        }
    }
}
