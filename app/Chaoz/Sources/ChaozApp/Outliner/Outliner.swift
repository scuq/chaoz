import AppKit
import ChaozCore
import ChaozEditor

/// The outline mode of a note (F018, ADR-008, ADR-019): the note is the first row, its children
/// follow as rows, with an editor in each row on the screen.
///
/// The keys work like Checkvist (ADR-020).
///
/// Command mode, where the outline opens: an item is selected and there is no text cursor. A
/// click selects. Return, Option-Return and Shift-Return add an item below, above and as a child,
/// and edit it; on the note row Return adds its first child. F2, e e, or a double-click edit.
/// Up and Down select (with Shift, more items), Left and Right collapse and expand, 1 to 9
/// collapse to that depth, 0 expands all, Tab and Shift-Tab indent and outdent, Delete moves the
/// items to the trash, and Command-C copies the items as Markdown.
///
/// Edit mode: Return ends the edit; in an item that Return added, Return adds the next item, and
/// Return or Escape in such an item that is still empty removes it. Escape ends the edit.
/// Shift-Return is a new line, Option-Return splits. Up and Down at the edge of a row go to the
/// next row, Backspace at the start merges into the row above, Tab and Shift-Tab indent and outdent.
/// In the row of the note, Tab is a tab.
///
/// The Outline menu has the tree commands of F012 in both modes (OutlineView).
/// A drag across rows selects whole items.
@MainActor
final class Outliner: NSObject, NoteEditorDelegate {
    private(set) var model: OutlineModel
    let view: OutlineView
    let list: RowList
    var inlineNote: Bool {
        get { list.inlineNote }
        set {
            guard newValue != list.inlineNote else { return }
            if newValue { note.expanded = true }
            list.inlineNote = newValue
            list.widthChanged()
            list.rebuild()
        }
    }
    /// The text of an item changed, or the tree changed: the note list can show it.
    var onChange: (() -> Void)?
    /// Open as Note: the item opens in the note editor.
    var onOpenNote: ((String) -> Void)?
    /// Milliseconds of the last run of each command, with the layout and the display.
    private(set) var timings: [String: Double] = [:]
    var theme: EditorTheme { didSet { for c in list.allCells { c.editor.theme = theme; (c.editor.view as? NSTextView)?.drawsBackground = false } } }
    var reading: ReadingSettings {
        didSet {
            // A row has no line width: the width of the window is the width of the rows.
            list.proseLineWidth = reading.lineWidth
            reading.lineWidth = nil
            list.reading = reading
            measureLines()
            list.widthChanged()
        }
    }
    private var monitor: Any?
    /// The item that Return added and that is in the edit: Return adds the next one.
    private(set) var adding: OutlineNode?
    /// The outline that Insert Outline made, while its name is in the edit: Return adds its first item.
    private(set) var naming: OutlineNode?
    /// The time of the first e of e e.
    /// The letters of a command of two letters so far (F013), for the status line.
    var pendingKeys = "" { didSet { if pendingKeys != oldValue { onPending?() } } }
    var pendingSince: Date?
    var onPending: (() -> Void)?
    /// The undo of the commands (F015): a name for the menu, and the steps back in the store.
    /// A step gives the ids of the items to select after it; none keeps the selection.
    private var undoStack: [(name: String, before: String, run: () -> [String])] = []
    private var dragRow = -1
    private var draggingItems = false

    var window: NSWindow? { view.window }
    var note: OutlineNode { model.note }

    init(model: OutlineModel, theme: EditorTheme, reading: ReadingSettings) {
        self.model = model
        self.theme = theme
        var r = reading
        r.lineWidth = nil
        self.reading = r
        list = RowList(root: model.container)
        view = OutlineView()
        super.init()
        view.outliner = self
        list.proseLineWidth = reading.lineWidth
        list.reading = r

        measureLines()
        list.makeCell = { [unowned self] in self.newCell() }
        list.parts = { [unowned self] in self.model.parts() }
        list.onShow = { cell in cell.node?.height = cell.textHeight() }
        list.onKey = { [unowned self] e in self.navigationKey(e) }
        list.onCopy = { [unowned self] in self.copyItems() }
        list.onUndo = { [unowned self] in self.undo() }
        list.onPaste = { [unowned self] in self.timed("paste") { self.pasteItems() } }
        list.undoName = { [unowned self] in self.undoStack.last?.name }
        list.onDoubleClick = { [unowned self] row, e in self.editAtClick(row: row, e) }
        list.itemMenu = { [weak self] row in self?.contextMenu(for: row) }
        list.hidesDone = UserDefaults.standard.bool(forKey: Self.hidesDoneKey)
        let scroll = view.scroll
        scroll.documentView = list
        scroll.hasVerticalScroller = true
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.drawsBackground = false
        scroll.contentView.postsBoundsChangedNotifications = true
        scroll.contentView.postsFrameChangedNotifications = true
        NotificationCenter.default.addObserver(self, selector: #selector(scrolled), name: NSView.boundsDidChangeNotification, object: scroll.contentView)
        NotificationCenter.default.addObserver(self, selector: #selector(resized), name: NSView.frameDidChangeNotification, object: scroll.contentView)
        list.rebuild()
        list.prepareCells(for: Double(NSScreen.main?.frame.height ?? 1200))
        installMonitor()
    }

    /// Stops the outliner: the monitor goes, the views stay with the caller.
    func close() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        NotificationCenter.default.removeObserver(self)
    }

    @objc private func scrolled() { list.needsLayout = true }
    @objc private func resized() { list.clipChanged() }

    private func newCell() -> RowCell {
        let editor = TextKit2Editor(theme: theme, reading: reading, scrolls: false)
        editor.delegate = self
        (editor.view as? NSTextView)?.drawsBackground = false
        let cell = RowCell(editor: editor)
        cell.onToggle = { [unowned self] n in self.timed(n.expanded ? "collapse" : "expand") { self.list.toggle(n) } }
        cell.onCheck = { [unowned self] n in self.timed("done") { self.toggleDone([n]) } }
        return cell
    }

    private func measureLines() {
        let probe = TextKit2Editor(theme: theme, reading: reading, scrolls: false)
        probe.view.frame = NSRect(x: 0, y: 0, width: 400, height: 10)
        probe.open("x")
        let one = RowCell.height(of: probe)
        // A wrapped line, not a second paragraph: the paragraphs of a row have spacing.
        let font = NSFont(name: "IBMPlexSans", size: reading.fontSize) ?? .systemFont(ofSize: reading.fontSize)
        probe.open(String(repeating: "x ", count: 400))
        let lines = (Double(("x " as NSString).size(withAttributes: [.font: font]).width) * 400 / (400 - 4)).rounded(.up)
        list.lineHeight = one
        list.lineStep = lines > 1 ? (RowCell.height(of: probe) - one) / (lines - 1) : one * 0.8
        list.charWidth = ("abcdefghijklmnopqrstuvwxyz " as NSString).size(withAttributes: [.font: font]).width / 27
    }

    /// Shows the outline of a different note, all expanded, from the top. The views stay.
    func open(_ m: OutlineModel) {
        model = m
        undoStack = []
        list.hoist = nil
        list.reset(root: m.container)
        view.scroll.contentView.scroll(to: .zero)
        view.scroll.reflectScrolledClipView(view.scroll.contentView)
    }

    /// Reads the outline again from the store, for a change of a different process. The expanded
    /// state and the cursor stay.
    func reload() {
        guard let fresh = try? OutlineModel(store: model.store, note: model.note.id) else { return }
        let collapsed = Set(model.byId.values.filter { !$0.expanded }.map(\.id))
        let focus = currentNode?.id
        let caret = noteCaret ?? self.caret
        for n in fresh.byId.values where collapsed.contains(n.id) { n.expanded = false }
        if inlineNote { fresh.note.expanded = true }
        let hoist = list.hoist?.id
        model = fresh
        list.hoist = hoist.flatMap { fresh.byId[$0] }
        list.reset(root: fresh.container)
        if let id = focus, let n = fresh.byId[id] {
            if let caret { edit(n, at: caret) } else { navigate(n) }
        }
    }

    private func contextMenu(for row: Int) -> NSMenu? {
        guard let node = list.node(at: row), !isProse(node) else { return nil }
        navigate(node)
        let menu = NSMenu()
        func add(_ title: String, _ action: Selector) {
            menu.addItem(withTitle: title, action: action, keyEquivalent: "").target = view
        }
        add("Edit Item (F2)", #selector(OutlineView.editItem(_:)))
        if node !== note {
            add("Add Item Above (⌥↩)", #selector(OutlineView.addItemAbove(_:)))
            add("Add Item Below (↩)", #selector(OutlineView.addItemBelow(_:)))
        }
        add("Add Child (⇧↩)", #selector(OutlineView.addChild(_:)))
        if !node.children.isEmpty {
            add(node.expanded ? "Collapse" : "Expand", #selector(OutlineView.toggleBranch(_:)))
        }
        guard node !== note else { return menu }

        menu.addItem(.separator())
        let nodes = commandNodes
        add(nodes.contains { $0.state == .none } ? "Make Task (⌘⇧T)" : "Remove Task (⌘⇧T)",
            #selector(OutlineView.toggleTask(_:)))
        if nodes.contains(where: { $0.state != .none }) {
            add(nodes.allSatisfy { $0.state == .done } ? "Reopen (Space)" : "Mark Done (Space)",
                #selector(OutlineView.toggleDoneItems(_:)))
        }
        menu.addItem(.separator())
        if node.previousSibling != nil { add("Indent (Tab)", #selector(OutlineView.indentItems(_:))) }
        if node.parent !== note { add("Outdent (⇧Tab)", #selector(OutlineView.outdentItems(_:))) }
        add("Open as Note (⌘O)", #selector(OutlineView.openAsNote(_:)))
        add("Move to Trash (Delete)", #selector(OutlineView.deleteItems(_:)))
        return menu
    }

    // MARK: Typing mode

    private func node(of editor: any NoteEditor) -> OutlineNode? { (editor.view.superview as? RowCell)?.node }

    /// A row of the note text in the note view, not an item.
    func isProse(_ n: OutlineNode) -> Bool { inlineNote && (n.proseStart != nil || n === note) }

    /// The cursor as a place in the note text: in a part of the prose, or in the row of the note.
    var noteCaret: Int? {
        guard let n = currentNode, let c = caret else { return nil }
        if let s = n.proseStart { return s + c }
        return n === note ? c : nil
    }

    /// The part of the prose and the place in it for a place in the note text, when the note
    /// view shows the text in parts (F021); else the node and the place as they are.
    private func resolve(_ n: OutlineNode, _ location: Int?) -> (OutlineNode, Int?) {
        guard inlineNote, n === note, let first = model.proseNodes.first else { return (n, location) }
        guard let location else { return (first, nil) }
        let part = model.proseNodes.last { ($0.proseStart ?? 0) <= location } ?? first
        return (part, max(0, min(location - (part.proseStart ?? 0), (part.text as NSString).length)))
    }

    /// Insert Outline (F021): a named outline after the line of the cursor, or at the end of the
    /// note text; its name is in the edit, and Return adds its first item.
    func insertOutline() {
        timed("insert outline") {
            let cur = currentNode
            let part: OutlineNode?, local: Int
            if let n = cur, n.proseStart != nil, let c = caret {
                part = n; local = c
            } else if let n = cur, n === note, let c = caret {
                part = nil; local = c
            } else {
                part = model.proseNodes.last; local = Int(Int32.max)
            }
            guard let g = try? model.insertOutline(in: part, at: local) else { return }
            list.rebuild()
            onChange?()
            beginNaming(g)
        }
    }

    /// The name of a new outline is in the edit, all selected.
    func beginNaming(_ g: OutlineNode) {
        select(g, at: 0, length: (g.text as NSString).length)
        naming = g
    }

    /// The command mode, with the first item selected, or the note row if it has no items.
    func focus() {
        guard let n = note.children.first ?? Optional(note) else { return }
        navigate(n)
        list.scrollTo(row: list.row(of: n) ?? 0)
    }

    /// A double-click edits the item, with the cursor where the click was.
    private func editAtClick(row: Int, _ e: NSEvent) {
        guard let n = list.node(at: row) else { return }
        adding = nil
        edit(row: row)
        guard let tv = list.cell(of: n)?.editor.view as? NSTextView else { return }
        let i = tv.characterIndexForInsertion(at: tv.convert(e.locationInWindow, from: nil))
        tv.setSelectedRange(NSRange(location: min(i, (tv.string as NSString).length), length: 0))
    }

    /// Edits the item, as F2 does: the cursor at the end.
    func beginEdit(_ n: OutlineNode, at location: Int? = nil) {
        adding = nil
        edit(n, at: location)
    }

    /// The editor with the cursor, for the commands of the Format menu.
    var focusedEditor: TextKit2Editor? { (window?.firstResponder as? NSView)?.superview.flatMap { ($0 as? RowCell)?.editor } }

    /// The cursor goes into the row of the item, which shows: at a location, or at an edge at x.
    func edit(_ node: OutlineNode, at place: Int? = nil, edge: EditorEdge? = nil, x: Double = 0) {
        let (n, location) = resolve(node, place)
        var p = n.parent, changed = false
        while let q = p, q !== model.container {
            if !q.expanded { q.expanded = true; changed = true }
            p = q.parent
        }
        if changed { list.rebuild() }
        guard let row = list.row(of: n) else { return }
        edit(row: row, at: location, edge: edge, x: x)
    }

    /// The cursor goes into the row of the item, with the text from `location` selected: a match
    /// of the search.
    func select(_ node: OutlineNode, at place: Int, length: Int) {
        let (n, location) = resolve(node, place)
        edit(n, at: location)
        guard let cell = list.cell(of: n) else { return }
        let len = (cell.editor.text as NSString).length
        let start = min(location ?? 0, len)
        cell.editor.selection = EditorSelection(location: start, length: min(length, len - start))
    }

    func edit(row: Int, at location: Int? = nil, edge: EditorEdge? = nil, x: Double = 0) {
        guard row >= 0, row < list.count else { return }
        list.select([])
        // The measured heights of new rows can move the row: scroll until it shows.
        for _ in 0..<3 {
            list.scrollTo(row: row)
            list.layoutSubtreeIfNeeded()
            if list.visibleRect.intersects(list.rect(of: row)) { break }
        }
        guard let cell = list.cell(at: row) else { return }
        if let edge {
            cell.editor.placeCaret(at: edge, x: x)
        } else {
            cell.editor.focus()
            let len = (cell.editor.text as NSString).length
            cell.editor.selection = EditorSelection(location: min(location ?? len, len))
            if list.isProse(row), let textView = cell.editor.view as? NSTextView {
                textView.scrollRangeToVisible(textView.selectedRange())
            }
        }
    }

    /// The item with the cursor, or the first selected item.
    var currentNode: OutlineNode? {
        if let v = window?.firstResponder as? NSView, let cell = v.superview as? RowCell, v.isDescendant(of: list) { return cell.node }
        return list.selectedNodes.first
    }

    /// The cursor position in the row with the cursor; nil in the navigation mode.
    var caret: Int? {
        guard let tv = window?.firstResponder as? NSTextView, tv.isDescendant(of: list) else { return nil }
        return tv.selectedRange().location
    }

    func editorTextDidChange(_ editor: any NoteEditor) {
        guard let cell = editor.view.superview as? RowCell, let n = cell.node else { return }
        if n.proseStart != nil {
            try? model.saveProse(n, editor.takeChanges(), text: editor.text)
        } else {
            try? model.save(n, editor.takeChanges(), text: editor.text)
        }
        let h = cell.textHeight()
        if abs((n.height ?? 0) - h) > 0.5 {
            n.height = h
            list.heightChanged(n)
        }
        onChange?()
    }

    func editor(_ editor: any NoteEditor, leaveAt edge: EditorEdge, x: Double) -> Bool {
        guard let n = node(of: editor), !isProse(n), let r = list.row(of: n) else { return false }
        let row = r + (edge == .top ? -1 : 1)
        guard row >= 0, row < list.count else { return false }
        timed("arrow to the next item") { edit(row: row, edge: edge == .top ? .bottom : .top, x: x) }
        return true
    }

    func editor(_ editor: any NoteEditor, didPress key: EditorKey) -> Bool {
        guard let n = node(of: editor), !isProse(n) else { return false }
        let caret = editor.selection.location
        let mods = NSApp.currentEvent?.modifierFlags ?? []
        // The row of the note is the title: Tab is a tab, and Backspace at the start does nothing.
        if n === note, key != .returnKey, key != .escape { return false }
        switch key {
        case .returnKey:
            if mods.contains(.shift) { return false }
            if mods.contains(.option), n !== note {
                timed("split") { split(n, at: caret) }
            } else if n === naming {
                naming = nil
                timed("add the first item") { startAdding(.child, to: n) }
            } else if n === adding {
                if n.text.isEmpty {
                    timed("stop adding") { removeAdded(n) }
                } else {
                    timed("add the next item") { startAdding(.below, to: n) }
                }
            } else {
                navigate(n)
            }
        case .escape:
            if n === adding, n.text.isEmpty { removeAdded(n) } else { navigate(n) }
        case .backspaceAtStart:
            guard let r = list.row(of: n), r > 0, let above = list.node(at: r - 1), !isProse(above) else { return false }
            timed("merge") { merge(n, into: above) }
        case .tab:
            timed("indent") { indent([n], caret: caret) }
        case .shiftTab:
            timed("outdent") { outdent([n], caret: caret) }
        }
        return true
    }

    /// Adds an item and edits it; Return in it adds the next one.
    func startAdding(_ place: OutlineModel.AddPlace, to n: OutlineNode?) {
        let new = add(place, to: n)
        adding = new
        if let new {
            let id = new.id, back = [new.previousSibling?.id ?? new.parent?.id].compactMap { $0 }
            pushUndo("Add") { [store = model.store] in try? store.delete(id: id); return back }
        }
    }

    // MARK: Undo (F015)

    /// Keeps a step back; at most 100.
    /// A step of undo. It keeps the note text from before the command, for the markers of the
    /// outlines that the command removed (ADR-022).
    func pushUndo(_ name: String, _ run: @escaping () -> [String]) {
        undoStack.append((name, model.note.text, run))
        if undoStack.count > 100 { undoStack.removeFirst() }
    }

    /// The last command goes back in the store; the outline reads the store again.
    func undo() {
        guard let step = undoStack.popLast() else { return }
        timed("undo") {
            let touched = step.run()
            restoreMarkers(step.before)
            let keep = touched.isEmpty ? list.selectedNodes.map(\.id) : touched
            reload()
            let rows = keep.compactMap { model.byId[$0] }.compactMap { list.row(of: $0) }
            if !rows.isEmpty { list.select(IndexSet(rows)) }
            onChange?()
        }
    }

    /// The marker lines of the outlines that are children of the note again go back to their
    /// places in the text from before the command, if the rest of the text did not change since.
    private func restoreMarkers(_ before: String) {
        let store = model.store, id = note.id
        guard let now = try? store.get(id: id).text, now != before,
              let kids = try? store.children(parent: id) else { return }
        let lost = Set(NoteParts.ids(before)).subtracting(NoteParts.ids(now)).intersection(kids)
        let ranges = NoteParts.markerRanges(before, ids: lost)
        guard !ranges.isEmpty else { return }
        let stripped = NSMutableString(string: before)
        for r in ranges.reversed() { stripped.deleteCharacters(in: r) }
        guard stripped as String == now else { return }
        let s = before as NSString
        for r in ranges {
            try? store.saveText(id: id, change: .splice(at: UInt32(r.location), delete: 0, insert: s.substring(with: r)))
        }
    }

    /// The places of the items in the store, to move them back: parent and item above.
    private func undoPlaces(_ name: String, _ nodes: [OutlineNode]) {
        let places = nodes.compactMap { n in n.parent.map { (n.id, $0.id, n.previousSibling?.id) } }
        pushUndo(name) { [store = model.store] in
            for (id, parent, above) in places {
                try? store.moveItem(id: id, position: above.map { .after(sibling: $0) } ?? .firstIn(parent: parent))
            }
            return places.map(\.0)
        }
    }

    /// Paste (F017): the lines of the text on the pasteboard become items below the selected item,
    /// with the hierarchy of their indentation.
    func pasteItems(_ text: String? = NSPasteboard.general.string(forType: .string)) {
        let target = list.selectedNodes.last
        guard let text, let made = try? model.paste(text, below: target), !made.isEmpty else { return }
        made.first?.parent?.expanded = true
        list.rebuild()
        changed()
        let tops = made.filter { m in !made.contains { $0 === m.parent } }
        list.select(IndexSet(tops.compactMap { list.row(of: $0) }))
        let ids = tops.map(\.id)
        let back = [target?.id].compactMap { $0 }
        pushUndo("Paste") { [store = model.store] in for id in ids { try? store.delete(id: id) }; return back }
    }

    /// Duplicate (Command-D): a copy of the selected items with their branches, below each.
    func duplicate(_ nodes: [OutlineNode]) {
        guard let made = try? model.duplicate(nodes), !made.isEmpty else { return }
        list.rebuild()
        changed()
        list.select(IndexSet(made.compactMap { list.row(of: $0) }))
        let ids = made.map(\.id), originals = nodes.map(\.id)
        pushUndo("Duplicate") { [store = model.store] in for id in ids { try? store.delete(id: id) }; return originals }
    }

    /// An empty item that Return added goes away; the item above it is selected.
    private func removeAdded(_ n: OutlineNode) {
        let r = list.row(of: n) ?? 1
        adding = nil
        try? model.remove(n)
        list.rebuild()
        changed()
        navigate(list.node(at: max(0, r - 1)) ?? note)
    }

    // MARK: Tasks (F016)

    private static let hidesDoneKey = "outlineHidesDone"

    /// Done items do not show, in each outline; the setting stays.
    var hidesDone: Bool {
        get { list.hidesDone }
        set {
            let keep = currentNode
            list.hidesDone = newValue
            UserDefaults.standard.set(newValue, forKey: Self.hidesDoneKey)
            list.rebuild()
            if let keep, list.row(of: keep) != nil { navigate(keep) }
        }
    }

    /// Space, or a click on the box: a done item opens again, any other item is done. A plain item
    /// becomes a task with it.
    func toggleDone(_ nodes: [OutlineNode]) {
        let nodes = nodes.filter { $0 !== note }
        guard !nodes.isEmpty else { return }
        let done = nodes.contains { $0.state != .done }
        setState(nodes, done ? .done : .open)
    }

    /// Command-Shift-T: the items become tasks, or plain items again.
    func toggleTask(_ nodes: [OutlineNode]) {
        let nodes = nodes.filter { $0 !== note }
        guard !nodes.isEmpty else { return }
        setState(nodes, nodes.contains { $0.state == .none } ? .open : .none)
    }

    private func setState(_ nodes: [OutlineNode], _ state: TaskState) {
        let old = nodes.map { ($0.id, $0.state) }
        pushUndo("Task State") { [store = model.store] in for (id, s) in old { try? store.setState(id: id, state: s) }; return old.map(\.0) }
        let editing = caret
        for n in nodes {
            try? model.setState(n, state)
            // A box changes the width of the text: measure the row again.
            n.height = nil
        }
        changed()
        if list.hidesDone, state == .done {
            let r = list.row(of: nodes[0]) ?? 0
            list.rebuild()
            navigate(list.node(at: min(r, list.count - 1)) ?? note)
        } else {
            list.needsLayout = true
            if let editing, let n = nodes.first { edit(n, at: editing) }
        }
    }

    /// Delete in the command mode: the items and their branches go to the trash.
    func trash(_ nodes: [OutlineNode]) {
        let nodes = nodes.filter { $0 !== note }
        guard let first = nodes.first, let r = list.row(of: first) else { return }
        let ids = nodes.map(\.id)
        pushUndo("Delete") { [store = model.store] in for id in ids.reversed() { try? store.restore(id: id) }; return ids }
        for n in nodes where n.parent != nil { try? model.remove(n) }
        list.rebuild()
        changed()
        navigate(list.node(at: min(r, list.count - 1)) ?? note)
    }

    // MARK: Structure commands: the store, the copy of the tree, then the rows again.

    /// A new empty item, with the cursor in it.
    @discardableResult
    func add(_ place: OutlineModel.AddPlace, to n: OutlineNode?) -> OutlineNode? {
        // An item next to the branch in focus would not show: it becomes its child.
        let place = n != nil && n === list.hoist ? .child : place
        if place == .child || n === note { n?.expanded = true }
        guard let new = try? model.add(place, to: n) else { return nil }
        list.rebuild()
        changed()
        edit(new, at: 0)
        return new
    }

    func split(_ n: OutlineNode, at caret: Int) {
        let intoChildren = !n.children.isEmpty && n.expanded
        guard let r = try? model.split(n, at: caret, intoChildren: intoChildren) else { return }
        n.height = nil
        n.estimate = nil
        list.cell(of: n)?.bind(n, force: true)
        r.place.parent.expanded = true
        list.rebuild()
        changed()
        edit(r.node, at: 0)
    }

    func merge(_ n: OutlineNode, into target: OutlineNode) {
        guard let r = try? model.merge(n, into: target) else { return }
        if !target.children.isEmpty { target.expanded = true }
        target.height = nil
        target.estimate = nil
        list.cell(of: target)?.bind(target, force: true)
        list.rebuild()
        changed()
        edit(target, at: r.caret)
    }

    func indent(_ nodes: [OutlineNode], caret: Int?) {
        undoPlaces("Indent", nodes)
        for n in nodes {
            n.previousSibling?.expanded = true
            _ = try? model.indent(n)
            n.estimate = nil
        }
        list.rebuild()
        changed()
        refocus(nodes, caret: caret)
    }

    func outdent(_ nodes: [OutlineNode], caret: Int?) {
        undoPlaces("Outdent", nodes)
        for n in nodes.reversed() {
            _ = try? model.outdent(n)
            n.estimate = nil
        }
        list.rebuild()
        changed()
        refocus(nodes, caret: caret)
    }

    func move(_ n: OutlineNode, down: Bool, caret: Int?) {
        undoPlaces("Move", [n])
        guard (try? model.move(n, down: down)) != nil else { return }
        list.rebuild()
        changed()
        refocus([n], caret: caret)
    }

    /// One step up or down, also into the parent above or below.
    func step(_ n: OutlineNode, down: Bool, caret: Int?) {
        undoPlaces("Move", [n])
        guard (try? model.step(n, down: down)) == true else { return }
        n.parent?.expanded = true
        list.rebuild()
        changed()
        refocus([n], caret: caret)
    }

    func moveToEdge(_ n: OutlineNode, down: Bool, caret: Int?) {
        undoPlaces("Move", [n])
        guard (try? model.moveToEdge(n, down: down)) == true else { return }
        list.rebuild()
        changed()
        refocus([n], caret: caret)
    }

    /// A command changed the tree: the markers of lost outlines go (ADR-022), then the note list.
    private func changed() {
        if (try? model.pruneMarkers()) == true { list.rebuild() }
        onChange?()
    }

    /// After a command the cursor stays in place, or the items stay selected.
    private func refocus(_ nodes: [OutlineNode], caret: Int?) {
        if let caret, let n = nodes.first {
            edit(n, at: caret)
        } else {
            list.select(IndexSet(nodes.compactMap { list.row(of: $0) }))
        }
    }

    /// Only the items down to `depth` below the note show; 1 shows the children of the note.
    func collapse(toDepth depth: Int) {
        func walk(_ n: OutlineNode, _ d: Int) {
            for c in n.children {
                c.expanded = d < depth - 1
                walk(c, d + 1)
            }
        }
        let selected = list.selectedNodes
        let top = list.hoist ?? note
        top.expanded = true
        walk(top, 0)
        list.rebuild()
        // A selected item that is hidden now gives its place to the parent that shows.
        let rows = selected.compactMap { n -> Int? in
            var v: OutlineNode? = n
            while let c = v, list.row(of: c) == nil { v = c.parent }
            return v.flatMap { list.row(of: $0) }
        }
        list.select(IndexSet(rows))
    }

    func expandAll() {
        func walk(_ n: OutlineNode) { for c in n.children { c.expanded = true; walk(c) } }
        let top = list.hoist ?? note
        top.expanded = true
        walk(top)
        list.rebuild()
    }

    // MARK: Focus on a branch (F014)

    /// Only the selected item and its items show, with the path to it over the items.
    func focusBranch() {
        guard !inlineNote, let n = currentNode, n !== note, n !== list.hoist else { return }
        n.expanded = true
        list.hoist = n
        list.rebuild()
        navigate(n.children.first ?? n)
        list.scrollTo(row: 0)
    }

    /// One level back: the parent of the branch is in focus, or the whole note.
    func focusParent() {
        guard let h = list.hoist else { return }
        list.hoist = h.parent === note ? nil : h.parent
        list.rebuild()
        navigate(h)
    }

    // MARK: Menu commands, through OutlineView in the responder chain

    func command(_ name: String, _ f: (OutlineNode?, Int?) -> Void) {
        let n = currentNode, c = caret
        timed(name) { f(n, c) }
    }

    /// The items of a command: the item with the cursor, or the selected items.
    var commandNodes: [OutlineNode] { caret == nil ? list.selectedNodes : currentNode.map { [$0] } ?? [] }

    /// Lines to Items: the lines of the note text after the first become items.
    func linesToItems() {
        timed("lines to items") {
            guard let made = try? model.linesToItems(), !made.isEmpty else { return }
            note.height = nil
            note.estimate = nil
            list.cell(of: note)?.bind(note, force: true)
            note.expanded = true
            list.rebuild()
            changed()
            navigate(made[0])
        }
    }

    func openAsNote() {
        guard let n = currentNode, n !== note else { return }
        onOpenNote?(n.id)
    }

    // MARK: Navigation mode

    func navigate(_ n: OutlineNode) {
        adding = nil
        pendingKeys = ""
        naming = nil
        // The text selection of the edit does not stay on the screen.
        if let e = list.cell(of: n)?.editor, e.selection.length > 0 { e.selection = EditorSelection(location: e.selection.location) }
        window?.makeFirstResponder(list)
        if let r = list.row(of: n) { list.select([r]) }
    }

    /// The keys of the navigation mode that are commands. True if the key was a command.
    func navigationKey(_ e: NSEvent) -> Bool {
        let nodes = list.selectedNodes
        let mods = e.modifierFlags.intersection([.command, .control, .option, .shift])
        let shift = mods.contains(.shift)
        switch Int(e.keyCode) {
        case 36, 76: // Return: add below, Option above, Shift a child
            guard mods.isDisjoint(with: [.command, .control]) else { return false }
            let n = nodes.last ?? note
            let place: OutlineModel.AddPlace = shift ? .child : mods.contains(.option) ? .above : .below
            timed("add") { startAdding(place, to: n) }
            return true
        case 48: // Tab
            timed(shift ? "outdent" : "indent") { shift ? outdent(nodes, caret: nil) : indent(nodes, caret: nil) }
            return true
        case 49: // Space: done or open
            guard mods.isEmpty else { return false }
            timed("done") { toggleDone(nodes) }
            return true
        case 120: // F2
            if let n = nodes.first { beginEdit(n) }
            return true
        case 51, 117: // Delete, Forward Delete
            guard mods.isEmpty else { return false }
            timed("delete") { trash(nodes) }
            return true
        case 123, 124 where mods == .shift: // Shift-Left, Shift-Right: focus out of, into a branch
            timed(e.keyCode == 124 ? "focus on the branch" : "focus on the parent") {
                e.keyCode == 124 ? focusBranch() : focusParent()
            }
            return true
        case 53: // Escape: the letters so far go
            guard !pendingKeys.isEmpty else { return false }
            pendingKeys = ""
            return true
        default:
            break
        }
        guard mods.isDisjoint(with: [.command, .control, .option]), let c = e.charactersIgnoringModifiers, c.count == 1 else { return false }
        guard pendingKeys.isEmpty, let d = Int(c) else { return letterKey(c) }
        if d == 0 {
            timed("expand all") { expandAll() }
        } else {
            timed("collapse to depth \(d)") { collapse(toDepth: d) }
        }
        return true
    }

    func copyItems() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(OutlineModel.markdown(list.selectedNodes), forType: .string)
    }

    // MARK: Monitor: the drag to a selection of items

    private func installMonitor() {
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp]) { [weak self] e in
            guard let self, e.window != nil, e.window === self.window, !self.view.isHiddenOrHasHiddenAncestor, self.list.count > 0 else { return e }
            let p = self.list.convert(e.locationInWindow, from: nil)
            switch e.type {
            case .leftMouseDown:
                self.dragRow = self.list.visibleRect.contains(p) ? self.list.row(atY: p.y) : -1
                if self.list.isProse(self.dragRow) { self.dragRow = -1 }
                self.draggingItems = false
            case .leftMouseDragged:
                guard self.dragRow >= 0 else { return e }
                let row = self.list.row(atY: p.y)
                if row != self.dragRow { self.draggingItems = true }
                guard self.draggingItems else { return e }
                if self.window?.firstResponder !== self.list { self.window?.makeFirstResponder(self.list) }
                let first = min(row, self.dragRow)
                self.list.select(IndexSet(integersIn: first...max(row, self.dragRow)), anchor: self.dragRow)
                return nil
            default:
                self.dragRow = -1
            }
            return e
        }
    }

    // MARK: Time

    /// Runs a command, lays out and draws the window, and keeps the time.
    func timed(_ name: String, _ f: () -> Void) {
        let t = Date()
        f()
        view.layoutSubtreeIfNeeded()
        window?.displayIfNeeded()
        timings[name] = Date().timeIntervalSince(t) * 1000
    }
}

/// The view of the outline mode: the scroll view of the rows. It is in the responder chain of the
/// rows, so the commands of the Outline menu come here, and only while the outline shows.
@MainActor
final class OutlineView: NSView {
    weak var outliner: Outliner?
    let scroll = NSScrollView()

    init() {
        super.init(frame: NSRect(x: 0, y: 0, width: 600, height: 400))
        scroll.frame = bounds
        scroll.autoresizingMask = [.width, .height]
        addSubview(scroll)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    @objc func addGroup(_ sender: Any?) {
        guard let outliner else { return }
        outliner.timed("add group") { outliner.startAdding(.below, to: nil) }
    }

    @objc func addItemBelow(_ sender: Any?) { outliner?.command("add below") { n, _ in outliner?.startAdding(.below, to: n) } }
    @objc func addItemAbove(_ sender: Any?) { outliner?.command("add above") { n, _ in outliner?.startAdding(.above, to: n) } }
    @objc func addChild(_ sender: Any?) { outliner?.command("add child") { n, _ in outliner?.startAdding(.child, to: n) } }
    @objc func toggleTask(_ sender: Any?) { if let o = outliner { o.toggleTask(o.commandNodes) } }
    @objc func toggleBranch(_ sender: Any?) {
        guard let o = outliner, let n = o.currentNode, !n.children.isEmpty else { return }
        o.list.toggle(n)
    }

    @objc func toggleDoneItems(_ sender: Any?) { if let o = outliner { o.toggleDone(o.commandNodes) } }
    @objc func toggleHideDone(_ sender: Any?) { outliner?.hidesDone.toggle() }
    @objc func editItem(_ sender: Any?) { if let n = outliner?.currentNode { outliner?.beginEdit(n) } }
    @objc func deleteItems(_ sender: Any?) {
        guard let o = outliner else { return }
        let nodes = o.commandNodes
        o.command("delete") { _, _ in o.trash(nodes) }
    }

    @objc func indentItems(_ sender: Any?) {
        guard let o = outliner else { return }
        let nodes = o.commandNodes
        o.command("indent") { _, c in o.indent(nodes, caret: c) }
    }

    @objc func outdentItems(_ sender: Any?) {
        guard let o = outliner else { return }
        let nodes = o.commandNodes
        o.command("outdent") { _, c in o.outdent(nodes, caret: c) }
    }

    @objc func moveItemUp(_ sender: Any?) { outliner?.command("move up") { n, c in if let n { outliner?.step(n, down: false, caret: c) } } }
    @objc func moveItemDown(_ sender: Any?) { outliner?.command("move down") { n, c in if let n { outliner?.step(n, down: true, caret: c) } } }
    @objc func moveItemToTop(_ sender: Any?) { outliner?.command("move to the top") { n, c in if let n { outliner?.moveToEdge(n, down: false, caret: c) } } }
    @objc func moveItemToEnd(_ sender: Any?) { outliner?.command("move to the end") { n, c in if let n { outliner?.moveToEdge(n, down: true, caret: c) } } }
    @objc func openAsNote(_ sender: Any?) { outliner?.openAsNote() }
    @objc func duplicateItems(_ sender: Any?) {
        guard let o = outliner else { return }
        let nodes = o.commandNodes
        o.command("duplicate") { _, _ in o.duplicate(nodes) }
    }

    @objc func focusBranch(_ sender: Any?) { outliner?.timed("focus on the branch") { outliner?.focusBranch() } }
    @objc func focusParent(_ sender: Any?) { outliner?.timed("focus on the parent") { outliner?.focusParent() } }
    @objc func linesToItems(_ sender: Any?) { outliner?.linesToItems() }
}

extension OutlineView: NSMenuItemValidation {
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        if item.action == #selector(toggleHideDone(_:)) { item.state = outliner?.hidesDone == true ? .on : .off }
        return true
    }
}
