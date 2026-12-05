import AppKit
import ChaozCore
import ChaozEditor
import Foundation
import Testing
@testable import ChaozApp

/// The outliner in a window of its own, for the tests.
@MainActor
func hostOutliner(_ model: OutlineModel, inlineNote: Bool = false) -> (Outliner, NSWindow) {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 700),
                          styleMask: [.titled, .resizable], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    let o = Outliner(model: model, theme: .dark, reading: AppSettings().reading)
    o.inlineNote = inlineNote
    o.view.frame = window.contentView!.bounds
    o.view.autoresizingMask = [.width, .height]
    window.contentView!.addSubview(o.view)
    window.orderFront(nil)
    o.list.clipChanged()
    // The window is on the screen before the first command.
    window.contentView!.layoutSubtreeIfNeeded()
    window.displayIfNeeded()
    return (o, window)
}

/// F011 and F018: the structure commands of the outliner on a note with 10,000 items, each inside
/// 16 ms with the layout and the display (ADR-008). CHAOZ_BENCH_SCALE multiplies the budget.
@MainActor
@Suite(.serialized) struct OutlinerTests {
    /// The budgets are for the release build; a debug build gets twice the time.
    #if DEBUG
    static let build = 2.0
    #else
    static let build = 1.0
    #endif
    static let budget = 16.0 * build * (Double(ProcessInfo.processInfo.environment["CHAOZ_BENCH_SCALE"] ?? "") ?? 1)

    @Test func structureCommandsOnTenThousandItems() throws {
        _ = NSApplication.shared
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: dir.appendingPathComponent("o.db").path)
        let note = try OutlineModel.generate(in: store)
        let model = try OutlineModel(store: store, note: note)
        #expect(model.byId.count == 10_001, "10,000 items and the note")
        let (c, window) = hostOutliner(model)
        defer { c.close(); window.close() }
        // The first write after the 10,000 creates of the test takes about 8 ms (the log), not a command.
        let x = model.note.children[5].children[0]
        try store.moveItem(id: x.id, position: .after(sibling: model.note.children[5].children[1].id))
        try store.moveItem(id: x.id, position: .firstIn(parent: model.note.children[5].id))

        var times: [String: Double] = [:]
        func run(_ name: String, _ f: () -> Void) {
            c.timed(name, f)
            times[name] = c.timings[name]
        }

        run("expand all") { c.expandAll() }
        #expect(c.list.count == 10_001)
        run("collapse to depth 1") { c.collapse(toDepth: 1) }
        #expect(c.list.count == 101)
        run("collapse to depth 2") { c.collapse(toDepth: 2) }
        #expect(c.list.count == 1_001)
        run("expand all again") { c.expandAll() }

        // Typing mode in a child of the second topic.
        let topic = model.note.children[1]
        let a = topic.children[2], b = topic.children[3]
        c.edit(b, at: 0)
        // The click shows the cursor, and the run loop turns, before the next command.
        window.displayIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.05))
        run("indent") { c.indent([b], caret: 0) }
        #expect(b.parent === a)
        #expect(try store.get(id: b.id).parent == a.id)
        run("outdent") { c.outdent([b], caret: 0) }
        #expect(b.parent === topic)

        let text = b.text
        run("split") { c.split(b, at: 3) }
        let tail = try #require(b.nextSibling?.children.isEmpty == false ? b.children.first : b.nextSibling)
        #expect(b.text + tail.text == text)
        #expect(try store.get(id: tail.id).text == tail.text)
        let row = try #require(c.list.row(of: tail))
        let above = try #require(c.list.node(at: row - 1))
        run("merge") { c.merge(tail, into: above) }
        #expect(above.text.hasSuffix(tail.text))
        #expect(try store.inTrash(id: tail.id))

        // A branch of 100 items, open, one place down and back.
        let big = model.note.children[0]
        #expect(big.count == 100)
        run("move a branch of 100 items down") { c.move(big, down: true, caret: nil) }
        #expect(model.note.children[1] === big)
        run("move a branch of 100 items up") { c.move(big, down: false, caret: nil) }
        #expect(model.note.children[0] === big)

        // Arrow from the last line of one row to the next row.
        c.edit(a, at: 0)
        let row0 = try #require(c.list.row(of: a))
        let editor = try #require(c.list.cell(at: row0)).editor
        run("arrow to the next item") { _ = c.editor(editor, leaveAt: .bottom, x: 10) }
        #expect(c.currentNode === c.list.node(at: row0 + 1))

        // A long item has a row of more than one line.
        let long = try #require(model.byId.values.first { $0.text.count > 200 })
        c.edit(long, at: 0)
        let h = try #require(c.list.cell(of: long)).frame.height
        #expect(h >= c.list.lineHeight + c.list.lineStep - 1, "a row of more than one line: \(h)")

        // Escape starts the command mode with the item selected; F2 edits again.
        _ = c.editor(try #require(c.list.cell(of: long)).editor, didPress: .escape)
        #expect(window.firstResponder === c.list)
        #expect(c.list.selectedNodes.first === long)
        let f2 = String(UnicodeScalar(NSF2FunctionKey)!)
        let enter = try #require(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0,
                                                  windowNumber: window.windowNumber, context: nil, characters: f2,
                                                  charactersIgnoringModifiers: f2, isARepeat: false, keyCode: 120))
        c.list.keyDown(with: enter)
        #expect(c.currentNode === long)
        #expect(window.firstResponder is NSTextView)

        for (name, ms) in times.sorted(by: { $0.key < $1.key }) {
            print(String(format: "outliner %-34@ %6.2f ms", name as NSString, ms))
            #expect(ms < Self.budget, "\(name): \(ms) ms")
        }
    }

    /// F018: the switch to the outline of a note with 1,000 children, with the layout and the
    /// display, inside 50 ms; the outliner is made once and used again.
    @Test func theSwitchToAnOutlineOfAThousandItems() throws {
        _ = NSApplication.shared
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: dir.appendingPathComponent("o.db").path)
        let first = try store.create(position: .lastIn(parent: rootId()), text: "first")
        let note = try store.create(position: .lastIn(parent: rootId()), text: "A note\nwith two lines")
        for i in 0..<1_000 { _ = try store.create(position: .lastIn(parent: note), text: "item \(i) of the outline") }
        let (c, window) = hostOutliner(try OutlineModel(store: store, note: first))
        defer { c.close(); window.close() }
        var best = Double.infinity
        for _ in 0..<3 {
            let t = Date()
            c.open(try OutlineModel(store: store, note: note))
            c.focus()
            window.contentView!.layoutSubtreeIfNeeded()
            window.displayIfNeeded()
            best = min(best, Date().timeIntervalSince(t) * 1000)
        }
        #expect(c.list.count == 1_001)
        #expect(c.list.node(at: 0)?.text == "A note\nwith two lines")
        print(String(format: "outliner switch to 1,000 items %6.2f ms", best))
        #expect(best < 50 * Self.budget / 16, "\(best) ms")
    }

    /// F018: the mode of a note stays, also after the defaults are read again.
    @Test func theModeOfANoteIsKept() throws {
        let defaults = try #require(UserDefaults(suiteName: "chaoz.test.\(UUID().uuidString)"))
        var modes = NoteModes(defaults: defaults)
        modes.set("a", outline: true)
        modes.set("b", outline: true)
        modes.set("b", outline: false)
        let again = NoteModes(defaults: defaults)
        #expect(again.isOutline("a"))
        #expect(!again.isOutline("b"))
    }

    /// A match of the search in an item of an outline: the nearest outline above it opens, with the
    /// match selected in the row of the item.
    @Test func aMatchInAnItemOpensTheOutlineAtTheMatch() throws {
        _ = NSApplication.shared
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: dir.appendingPathComponent("o.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "note")
        let a = try store.create(position: .lastIn(parent: note), text: "a")
        let deep = try store.create(position: .lastIn(parent: a), text: "buy oat milk")

        let defaults = try #require(UserDefaults(suiteName: "chaoz.test.\(UUID().uuidString)"))
        var modes = NoteModes(defaults: defaults)
        let parent: (String) -> String? = { (try? store.get(id: $0))?.parent }
        #expect(modes.outlineAncestor(of: deep, parent: parent) == nil, "no outline: the item opens as a note")
        modes.set(note, outline: true)
        #expect(modes.outlineAncestor(of: deep, parent: parent) == note)
        modes.set(a, outline: true)
        #expect(modes.outlineAncestor(of: deep, parent: parent) == a, "the nearest outline")

        let model = try OutlineModel(store: store, note: note)
        let (c, window) = hostOutliner(model)
        defer { c.close(); window.close() }
        let n = try #require(model.byId[deep])
        c.collapse(toDepth: 1)
        c.select(n, at: 4, length: 3)
        #expect(c.currentNode === n, "the collapsed parent opens")
        let editor = try #require(c.list.cell(of: n)).editor
        #expect(editor.selection == EditorSelection(location: 4, length: 3))
    }

    @Test func copyGivesMarkdownWithIndentation() throws {
        let a = OutlineNode(id: "a", text: "one"), b = OutlineNode(id: "b", text: "two")
        let root = OutlineNode(id: "r", text: "")
        let top = OutlineNode(id: "t", text: "top")
        top.parent = root; a.parent = top; b.parent = a
        #expect(OutlineModel.markdown([top, a, b]) == "- top\n  - one\n    - two")
    }

    @Test func noteViewEditsProseAndKeepsOutlineInTheSameScroll() throws {
        _ = NSApplication.shared
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("preview.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Note text")
        let child = try store.create(position: .lastIn(parent: note), text: "Child")
        let grandchild = try store.create(position: .lastIn(parent: child), text: "Grandchild")
        let (outline, window) = hostOutliner(try OutlineModel(store: store, note: note), inlineNote: true)
        defer { outline.close(); window.close() }

        #expect(outline.list.rows.map(\.id) == [note, child, grandchild])
        #expect(outline.view.scroll.documentView === outline.list)
        let prose = try #require(outline.list.cell(at: 0)?.editor)
        #expect(outline.list.cell(at: 0)?.editsProse == true)
        outline.edit(outline.note)
        prose.simulate(.returnKey)
        prose.simulate(.type("More prose"))
        #expect(try store.get(id: note).text == "Note text\nMore prose")
        #expect(try store.get(id: child).parent == note)

        outline.view.addGroup(nil)
        let group = try #require(outline.currentNode)
        let groupEditor = try #require(outline.focusedEditor)
        groupEditor.simulate(.type("Bugs"))
        #expect(try store.get(id: group.id).text == "Bugs")
        #expect(try store.children(parent: note) == [child, group.id])

        let branch = try #require(outline.model.byId[child])
        outline.list.toggle(branch)
        outline.inlineNote = false
        outline.inlineNote = true
        #expect(outline.list.rows.map(\.id) == [note, child, group.id])
        #expect(try store.get(id: grandchild).parent == child)
    }

    @Test func contextMenuChangesTaskStateOnTheClickedRow() throws {
        _ = NSApplication.shared
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("context.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Note")
        let first = try store.create(position: .lastIn(parent: note), text: "First")
        let second = try store.create(position: .lastIn(parent: note), text: "Second")
        let (outline, window) = hostOutliner(try OutlineModel(store: store, note: note), inlineNote: true)
        defer { outline.close(); window.close() }

        func choose(_ title: String) throws {
            let frame = outline.list.rect(of: 2)
            let point = outline.list.convert(NSPoint(x: frame.midX, y: frame.midY), to: nil)
            let event = try #require(NSEvent.mouseEvent(with: .rightMouseDown, location: point, modifierFlags: [],
                                                        timestamp: 0, windowNumber: window.windowNumber,
                                                        context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
            let menu = try #require(outline.list.cell(at: 2)?.menu(for: event))
            let item = try #require(menu.items.first { $0.title.hasPrefix(title) })
            let action = try #require(item.action)
            #expect(NSApp.sendAction(action, to: item.target, from: item))
        }

        outline.focus()
        try choose("Make Task")
        #expect(try store.get(id: first).state == .none)
        #expect(try store.get(id: second).state == .open)
        try choose("Mark Done")
        #expect(try store.get(id: second).state == .done)
        try choose("Remove Task")
        #expect(try store.get(id: second).state == .none)
    }
}
