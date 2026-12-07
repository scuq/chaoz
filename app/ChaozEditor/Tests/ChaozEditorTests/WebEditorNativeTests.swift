import AppKit
import WebKit
@testable import ChaozEditor
import Testing

/// The WebEditor of F065 through the input path of AppKit, not through the page: key events,
/// the marked text of an input method, Edit › Undo, a picture of the editor, and the
/// accessibility tree. Run with CHAOZ_EDITOR_ENGINE=web and --no-parallel.
@MainActor
@Suite(.enabled(if: engine == "web"), .serialized) struct WebEditorNativeTests {
    /// Runs the main run loop until `condition` is true or 5 seconds pass.
    func until(_ condition: () -> Bool) -> Bool {
        let end = Date().addingTimeInterval(5)
        while !condition() && Date() < end { RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.005)) }
        return condition()
    }

    func host(_ text: String, at: Int) -> (Host, WebEditor) {
        let h = Host(makeEditor(), size: NSSize(width: 700, height: 500))
        let e = h.editor as! WebEditor
        e.open(text, at: at)
        h.window.makeKeyAndOrderFront(nil)
        e.focus()
        return (h, e)
    }

    func key(_ e: WebEditor, _ chars: String, code: UInt16 = 0, flags: NSEvent.ModifierFlags = []) {
        for type in [NSEvent.EventType.keyDown, .keyUp] {
            let ev = NSEvent.keyEvent(with: type, location: .zero, modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime,
                                      windowNumber: e.webView.window!.windowNumber, context: nil, characters: chars,
                                      charactersIgnoringModifiers: chars, isARepeat: false, keyCode: code)!
            e.webView.window!.sendEvent(ev)
        }
    }

    @Test func keyEventsTypeAndEditUndoTakesThemBack() async {
        await onRunLoop {
            let (h, e) = host("start", at: 5)
            defer { h.close() }
            print("native: first responder is the web view:", h.window.firstResponder === e.webView || (h.window.firstResponder as? NSView)?.isDescendant(of: e.webView) == true)
            for ch in " typed" { key(e, String(ch)) }
            let typed = until { e.text == "start typed" }
            print("native: key events ->", e.text.debugDescription)
            #expect(typed)
            #expect(apply(e.takeChanges(), to: "start") == e.text)
            // Return in a list continues the list, through a real key event.
            e.open("- one", at: 5)
            key(e, "\r", code: 36)
            _ = until { e.text != "- one" }
            print("native: return ->", e.text.debugDescription)
            #expect(e.text == "- one\n- ")
            // Edit › Undo goes through the responder chain of the window, as the menu sends it.
            // WebKit gives it to the page as the input "historyUndo", which CodeMirror takes.
            // The test window is not the key window, so the chain starts at its first responder.
            _ = h.window.firstResponder?.tryToPerform(Selector(("undo:")), with: nil)
            let undone = until { e.text == "- one" }
            print("native: Edit › Undo ->", e.text.debugDescription)
            #expect(undone)
            _ = h.window.firstResponder?.tryToPerform(Selector(("redo:")), with: nil)
            _ = until { e.text != "- one" }
            print("native: Edit › Redo ->", e.text.debugDescription)
            #expect(e.text == "- one\n- ")
        }
    }

    @Test func anInputMethodComposesAndCommits() async {
        await onRunLoop {
            let (h, e) = host("note: ", at: 6)
            defer { h.close() }
            guard let client = e.webView as? any NSTextInputClient else {
                Issue.record("WKWebView is no NSTextInputClient")
                return
            }
            // As a Japanese input method: marked text that grows, then the chosen text.
            client.setMarkedText("に", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
            client.setMarkedText("にほ", selectedRange: NSRange(location: 2, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
            client.setMarkedText("にほん", selectedRange: NSRange(location: 3, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
            _ = until { e.text.contains("にほん") }
            print("native: marked ->", e.text.debugDescription, "hasMarkedText", client.hasMarkedText())
            client.insertText("日本", replacementRange: NSRange(location: NSNotFound, length: 0))
            let done = until { e.text == "note: 日本" }
            print("native: committed ->", e.text.debugDescription, "hasMarkedText", client.hasMarkedText())
            #expect(done)
            #expect(apply(e.takeChanges(), to: "note: ") == e.text, "the splices end with the committed text")
            // The candidate window goes next to the cursor. Input methods ask WKWebView with the
            // asynchronous form of firstRect (NSTextInputClient_Async); the synchronous form gives
            // an empty rectangle.
            let sync = client.firstRect(forCharacterRange: NSRange(location: 8, length: 0), actualRange: nil)
            var rect = NSRect.zero
            var got = false
            let sel = NSSelectorFromString("firstRectForCharacterRange:completionHandler:")
            if e.webView.responds(to: sel) {
                typealias Fn = @convention(c) (AnyObject, Selector, NSRange, @escaping @convention(block) (NSRect, NSRange) -> Void) -> Void
                let fn = unsafeBitCast(e.webView.method(for: sel), to: Fn.self)
                fn(e.webView, sel, NSRange(location: 8, length: 0)) { r, _ in
                    rect = r
                    got = true
                }
                _ = until { got }
            }
            let win = h.window.frame
            print("native: firstRect sync", sync, "async", got, rect, "window", win)
            #expect(win.contains(NSPoint(x: rect.midX, y: rect.midY)))
        }
    }

    @Test func aPictureAndTheAccessibilityTree() async throws {
        await onRunLoop {
            let text = "# A heading\n\nSome **bold** text and a #tag.\n\n- [ ] an open task\n- [x] a done task\n\n```swift\nlet x = 1\n```\n\n> a quote"
            let (h, e) = host(text, at: 0)
            defer { h.close() }
            e.theme = .dark
            e.flush()
            var image: NSImage?
            var done = false
            e.webView.takeSnapshot(with: nil) { img, err in
                image = img
                if let err { print("native: snapshot error", err) }
                done = true
            }
            _ = until { done }
            if let image, let tiff = image.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
               let png = rep.representation(using: .png, properties: [:]) {
                let url = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("chaoz-webeditor.png")
                try? png.write(to: url)
                print("native: picture", url.path, image.size)
            }
            // What VoiceOver gets: the roles and values under the web view.
            func walk(_ el: Any, _ depth: Int, _ out: inout [String]) {
                guard depth < 12, out.count < 60, let o = el as? NSObject else { return }
                func attr(_ name: NSAccessibility.Attribute) -> Any? { o.accessibilityAttributeValue(name) }
                let role = attr(.role) as? String ?? "?"
                let value = (attr(.value) as? String).map { String($0.prefix(40)) } ?? ""
                let label = attr(.description) as? String ?? attr(.title) as? String ?? ""
                if role != "AXGroup" || !label.isEmpty || !value.isEmpty { out.append(String(repeating: "  ", count: depth) + "\(role) \(label.debugDescription) \(value.debugDescription)") }
                for c in (attr(.children) as? [Any]) ?? [] { walk(c, depth + 1, &out) }
            }
            var out: [String] = []
            walk(e.webView, 0, &out)
            print("native: accessibility\n" + out.joined(separator: "\n"))
        }
    }
}
