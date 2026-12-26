#if os(iOS)
import UIKit
import ChaozCore
@testable import ChaozEditor
import Testing

/// The bar of outline commands above the keyboard of iOS (F110, ADR-048). Run with --no-parallel.
@MainActor
@Suite(.serialized) struct OutlineBarTests {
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

    func until(_ condition: () -> Bool, seconds: Double = 5) -> Bool {
        let end = Date().addingTimeInterval(seconds)
        while !condition() && Date() < end { RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.002)) }
        return condition()
    }

    @Test func theBarShowsWithAnOutlineAndItsButtonsChangeTheStore() async throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("outline.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Packing")
        _ = try store.outlineEdit(steps: #"[["create","last","\#(note)","shirts",""],["create","last","\#(note)","socks",""]]"#)
        await onRunLoop {
            let h = Host(size: CGSize(width: 390, height: 844))
            defer { h.close() }
            let e = h.editor as! WebEditor
            let owner = Owner(store, note)
            e.outlineDelegate = owner
            e.open("a text note", at: 0)
            #expect(e.outlineBar.isHidden, "a text note has the format bar of the page")
            e.openOutline(try! store.outlineJson(id: note))
            #expect(!e.outlineBar.isHidden)
            h.window.layoutIfNeeded()
            #expect(e.outlineBar.frame.height == 44)
            #expect(e.webView.frame.maxY <= e.outlineBar.frame.minY, "the bar does not cover the outline")
            #expect(OutlineBar.commands.allSatisfy { e.outlineBar.button($0.name) != nil })

            // socks: down, then the button Indent moves it under shirts, in the page and the store.
            e.outlineCommand("down")
            e.outlineBar.button("indent")!.sendActions(for: .touchUpInside)
            #expect(until { e.outlineSnapshot()?["lines"] as? [String] == ["shirts", "  socks"] })
            let rows = try! JSONSerialization.jsonObject(with: Data(try! store.outlineJson(id: note).utf8)) as! [[String]]
            let socks = rows.first { $0[2] == "socks" }!
            let shirts = rows.first { $0[2] == "shirts" }!
            #expect(socks[1] == shirts[0], "socks is a child of shirts in the store")

            e.outlineBar.button("outdent")!.sendActions(for: .touchUpInside)
            #expect(until { e.outlineSnapshot()?["lines"] as? [String] == ["shirts", "socks"] })

            e.closeOutline()
            #expect(e.outlineBar.isHidden)
        }
    }
}
#endif
