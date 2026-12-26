// Through the input path of AppKit: macOS only.
#if os(macOS)
import AppKit
import ChaozCore
import WebKit
@testable import ChaozEditor
import Testing

/// The outline of the web client in the page of the WebEditor (F068, ADR-042), on the store of the core:
/// the rows come from outline_json, and each command goes back as the steps of outline_edit.
/// Real key events, through AppKit. Run with --no-parallel.
@MainActor
@Suite(.serialized) struct WebOutlineTests {
    static let scale = Double(ProcessInfo.processInfo.environment["CHAOZ_BENCH_SCALE"] ?? "") ?? 1

    /// The store side of the outline, as the app has it.
    final class Owner: WebOutlineDelegate {
        let store: ChaozStore
        let note: String
        var changed = 0
        var failed: [String] = []
        init(_ store: ChaozStore, _ note: String) {
            self.store = store
            self.note = note
        }
        func outlineEdit(_ steps: String) throws -> [String] { try store.outlineEdit(steps: steps) }
        func outlineRows() -> String? { try? store.outlineJson(id: note) }
        func outlineChanged() { changed += 1 }
        func outlineFailed(_ message: String) { failed.append(message) }
        func outlineOpen(_ id: String) {}
        var modes = 0
        func outlineModeChanged() { modes += 1 }
    }

    func until(_ condition: () -> Bool, seconds: Double = 5) -> Bool {
        let end = Date().addingTimeInterval(seconds)
        while !condition() && Date() < end { RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.002)) }
        return condition()
    }

    func store() throws -> (ChaozStore, URL) {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return (try ChaozStore.open(path: url.appendingPathComponent("outline.db").path), url)
    }

    func key(_ e: WebEditor, _ chars: String, code: UInt16 = 0, flags: NSEvent.ModifierFlags = []) {
        for type in [NSEvent.EventType.keyDown, .keyUp] {
            let ev = NSEvent.keyEvent(with: type, location: .zero, modifierFlags: flags, timestamp: ProcessInfo.processInfo.systemUptime,
                                      windowNumber: e.webView.window!.windowNumber, context: nil, characters: chars,
                                      charactersIgnoringModifiers: chars, isARepeat: false, keyCode: code)!
            e.webView.window!.sendEvent(ev)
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

    /// The outline of the store as indented lines, as the snapshot of the page gives them.
    func lines(_ store: ChaozStore, _ note: String) throws -> [String] {
        let rows = try JSONSerialization.jsonObject(with: Data(try store.outlineJson(id: note).utf8)) as! [[String]]
        var depth: [String: Int] = [rows[0][0]: -1]
        return rows.dropFirst().map { r in
            let d = (depth[r[1]] ?? -1) + 1
            depth[r[0]] = d
            return String(repeating: "  ", count: d) + (r[3].isEmpty ? "" : "[\(r[3])] ") + r[2]
        }
    }

    @Test func theKeysOfTheOutlineChangeTheStore() async throws {
        await onRunLoop {
            do {
                let (store, url) = try store()
                defer { try? FileManager.default.removeItem(at: url) }
                let note = try store.create(position: .lastIn(parent: rootId()), text: "Packing")
                _ = try store.outlineEdit(steps: """
                    [["create","last","\(note)","shirts",""],["create","last","\(note)","socks",""],["create","last","$1","wool",""]]
                    """)
                let h = Host(makeEditor(), size: NSSize(width: 700, height: 500))
                defer { h.close() }
                let e = h.editor as! WebEditor
                let owner = Owner(store, note)
                e.outlineDelegate = owner
                e.openOutline(try store.outlineJson(id: note))
                h.window.makeKeyAndOrderFront(nil)
                h.window.makeFirstResponder(e.webView)
                e.flush()
                let shown = e.outlineSnapshot()?["lines"] as? [String]
                print("outline: shown", shown ?? [])
                #expect(shown == ["shirts", "socks", "  wool"])
                // The outline opens with the first item selected. j goes down to socks, t t makes
                // it a task, Tab indents it under shirts.
                #expect(e.outlineSnapshot()?["selected"] as? [String] == ["shirts"])
                key(e, "j")
                key(e, "t")
                key(e, "t")
                key(e, "\t", code: 48)
                let saved = until { (try? self.lines(store, note)) == ["shirts", "  [open] socks", "    wool"] }
                print("outline: store", (try? lines(store, note)) ?? [], "page", e.outlineSnapshot()?["lines"] ?? "", "changed", owner.changed, "failed", owner.failed)
                #expect(saved)
                // u undoes the indent, also in the store.
                key(e, "u")
                let undone = until { (try? self.lines(store, note)) == ["shirts", "[open] socks", "  wool"] }
                print("outline: after u", (try? lines(store, note)) ?? [], "page", e.outlineSnapshot()?["lines"] ?? "")
                #expect(undone)
                // Return adds an item below and edits it; typing goes into it.
                key(e, "\r", code: 36)
                for ch in "gloves" { key(e, String(ch)) }
                key(e, "\u{1b}", code: 53)
                #expect(until { (try? self.lines(store, note))?.contains("gloves") == true })
                print("outline: after add", (try? lines(store, note)) ?? [])
                // F085: Find in Note opens the find bar of the outline, and Return goes to a match.
                // The Escape above reaches the page later than the menu: the edit ends first.
                #expect(until { (self.js(e, "return chaoz.outlineSnapshot().then((o) => o.editing === null)") as? Bool) == true })
                let item = NSMenuItem(title: "Find in Note", action: #selector(NSTextView.performFindPanelAction(_:)), keyEquivalent: "f")
                item.tag = Int(NSFindPanelAction.showFindPanel.rawValue)
                _ = h.window.firstResponder?.tryToPerform(#selector(NSTextView.performFindPanelAction(_:)), with: item)
                #expect(until { (self.js(e, "return document.activeElement?.closest('.findbar') !== null") as? Bool) == true })
                for ch in "wool" { key(e, String(ch)) }
                #expect(until { (self.js(e, "return document.querySelector('.findbar .count')?.textContent") as? String) == "1 of 1" })
                #expect(e.outlineSnapshot()?["selected"] as? [String] == ["wool"])
                // Escape closes the bar, and the row of the match goes into the edit.
                key(e, "\u{1b}", code: 53)
                #expect(until { e.outlineSnapshot()?["editing"] as? String == "wool" })
                key(e, "\u{1b}", code: 53)
                #expect(until { (self.js(e, "return chaoz.outlineSnapshot().then((o) => o.editing === null)") as? Bool) == true })
                // Back to the text editor.
                e.closeOutline()
                e.open("text", at: 0)
                #expect(e.text == "text")
            } catch {
                Issue.record(error)
            }
        }
    }

    @Test func watchTrackerKeepsItsViewAndWritesMovieState() async throws {
        await onRunLoop {
            do {
                let (store, url) = try store()
                defer { try? FileManager.default.removeItem(at: url) }
                let note = try store.create(position: .lastIn(parent: rootId()), text: "Watch Tracker")
                _ = try store.outlineEdit(steps: """
                    [["create","last","\(note)","Movies",""],["create","last","$0","A film","open"]]
                    """)
                let h = Host(makeEditor(), size: NSSize(width: 440, height: 500))
                defer { h.close() }
                let editor = h.editor as! WebEditor
                let owner = Owner(store, note)
                editor.outlineDelegate = owner
                editor.openOutline(try store.outlineJson(id: note))
                #expect(js(editor, """
                    const picker = document.querySelector('select[aria-label="View"]');
                    if (!picker || picker.value !== 'outline') return false;
                    picker.value = 'watch';
                    picker.dispatchEvent(new Event('change', { bubbles: true }));
                    await Promise.resolve();
                    const movie = document.querySelector('.cards .movie button.mark');
                    movie?.click();
                    return !!movie;
                    """) as? Bool == true)
                #expect(until { (try? self.lines(store, note)) == ["Movies", "  [done] A film"] })
                editor.closeOutline()
                editor.openOutline(try store.outlineJson(id: note))
                #expect(js(editor, "return document.querySelector('.cards .movie button.mark')?.getAttribute('aria-pressed')") as? String == "true")
            } catch {
                Issue.record(error)
            }
        }
    }

    /// F091: Shift+Space on an item marks it done and edits its new done note. After the edit
    /// the row hides the note behind a mark, and Show Done Notes shows it.
    @Test func shiftSpaceAddsADoneNoteToAnItem() async throws {
        await onRunLoop {
            do {
                let (store, url) = try store()
                defer { try? FileManager.default.removeItem(at: url) }
                let note = try store.create(position: .lastIn(parent: rootId()), text: "Checks")
                _ = try store.outlineEdit(steps: """
                    [["create","last","\(note)","NetScaler 1","open"],["create","last","\(note)","NetScaler 2","open"]]
                    """)
                let h = Host(makeEditor(), size: NSSize(width: 700, height: 500))
                defer { h.close() }
                let e = h.editor as! WebEditor
                let owner = Owner(store, note)
                e.outlineDelegate = owner
                e.openOutline(try store.outlineJson(id: note))
                h.window.makeKeyAndOrderFront(nil)
                h.window.makeFirstResponder(e.webView)
                e.flush()
                key(e, " ", code: 49, flags: .shift)
                #expect(until { e.outlineSnapshot()?["editing"] != nil && !(e.outlineSnapshot()?["editing"] is NSNull) })
                for ch in "clean" { key(e, String(ch)) }
                key(e, "\u{1b}", code: 53)
                let saved = until { (try? self.lines(store, note))?.first?.hasSuffix("— clean") == true }
                print("outline: done note", (try? lines(store, note)) ?? [])
                #expect(saved)
                #expect((try? lines(store, note))?.first?.hasPrefix("[done] NetScaler 1\ndone: 20") == true)
                #expect(until { (self.js(e, "return chaoz.outlineSnapshot().then((o) => o.editing === null)") as? Bool) == true })
                let mark = { self.js(e, "return document.querySelector('.orow .cz-done-mark')?.title ?? null") as? String }
                #expect(until { mark()?.hasSuffix("— clean") == true })
                e.reading = ReadingSettings(showsDoneNotes: true)
                e.flush()
                #expect(until { (self.js(e, "return document.querySelectorAll('.orow .cz-row-doneNote').length") as? NSNumber)?.intValue == 1 })
                e.reading = ReadingSettings()
            } catch {
                Issue.record(error)
            }
        }
    }

    /// Convert to Outline and back (ADR-023), Export, a match in an item, the mode for the
    /// status line, a command of the Outline menu, and Command-Z, all through the page.
    @Test func aNoteConvertsExportsAndOpensAtAMatch() async throws {
        await onRunLoop {
            do {
                let (store, url) = try store()
                defer { try? FileManager.default.removeItem(at: url) }
                let note = try store.create(position: .lastIn(parent: rootId()), text: "Plan\n- one\n  - two\n- three")
                let h = Host(makeEditor(), size: NSSize(width: 700, height: 500))
                defer { h.close() }
                let e = h.editor as! WebEditor
                let owner = Owner(store, note)
                e.outlineDelegate = owner
                h.window.makeKeyAndOrderFront(nil)
                h.window.makeFirstResponder(e.webView)
                // Convert to Outline: the lines after the title become items.
                var made = -1
                e.convertToOutline(try store.outlineJson(id: note)) { made = $0 }
                #expect(made == 3)
                #expect(e.showsOutline)
                #expect(try store.get(id: note).text == "Plan")
                #expect(try lines(store, note) == ["one", "  two", "three"])
                // The command mode, for the status line.
                e.flush()
                #expect(until { !e.outlineMode.editing })
                // Export makes the file of the web client.
                var md: String?
                e.export(try store.outlineJson(id: note), as: "md") { md = $0 }
                print("outline: export", md ?? "nil")
                #expect(md?.contains("- one\n  - two\n- three") == true)
                var opml: String?
                e.export(try store.outlineJson(id: note), as: "opml") { opml = $0 }
                #expect(opml?.contains("<outline text=\"two\"") == true)
                // Commands of the Outline menu: down to "three", and indent it under "one".
                e.outlineCommand("down")
                e.outlineCommand("down")
                e.outlineCommand("indent")
                #expect(until { (try? self.lines(store, note)) == ["one", "  two", "  three"] })
                // Command-Z undoes the indent.
                key(e, "z", code: 6, flags: .command)
                let undone = until { (try? self.lines(store, note)) == ["one", "  two", "three"] }
                print("outline: after Command-Z", (try? lines(store, note)) ?? [])
                #expect(undone)
                // A match in an item: the outline opens with the match selected in the edit of its row.
                let two = try store.children(parent: try store.children(parent: note)[0])[0]
                e.openOutline(try store.outlineJson(id: note), item: two, at: 1, length: 2)
                e.flush()
                #expect(until { e.outlineMode.editing })
                #expect(e.outlineSnapshot()?["editing"] as? String == "two")
                #expect(owner.modes > 0)
                // Convert to Text: the items become list lines and go to the trash.
                var text: String?
                e.convertToText { text = $0 }
                print("outline: as text", text ?? "nil")
                #expect(text == "Plan\n\n- one\n  - two\n- three\n")
                #expect(!e.showsOutline)
                #expect(e.text == text)
                #expect(try store.get(id: note).text == text)
                #expect(try store.children(parent: note).isEmpty)
                #expect(owner.failed.isEmpty)
            } catch {
                Issue.record(error)
            }
        }
    }

    @Test func anOutlineOf10000ItemsOpensAndTakesKeys() async throws {
        await onRunLoop {
            do {
                let (store, url) = try store()
                defer { try? FileManager.default.removeItem(at: url) }
                let note = try store.create(position: .lastIn(parent: rootId()), text: "Outline of 10000 items")
                var steps: [[String]] = []
                for t in 0..<100 {
                    steps.append(["create", "last", note, "Topic \(t + 1) with a few words", ""])
                    let topic = steps.count - 1
                    for m in 0..<9 {
                        steps.append(["create", "last", "$\(topic)", "Part \(m + 1) of the topic", ""])
                        let mid = steps.count - 1
                        for l in 0..<10 { steps.append(["create", "last", "$\(mid)", "Item \(l + 1) with some text in it", l % 3 == 0 ? "open" : ""]) }
                    }
                }
                let t0 = CACurrentMediaTime()
                _ = try store.outlineEdit(steps: String(data: try JSONSerialization.data(withJSONObject: steps), encoding: .utf8)!)
                print(String(format: "bench: outline of 10,000 items made in %.0f ms", (CACurrentMediaTime() - t0) * 1000))
                let h = Host(makeEditor(), size: NSSize(width: 900, height: 1000))
                defer { h.close() }
                let e = h.editor as! WebEditor
                let owner = Owner(store, note)
                e.outlineDelegate = owner
                e.open("warm", at: 0)
                e.flush()
                var reads: [Double] = []
                for _ in 0..<7 {
                    let a = CACurrentMediaTime()
                    _ = try store.outlineJson(id: note)
                    reads.append((CACurrentMediaTime() - a) * 1000)
                }
                print(String(format: "bench: the rows of an outline of 10,000 items from the store: median %.1f ms", reads.sorted()[3]))
                // A window that does not show gives the page no rendering: the outline then
                // draws each row, and the times mean nothing. Run it with the screen on.
                guard h.window.occlusionState.contains(.visible) else {
                    print("bench: the outline benchmarks need a window that shows; the screen is off or covered: not measured")
                    return
                }
                var open: [Double] = []
                var json: [Double] = []
                for _ in 0..<6 {
                    e.closeOutline()
                    e.flush()
                    let a = CACurrentMediaTime()
                    let rows = try store.outlineJson(id: note)
                    let b = CACurrentMediaTime()
                    e.openOutline(rows)
                    e.flush()
                    json.append((b - a) * 1000)
                    open.append((CACurrentMediaTime() - a) * 1000)
                }
                open.removeFirst()
                let snap = e.outlineSnapshot() ?? [:]
                print(String(format: "bench: open an outline of 10,000 items: median %.1f ms, max %.1f ms (rows from the store %.1f ms), budget 50 ms; %@ rows, %@ in the page",
                             open.sorted()[open.count / 2], open.max()!, json.sorted()[json.count / 2], "\(snap["rows"] ?? 0)", "\(snap["drawn"] ?? 0)"))
                #expect((snap["rows"] as? NSNumber)?.intValue == 10_001)
                #expect(open.max()! <= 50 * Self.scale)
                // Keys through AppKit, each until the page has its layout: down, indent and
                // outdent, a task, and a collapse to depth 1 and expand all.
                h.window.makeKeyAndOrderFront(nil)
                h.window.makeFirstResponder(e.webView)
                e.flush()
                var samples: [String: [Double]] = [:]
                @MainActor func press(_ name: String, _ chars: String, code: UInt16 = 0, flags: NSEvent.ModifierFlags = []) {
                    let t = CACurrentMediaTime()
                    key(e, chars, code: code, flags: flags)
                    e.flush()
                    samples[name, default: []].append((CACurrentMediaTime() - t) * 1000)
                }
                press("down", "j")
                press("down", "j")
                for _ in 0..<20 {
                    press("down", "j")
                    press("indent", "\t", code: 48)
                    press("outdent", "\t", code: 48, flags: .shift)
                    press("task", "t")
                    press("task", "t")
                }
                for _ in 0..<5 {
                    press("collapse to depth 1", "1", code: 18)
                    press("expand all", "0", code: 29)
                }
                for (name, s) in samples.sorted(by: { $0.key < $1.key }) {
                    let v = s.sorted()
                    let p99 = v[min(v.count - 1, Int((Double(v.count - 1) * 0.99).rounded()))]
                    print(String(format: "bench: outline key %@ (%d): median %.2f ms, p99 %.2f ms, budget 16 ms", name, v.count, v[v.count / 2], p99))
                    #expect(p99 <= 16 * Self.scale, "\(name)")
                }
                #expect(until { owner.changed > 0 })
                #expect(owner.failed.isEmpty)
            } catch {
                Issue.record(error)
            }
        }
    }
}
#endif
