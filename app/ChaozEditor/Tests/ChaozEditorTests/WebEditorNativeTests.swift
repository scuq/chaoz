// Through the input path of AppKit: macOS only.
#if os(macOS)
import AppKit
import WebKit
@testable import ChaozEditor
import Testing

/// The WebEditor of F065 through the input path of AppKit, not through the page: key events,
/// the marked text of an input method, Edit › Undo, a picture of the editor, and the
/// accessibility tree. Run with --no-parallel.
@MainActor
@Suite(.serialized) struct WebEditorNativeTests {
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

    /// Runs JavaScript in the page and waits for the result.
    func js(_ e: WebEditor, _ body: String) -> Any? {
        var out: Any?
        var done = false
        e.webView.callAsyncJavaScript(body, arguments: [:], in: nil, in: .page) { r in
            out = try? r.get()
            done = true
        }
        _ = until { done }
        return out
    }

    @Test func anImageLoadsFromTheFileOfItsAttachment() async {
        await onRunLoop {
            // A PNG of 3 x 2 pixels.
            let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 3, pixelsHigh: 2, bitsPerSample: 8, samplesPerPixel: 4,
                                       hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            let file = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("chaoz-att-test")
            try? rep.representation(using: .png, properties: [:])!.write(to: file)
            let hash = String(repeating: "ab", count: 32)
            let h = Host(makeEditor(), size: NSSize(width: 700, height: 500))
            defer { h.close() }
            let e = h.editor as! WebEditor
            var asked: [String] = []
            e.attachmentFile = { asked.append($0); return $0 == hash ? file : nil }
            e.open("an image\n![shot](att:\(hash))\nand a missing one\n![gone](att:\(String(repeating: "cd", count: 32)))", at: 0)
            let loaded = until { (js(e, "return [...document.querySelectorAll('.cz-image img')].map(i => i.naturalWidth).join(',')") as? String) == "3,0" }
            print("native: images", js(e, "return [...document.querySelectorAll('.cz-image img')].map(i => i.naturalWidth).join(',')") ?? "", asked.count)
            #expect(loaded, "the image of the file loads, the missing one does not")
            // A file that arrives later: the image loads again.
            let late = String(repeating: "cd", count: 32)
            e.attachmentFile = { $0 == hash || $0 == late ? file : nil }
            e.refreshImages()
            #expect(until { (js(e, "return [...document.querySelectorAll('.cz-image img')].map(i => i.naturalWidth).join(',')") as? String) == "3,3" })
        }
    }

    @Test func aPastedFileGoesToTheOwner() async {
        await onRunLoop {
            final class Keeper: NoteEditorDelegate {
                var got: [(Int, String)] = []
                func editor(_ editor: any NoteEditor, attach data: Data, name: String) -> String? {
                    got.append((data.count, name))
                    return "![\(name)](att:\(String(repeating: "ef", count: 32)))"
                }
            }
            let (h, e) = host("start ", at: 6)
            defer { h.close() }
            let keeper = Keeper()
            e.delegate = keeper
            _ = js(e, """
                const dt = new DataTransfer();
                dt.items.add(new File([new Uint8Array([1, 2, 3, 4, 5])], "shot.png", { type: "image/png" }));
                const ev = new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true });
                document.querySelector(".cm-content").dispatchEvent(ev);
                return ev.defaultPrevented;
                """)
            let pasted = until { e.text.contains("att:") }
            print("native: paste ->", e.text.debugDescription, keeper.got)
            #expect(pasted)
            #expect(keeper.got.first?.0 == 5 && keeper.got.first?.1 == "shot.png")
            #expect(e.text == "start ![shot.png](att:\(String(repeating: "ef", count: 32)))")
        }
    }

    @Test func findInNoteOpensThePanelOfTheEditor() async {
        await onRunLoop {
            let (h, e) = host("one two\nthree two", at: 4)
            defer { h.close() }
            let item = NSMenuItem(title: "Find in Note", action: #selector(NSTextView.performFindPanelAction(_:)), keyEquivalent: "f")
            item.tag = Int(NSFindPanelAction.showFindPanel.rawValue)
            _ = h.window.firstResponder?.tryToPerform(#selector(NSTextView.performFindPanelAction(_:)), with: item)
            let open = until { (js(e, "return !!document.querySelector('.cm-search')") as? Bool) == true }
            #expect(open)
        }
    }

    @Test func thePageStaysWhenALinkOrFileWouldOpen() async {
        await onRunLoop {
            let (h, e) = host("text", at: 0)
            defer { h.close() }
            let page = e.webView.url
            e.webView.load(URLRequest(url: URL(string: "https://example.com/")!))
            e.webView.load(URLRequest(url: URL(fileURLWithPath: "/etc/hosts")))
            // The web view shows the address of a load until the policy cancels it: a slow
            // machine (CI) takes more than half a second for the two loads.
            RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.5))
            #expect(until { e.webView.url == page })
            e.simulate(.type("!"))
            #expect(e.text == "!text", "the editor still works")
        }
    }

    /// F091: Done with Note marks the task done and puts the cursor at the end of a new done
    /// note. Away from the cursor the note hides behind a mark; Show Done Notes shows it.
    @Test func doneWithNoteAddsAHiddenNoteUnderTheTask() async {
        await onRunLoop {
            let (h, e) = host("Checks\n- [ ] NetScaler 1\nend", at: 10)
            defer { h.close() }
            e.perform(.doneNote)
            #expect(until { e.text.contains("done: ") })
            for ch in "clean" { key(e, String(ch)) }
            #expect(until { e.text.hasSuffix("— clean\nend") })
            print("native: done note ->", e.text.debugDescription)
            #expect(e.text.hasPrefix("Checks\n- [x] NetScaler 1\n  done: 20"))
            let look = { js(e, """
                const c = document.querySelector(".cm-content");
                return { mark: c.querySelector(".cz-done-mark")?.title ?? null, lines: c.querySelectorAll(".cz-line-doneNote").length };
                """) as? [String: Any] ?? [:] }
            // The cursor is in the note: it shows.
            #expect((look()["lines"] as? NSNumber)?.intValue == 1)
            e.selection = EditorSelection(location: 0, length: 0)
            e.flush()
            let hidden = look()
            print("native: done note away from the cursor", hidden)
            #expect((hidden["mark"] as? String)?.hasSuffix("— clean") == true)
            #expect((hidden["lines"] as? NSNumber)?.intValue == 0)
            e.reading = ReadingSettings(showsDoneNotes: true)
            e.flush()
            #expect((look()["lines"] as? NSNumber)?.intValue == 1)
            e.reading = ReadingSettings()
        }
    }

    @Test func hiddenMarkdownShowsTaskBoxesBulletsAndCodeBlocks() async {
        await onRunLoop {
            let text = "# Tasks\n\n- [ ] an open task\n- [x] a done task\n- a bullet\n\n```swift\nlet x = 1\n```\n\nend"
            let h = Host(makeEditor(), size: NSSize(width: 700, height: 500))
            defer { h.close() }
            let e = h.editor as! WebEditor
            e.theme = .dark
            e.reading = ReadingSettings(hidesMarkdown: true)
            e.open(text, at: (text as NSString).length)
            e.flush()
            let look = js(e, """
                const c = document.querySelector(".cm-content");
                return {
                  boxes: [...c.querySelectorAll(".cz-taskbox input")].map((i) => i.checked),
                  bullets: c.querySelectorAll(".cz-bullet").length,
                  lang: c.querySelector(".cz-fence-lang")?.textContent ?? null,
                  copy: !!c.querySelector(".cz-fence-copy"),
                  code: c.querySelectorAll(".cz-line-codeBlock").length,
                };
                """) as? [String: Any] ?? [:]
            print("native: hidden look", look)
            #expect(look["boxes"] as? [Bool] == [false, true])
            #expect((look["bullets"] as? NSNumber)?.intValue == 1)
            #expect(look["lang"] as? String == "swift")
            #expect(look["copy"] as? Bool == true)
            // The box has the size of the text and its middle on the middle of the text (F071),
            // and the Font setting gives the font of the text.
            for font in ReadingFont.allCases {
                e.reading = ReadingSettings(font: font, hidesMarkdown: true)
                e.flush()
                let m = js(e, """
                    await document.fonts.ready;
                    const box = document.querySelector(".cz-taskbox input").getBoundingClientRect();
                    const line = document.querySelector(".cz-taskbox").closest(".cm-line");
                    const w = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
                    let t;
                    while ((t = w.nextNode()) && !t.textContent.trim());
                    const r = document.createRange();
                    r.setStart(t, 0);
                    r.setEnd(t, 1);
                    const g = r.getClientRects()[0];
                    const cs = getComputedStyle(line);
                    const ctx = document.createElement("canvas").getContext("2d");
                    ctx.font = `${cs.fontSize} ${cs.fontFamily}`;
                    const x = ctx.measureText("x");
                    const base = g.top + x.fontBoundingBoxAscent;
                    const loaded = Object.fromEntries(["Lexend", "Atkinson Hyperlegible Next"].map((n) => [n, [...document.fonts].some((f) => f.family.replaceAll('"', "") === n && f.status === "loaded")]));
                    return { loaded, family: getComputedStyle(document.querySelector(".cm-scroller")).fontFamily,
                             size: box.height / parseFloat(cs.fontSize), above: (base - (box.top + box.bottom) / 2) / parseFloat(cs.fontSize) };
                    """) as? [String: Any] ?? [:]
                print("native: font", font, m)
                // A computed font family keeps the quotes in some versions of WebKit and not in others.
                let unquoted = { (t: String) in t.replacingOccurrences(of: "\"", with: "") }
                #expect(unquoted(m["family"] as? String ?? "").hasPrefix(String(unquoted(font.css).prefix(8))), "\(font)")
                // The page loads the font files of Lexend (ADR-045) and Atkinson Hyperlegible Next.
                let loaded = m["loaded"] as? [String: Bool] ?? [:]
                if font == .lexend { #expect(loaded["Lexend"] == true) }
                if font == .atkinson { #expect(loaded["Atkinson Hyperlegible Next"] == true) }
                #expect(abs(((m["size"] as? NSNumber)?.doubleValue ?? 0) - 0.8) < 0.02, "\(font)")
                // The middle of the box at about 0.3em over the baseline.
                #expect(abs(((m["above"] as? NSNumber)?.doubleValue ?? 0) - 0.3) < 0.06, "\(font)")
            }
            e.reading = ReadingSettings(font: .system, hidesMarkdown: true)
            e.flush()
            // A click on the first box marks the task done in the text, as one step of undo.
            _ = js(e, "document.querySelector('.cz-taskbox input').click(); return true")
            #expect(until { e.text.contains("- [x] an open task") })
            #expect(e.selection == EditorSelection(location: (text as NSString).length), "the cursor stays")
            e.perform(.undo)
            #expect(e.text == text)
            e.flush()
            var done = false
            e.webView.takeSnapshot(with: nil) { img, _ in
                if let tiff = img?.tiffRepresentation, let png = NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:]) {
                    let url = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("chaoz-webeditor-hidden.png")
                    try? png.write(to: url)
                    print("native: picture", url.path)
                }
                done = true
            }
            _ = until { done }
            // The cursor in the code block shows its fences.
            e.selection = EditorSelection(location: (text as NSString).range(of: "let x").location)
            e.flush()
            #expect((js(e, "return !document.querySelector('.cz-fence-lang')") as? Bool) == true)
        }
    }

    /// The read mode: keys do not change the text, a tick of a task does, and the button at the
    /// top right goes to the edit mode.
    @Test func theReadModeTakesNoKeysUntilEdit() async {
        await onRunLoop {
            let (h, e) = host("Plan\n\n- [ ] call", at: 4)
            defer { h.close() }
            e.setEditing(false)
            e.flush()
            #expect((js(e, "return document.querySelector('.cz-mode')?.textContent") as? String) == "Edit")
            // WebKit gives the keys to the page later: wait until the page has each key, so
            // that no key of the read mode arrives after the switch to the edit mode.
            _ = js(e, "window.czKeys = 0; document.addEventListener('keyup', () => window.czKeys++, true); return true")
            for ch in "xyz" { key(e, String(ch)) }
            #expect(until { (js(e, "return window.czKeys") as? Int) == 3 })
            e.flush()
            #expect(e.text == "Plan\n\n- [ ] call")
            _ = js(e, "document.querySelector('.cz-taskbox')?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true })); document.querySelector('.cz-taskbox')?.click(); return true")
            #expect(until { e.text == "Plan\n\n- [x] call" })
            _ = js(e, "document.querySelector('.cz-mode').click(); return true")
            e.flush()
            #expect((js(e, "return document.querySelector('.cz-mode')?.textContent") as? String) == "Done")
            e.selection = EditorSelection(location: 4)
            key(e, "!")
            e.flush()
            print("native: edit mode ->", e.text.debugDescription)
            #expect(e.text == "Plan!\n\n- [x] call")
        }
    }
}
#endif
