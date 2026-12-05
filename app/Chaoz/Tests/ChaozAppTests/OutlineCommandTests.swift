import AppKit
import ChaozCore
import ChaozEditor
import Foundation
import Testing
@testable import ChaozApp

/// F012: the tree commands. After each command the copy of the tree and the store agree.
@MainActor
@Suite(.serialized) struct OutlineCommandTests {
    /// A note with a (a1, a2), b (b1), c.
    func outline() throws -> (OutlineModel, ChaozStore, URL) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let store = try ChaozStore.open(path: dir.appendingPathComponent("o.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "note")
        for (top, kids) in [("a", ["a1", "a2"]), ("b", ["b1"]), ("c", [])] {
            let id = try store.create(position: .lastIn(parent: note), text: top)
            for k in kids { _ = try store.create(position: .lastIn(parent: id), text: k) }
        }
        return (try OutlineModel(store: store, note: note), store, dir)
    }

    /// The tree below the note as text, from the store: "a(a1 a2) b(b1) c".
    func tree(_ store: ChaozStore) throws -> String { try tree(store, store.children(parent: rootId())[0]) }

    func tree(_ store: ChaozStore, _ parent: String) throws -> String {
        try store.children(parent: parent).map { id in
            let text = try store.get(id: id).text
            let kids = try tree(store, id)
            return try store.children(parent: id).isEmpty ? text : "\(text)(\(kids))"
        }.joined(separator: " ")
    }

    func tree(_ n: OutlineNode) -> String {
        n.children.map { $0.children.isEmpty ? $0.text : "\($0.text)(\(tree($0)))" }.joined(separator: " ")
    }

    func node(_ m: OutlineModel, _ text: String) -> OutlineNode { m.byId.values.first { $0.text == text }! }

    @Test func addBelowAboveAndAsAChild() throws {
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        try m.add(.below, to: node(m, "a1")).text = "n1"
        try store.saveText(id: node(m, "n1").id, change: .replace(text: "n1"))
        try m.add(.above, to: node(m, "a1")).text = "n0"
        try store.saveText(id: node(m, "n0").id, change: .replace(text: "n0"))
        try m.add(.child, to: node(m, "c")).text = "c1"
        try store.saveText(id: node(m, "c1").id, change: .replace(text: "c1"))
        try m.add(.below, to: nil).text = "d"
        try store.saveText(id: node(m, "d").id, change: .replace(text: "d"))
        #expect(try tree(store) == "a(n0 a1 n1 a2) b(b1) c(c1) d")
        #expect(tree(m.note) == "a(n0 a1 n1 a2) b(b1) c(c1) d")
    }

    @Test func aStepCrossesIntoTheNextParentAtTheSameDepth() throws {
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        #expect(try m.step(node(m, "a2"), down: true))
        #expect(try tree(store) == "a(a1) b(a2 b1) c")
        #expect(try m.step(node(m, "a2"), down: false), "back into a, at its end")
        #expect(try tree(store) == "a(a1 a2) b(b1) c")
        #expect(try m.step(node(m, "a1"), down: true))
        #expect(try tree(store) == "a(a2 a1) b(b1) c")
        #expect(try !m.step(node(m, "a"), down: false), "the top of the outline")
        #expect(try m.step(node(m, "b1"), down: true), "into c, which has no children")
        #expect(try tree(store) == "a(a2 a1) b c(b1)")
        #expect(tree(m.note) == (try tree(store)))
    }

    @Test func moveToTheTopAndTheEndOfTheLevel() throws {
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        #expect(try m.moveToEdge(node(m, "c"), down: false))
        #expect(try tree(store) == "c a(a1 a2) b(b1)")
        #expect(try m.moveToEdge(node(m, "a1"), down: true))
        #expect(try tree(store) == "c a(a2 a1) b(b1)")
        #expect(try !m.moveToEdge(node(m, "a1"), down: true), "at the end already")
        #expect(tree(m.note) == (try tree(store)))
    }

    /// A key of the command mode, to the list.
    func press(_ c: Outliner, _ chars: String, _ code: UInt16, _ mods: NSEvent.ModifierFlags = []) throws {
        let e = try #require(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: mods, timestamp: 0,
                                              windowNumber: c.window?.windowNumber ?? 0, context: nil, characters: chars,
                                              charactersIgnoringModifiers: chars, isARepeat: false, keyCode: code))
        c.list.keyDown(with: e)
    }

    /// ADR-020: the outline opens in the command mode; Return adds an item and edits it, Return
    /// in it adds the next one, and Return in an empty added item stops the adding.
    @Test func returnAddsItemsAsInCheckvist() throws {
        _ = NSApplication.shared
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        let (c, window) = hostOutliner(m)
        defer { c.close(); window.close() }
        c.focus()
        #expect(window.firstResponder === c.list && c.list.selectedNodes.first === node(m, "a"), "the command mode, a selected")

        try press(c, "\r", 36)
        let x = try #require(c.currentNode)
        #expect(x.parent === m.note && x.index == 1 && c.caret == 0, "a new item below a, in the edit")
        let ex = try #require(c.list.cell(of: x)).editor
        ex.simulate(.type("x"))
        ex.simulate(.returnKey)
        let y = try #require(c.currentNode)
        #expect(y !== x && y.index == 2 && c.adding === y, "the next item")
        try #require(c.list.cell(of: y)).editor.simulate(.returnKey)
        #expect(window.firstResponder === c.list && c.list.selectedNodes.first === x, "the empty item goes, x is selected")
        #expect(try tree(store) == "a(a1 a2) x b(b1) c")

        // Shift-Return adds a child, Option-Return an item above; Escape in an empty one removes it.
        try press(c, "\r", 36, [.shift])
        #expect(c.currentNode?.parent === x)
        _ = c.editor(try #require(c.list.cell(of: c.currentNode!)).editor, didPress: .escape)
        #expect(x.children.isEmpty && c.list.selectedNodes.first === x)

        // Return in an item that was there ends the edit and keeps the text.
        c.beginEdit(node(m, "b"))
        try #require(c.list.cell(of: node(m, "b"))).editor.simulate(.returnKey)
        #expect(window.firstResponder === c.list && c.list.selectedNodes.first === node(m, "b"))
        #expect(try tree(store) == "a(a1 a2) x b(b1) c")

        // e e edits; Delete moves the item and its branch to the trash.
        try press(c, "e", 14); try press(c, "e", 14)
        #expect(c.currentNode === node(m, "b") && c.caret != nil)
        _ = c.editor(try #require(c.list.cell(of: node(m, "b"))).editor, didPress: .escape)
        let b1 = node(m, "b1").id
        try press(c, "\u{7f}", 51)
        #expect(try tree(store) == "a(a1 a2) x c")
        #expect(try store.inTrash(id: b1))
        #expect(c.list.selectedNodes.first?.text == "c")

        // The menu commands, from the command mode.
        c.navigate(node(m, "a1"))
        c.view.moveItemToTop(nil)
        #expect(node(m, "a1").index == 0)
        #expect(tree(m.note) == (try tree(store)))
    }

    /// The commands never take an item out of the note, and never add an item next to it.
    @Test func theCommandsStayInsideTheNote() throws {
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        #expect(try m.outdent(node(m, "a")) == nil)
        #expect(try m.indent(m.note) == nil)
        #expect(try !m.step(node(m, "a"), down: false))
        #expect(try !m.step(m.note, down: true))
        let new = try m.add(.below, to: m.note)
        #expect(new.parent === m.note && new.index == 0, "below the note is its first child")
        #expect(try store.children(parent: rootId()).count == 1)
    }

    /// The lines of the note text after the first become items, before the children, with the
    /// indentation as the hierarchy.
    @Test func theLinesOfTheNoteBecomeItems() throws {
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        try store.saveText(id: m.note.id, change: .replace(text: "Title\n- x\n  - x1\n\n\ty\n- z"))
        let m2 = try OutlineModel(store: store, note: m.note.id)
        let made = try m2.linesToItems()
        #expect(made.map(\.text) == ["x", "x1", "y", "z"])
        #expect(try store.get(id: m2.note.id).text == "Title")
        #expect(try tree(store) == "x(x1 y) z a(a1 a2) b(b1) c")
        #expect(tree(m2.note) == (try tree(store)))
        #expect(try m2.linesToItems().isEmpty, "one line: nothing to do")
    }

    /// F016: Space marks an item done or open, Command-Shift-T makes it a task or a plain item,
    /// the state is in the store, and done items can hide.
    @Test func doneItemsAndTasks() throws {
        _ = NSApplication.shared
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        let (c, window) = hostOutliner(m)
        defer { c.close(); window.close(); c.hidesDone = false }
        c.hidesDone = false
        let a1 = node(m, "a1")
        c.navigate(a1)
        try press(c, " ", 49)
        #expect(a1.state == .done)
        #expect(try store.get(id: a1.id).state == .done)
        try press(c, " ", 49)
        #expect(try store.get(id: a1.id).state == .open, "a done item opens again and stays a task")
        c.toggleTask([a1])
        #expect(try store.get(id: a1.id).state == TaskState.none)
        c.toggleTask([a1])
        #expect(try store.get(id: a1.id).state == .open)

        c.toggleDone([a1])
        let rows = c.list.count
        c.hidesDone = true
        #expect(c.list.count == rows - 1 && c.list.row(of: a1) == nil)
        let again = try OutlineModel(store: store, note: m.note.id)
        #expect(again.byId[a1.id]?.state == .done, "the state comes with the outline")
        c.hidesDone = false
        #expect(c.list.row(of: a1) != nil)
        c.toggleDone([m.note])
        #expect(m.note.state == TaskState.none, "the title is not a task")
    }

    /// The note row is the title: Return ends its edit; in the command mode Return on it adds
    /// its first child.
    @Test func theNoteRowIsTheTitle() throws {
        _ = NSApplication.shared
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        let (c, window) = hostOutliner(m)
        defer { c.close(); window.close() }
        c.beginEdit(m.note)
        try #require(c.list.cell(of: m.note)).editor.simulate(.returnKey)
        #expect(window.firstResponder === c.list && c.list.selectedNodes.first === m.note)
        #expect(try store.get(id: m.note.id).text == "note")
        try press(c, "\r", 36)
        #expect(c.currentNode === m.note.children.first && c.currentNode?.text == "")
    }

    /// In a note the Outline menu is off, so Command-Shift-Up stays with the text view.
    @Test func theOutlineKeysStayWithTheEditorOfANote() throws {
        _ = NSApplication.shared
        let menu = MainMenu.make()
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 300, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        let text = NSTextView(frame: window.contentView!.bounds)
        window.contentView!.addSubview(text)
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(text)
        defer { window.close() }
        let up = String(UnicodeScalar(NSUpArrowFunctionKey)!)
        let e = try #require(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [.command, .shift], timestamp: 0,
                                              windowNumber: window.windowNumber, context: nil, characters: up,
                                              charactersIgnoringModifiers: up, isARepeat: false, keyCode: 126))
        menu.update()
        #expect(!menu.performKeyEquivalent(with: e))
        let item = try #require(menu.item(withTitle: "Outline")?.submenu?.item(withTitle: "Move Up"))
        #expect(item.keyEquivalent.isEmpty)
        MainMenu.setOutlineKeys(true, in: menu)
        #expect(PaletteModel.keyLabel(item) == "⇧⌘↑", "the key while the outline window is the key window")
        MainMenu.setOutlineKeys(false, in: menu)
        #expect(item.keyEquivalent.isEmpty)
    }

    /// F013: the keys of vi and the commands of two letters in the command mode.
    @Test func lettersAreCommands() throws {
        _ = NSApplication.shared
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        let (c, window) = hostOutliner(m)
        defer { c.close(); window.close() }
        func keys(_ s: String) throws { for ch in s { try press(c, String(ch), 0) } }
        func selected() -> [String] { c.list.selectedNodes.map(\.text) }
        c.focus()
        try keys("j")
        #expect(selected() == ["a1"])
        try keys("G")
        #expect(selected() == ["c"])
        try keys(">>")
        #expect(try tree(store) == "a(a1 a2) b(b1 c)")
        try keys("<<")
        #expect(try tree(store) == "a(a1 a2) b(b1) c")
        try keys("tt")
        #expect(try store.get(id: node(m, "c").id).state == .open)
        try keys("mk")
        #expect(try tree(store) == "a(a1 a2) c b(b1)")
        try keys("dd")
        #expect(try tree(store) == "a(a1 a2) b(b1)")
        try keys("ggj")
        #expect(selected() == ["a"])
        try keys("zc")
        #expect(c.list.count == 4, "note, a, b, b1")
        try keys("zR")
        #expect(c.list.count == 6)
        try keys("d")
        #expect(c.pendingKeys == "d")
        #expect(StatusLine.texts(mode: .outlineCommand, active: true, hidesMarkdown: false, hidesDone: false,
                                 outline: true, pending: c.pendingKeys).0 == "-- OUTLINE · COMMAND --  d")
        try press(c, "\u{1b}", 53)
        #expect(c.pendingKeys.isEmpty)
        try keys("o")
        #expect(c.adding != nil, "o adds an item below and edits it")
    }

    /// F014: the focus on a branch, and back to the parent.
    @Test func focusOnABranch() throws {
        _ = NSApplication.shared
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        let (c, window) = hostOutliner(m)
        defer { c.close(); window.close() }
        c.navigate(node(m, "a"))
        try press(c, "", 124, .shift)
        #expect(c.list.rows.map(\.text) == ["a", "a1", "a2"])
        #expect(c.list.selectedNodes.map(\.text) == ["a1"])
        try press(c, "1", 18)
        #expect(c.list.rows.map(\.text) == ["a", "a1", "a2"], "the depth counts from the branch")
        c.navigate(node(m, "a"))
        c.startAdding(.below, to: node(m, "a"))
        #expect(try store.children(parent: node(m, "a").id).count == 3, "an item next to the branch becomes its child")
        try press(c, "", 123, .shift)
        #expect(c.list.hoist == nil && c.list.count == 8)
        #expect(c.list.selectedNodes.map(\.text) == ["a"])
    }

    /// F015: all items, duplicate, and the undo of the commands.
    @Test func duplicateDeleteAndUndo() throws {
        _ = NSApplication.shared
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        let (c, window) = hostOutliner(m)
        defer { c.close(); window.close() }
        c.navigate(node(m, "a"))
        c.list.selectAll(nil)
        #expect(c.list.selectedNodes.count == 7)

        c.navigate(c.model.byId.values.first { $0.text == "a" }!)
        c.duplicate(c.list.selectedNodes)
        #expect(try tree(store) == "a(a1 a2) a(a1 a2) b(b1) c")
        c.undo()
        #expect(try tree(store) == "a(a1 a2) b(b1) c")

        let b = c.model.byId.values.first { $0.text == "b" }!
        c.indent([b], caret: nil)
        #expect(try tree(store) == "a(a1 a2 b(b1)) c")
        c.trash(c.list.selectedNodes)
        #expect(try tree(store) == "a(a1 a2) c")
        c.undo()
        #expect(try tree(store) == "a(a1 a2 b(b1)) c")
        c.undo()
        #expect(try tree(store) == "a(a1 a2) b(b1) c")
        #expect(c.list.selectedNodes.map(\.text) == ["b"], "the item stays selected")
    }

    /// F017: paste of indented lines as items, and the export to Markdown and OPML.
    @Test func pasteAndExport() throws {
        _ = NSApplication.shared
        let (m, store, dir) = try outline()
        defer { try? FileManager.default.removeItem(at: dir) }
        let (c, window) = hostOutliner(m)
        defer { c.close(); window.close() }
        c.navigate(node(m, "b"))
        c.pasteItems("- x\n\t- [ ] x1\n\t\t* x2\n  - [x] y1\n- z")
        #expect(try tree(store) == "a(a1 a2) b(b1) x(x1(x2) y1) z c")
        #expect(c.list.selectedNodes.map(\.text) == ["x", "z"])
        #expect(try store.get(id: node(c.model, "x1").id).state == .open)
        #expect(try store.get(id: node(c.model, "y1").id).state == .done)
        c.undo()
        #expect(try tree(store) == "a(a1 a2) b(b1) c")

        let text = "Trip & more\n<!-- outline:g -->\nAfter"
        let g = OutlineNode(id: "g", text: "Pack"), k = OutlineNode(id: "k", text: "bag\nbig", state: .done)
        let r = OutlineNode(id: "r", text: "Rest")
        k.parent = g; g.children = [k]
        #expect(OutlineExport.markdown(text: text, items: [r, g]) == "Trip & more\nAfter\n\n- Rest\n- Pack\n  - [x] bag\n    big\n",
                "the text without old markers, then the items (ADR-023)")
        let opml = OutlineExport.opml(text: text, items: [r, g])
        #expect(opml.contains("<title>Trip &amp; more</title>"))
        #expect(opml.contains("<outline text=\"Trip &amp; more\" _note=\"After\">"))
        #expect(opml.contains("<outline text=\"bag\" _note=\"big\" _status=\"checked\"/>"))
        #expect(opml.range(of: "Rest")!.lowerBound < opml.range(of: "Pack")!.lowerBound, "the order of the items")
    }
}
