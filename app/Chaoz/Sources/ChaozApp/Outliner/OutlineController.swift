import AppKit
import ChaozCore
import ChaozEditor

/// The outliner spike (F011, ADR-008): a list of rows, one item in each row, with an editor in
/// each row on the screen.
///
/// Typing mode: the cursor is in a row. Up and Down at the edge of a row go to the next row,
/// Return splits, Backspace at the start merges, Tab and Shift-Tab indent and outdent.
/// Escape starts the navigation mode: the item is selected and the keys are commands. Return or a
/// click starts the typing again. In the navigation mode, Up and Down select (with Shift, more
/// items), Left and Right collapse and expand, 1 to 9 collapse to that depth, 0 expands all,
/// Tab and Shift-Tab indent and outdent, and Command-C copies the items as Markdown.
/// Command-Shift-Up and Down move the item with its branch, in both modes.
/// A drag from the text of a row to a different row selects whole items.
/// The window subtitle shows the time of the last command.
@MainActor
final class OutlineController: NSObject, NoteEditorDelegate, NSWindowDelegate {
    let model: OutlineModel
    let window: NSWindow
    let list: RowList
    /// Milliseconds of the last run of each command, with the layout and the display.
    private(set) var timings: [String: Double] = [:]
    private let theme: EditorTheme
    private let reading: ReadingSettings
    private var monitors: [Any] = []
    private var dragRow = -1
    private var draggingItems = false

    init(model: OutlineModel, settings: AppSettings) {
        self.model = model
        let dark = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        theme = dark ? .dark : .light
        reading = ReadingSettings(fontSize: settings.fontSize, lineHeight: settings.lineHeight, lineWidth: nil,
                                  hidesMarkdown: settings.hidesMarkdown)
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 700),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        list = RowList(root: model.root)
        super.init()
        window.title = "Outliner spike"
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.backgroundColor = Noir.background

        measureLines()
        list.makeCell = { [unowned self] in self.newCell() }
        list.onShow = { cell in cell.node?.height = cell.textHeight() }
        list.onKey = { [unowned self] e in self.navigationKey(e) }
        list.onCopy = { [unowned self] in self.copyItems() }
        let scroll = NSScrollView()
        scroll.documentView = list
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        scroll.contentView.postsBoundsChangedNotifications = true
        scroll.contentView.postsFrameChangedNotifications = true
        NotificationCenter.default.addObserver(self, selector: #selector(resized), name: NSView.frameDidChangeNotification, object: scroll.contentView)
        NotificationCenter.default.addObserver(self, selector: #selector(scrolled), name: NSView.boundsDidChangeNotification, object: scroll.contentView)
        window.contentView = scroll
        window.center()
        list.widthChanged()
        list.prepareCells(for: Double(NSScreen.main?.frame.height ?? 1200))
        installMonitors()
    }

    @objc private func scrolled() { list.needsLayout = true }
    @objc private func resized() { list.clipChanged() }

    func show() {
        window.makeKeyAndOrderFront(nil)
        if list.count > 0 { edit(row: 0, at: 0) }
    }

    private func newCell() -> RowCell {
        let editor = TextKit2Editor(theme: theme, reading: reading, scrolls: false)
        editor.delegate = self
        (editor.view as? NSTextView)?.drawsBackground = false
        let cell = RowCell(editor: editor)
        cell.onToggle = { [unowned self] n in self.timed(n.expanded ? "collapse" : "expand") { self.list.toggle(n) } }
        return cell
    }

    private func measureLines() {
        let probe = TextKit2Editor(theme: theme, reading: reading, scrolls: false)
        probe.view.frame = NSRect(x: 0, y: 0, width: 400, height: 10)
        probe.open("x")
        let one = RowCell.height(of: probe)
        // A wrapped line, not a second paragraph: the paragraphs of a row have spacing.
        probe.open(String(repeating: "x ", count: 400))
        let lines = (Double(("x " as NSString).size(withAttributes: [.font: NSFont(name: "IBMPlexSans", size: reading.fontSize) ?? .systemFont(ofSize: reading.fontSize)]).width) * 400 / (400 - 4)).rounded(.up)
        list.lineHeight = one
        list.lineStep = lines > 1 ? (RowCell.height(of: probe) - one) / (lines - 1) : one * 0.8
        let font = NSFont(name: "IBMPlexSans", size: reading.fontSize) ?? .systemFont(ofSize: reading.fontSize)
        list.charWidth = ("abcdefghijklmnopqrstuvwxyz " as NSString).size(withAttributes: [.font: font]).width / 27
    }


    // MARK: Typing mode

    private func node(of editor: any NoteEditor) -> OutlineNode? { (editor.view.superview as? RowCell)?.node }

    /// The cursor goes into the row of the item, which shows: at a location, or at an edge at x.
    func edit(_ n: OutlineNode, at location: Int? = nil, edge: EditorEdge? = nil, x: Double = 0) {
        var p = n.parent, changed = false
        while let q = p, q !== model.root {
            if !q.expanded { q.expanded = true; changed = true }
            p = q.parent
        }
        if changed { list.rebuild() }
        guard let row = list.row(of: n) else { return }
        edit(row: row, at: location, edge: edge, x: x)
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
        }
    }

    /// The item with the cursor, or the first selected item.
    var currentNode: OutlineNode? {
        if let v = window.firstResponder as? NSView, let cell = v.superview as? RowCell { return cell.node }
        return list.selectedNodes.first
    }

    func editorTextDidChange(_ editor: any NoteEditor) {
        guard let cell = editor.view.superview as? RowCell, let n = cell.node else { return }
        try? model.save(n, editor.takeChanges(), text: editor.text)
        let h = cell.textHeight()
        if abs((n.height ?? 0) - h) > 0.5 {
            n.height = h
            list.heightChanged(n)
        }
    }

    func editor(_ editor: any NoteEditor, leaveAt edge: EditorEdge, x: Double) -> Bool {
        guard let n = node(of: editor), let r = list.row(of: n) else { return false }
        let row = r + (edge == .top ? -1 : 1)
        guard row >= 0, row < list.count else { return false }
        timed("arrow to the next item") { edit(row: row, edge: edge == .top ? .bottom : .top, x: x) }
        return true
    }

    func editor(_ editor: any NoteEditor, didPress key: EditorKey) -> Bool {
        guard let n = node(of: editor) else { return false }
        let caret = editor.selection.location
        switch key {
        case .returnKey:
            timed("split") { split(n, at: caret) }
        case .backspaceAtStart:
            guard let r = list.row(of: n), r > 0, let above = list.node(at: r - 1) else { return false }
            timed("merge") { merge(n, into: above) }
        case .tab:
            timed("indent") { indent([n], caret: caret) }
        case .shiftTab:
            timed("outdent") { outdent([n], caret: caret) }
        case .escape:
            navigate(n)
        }
        return true
    }

    // MARK: Structure commands: the store, the copy of the tree, then the rows again.

    func split(_ n: OutlineNode, at caret: Int) {
        let intoChildren = !n.children.isEmpty && n.expanded
        guard let r = try? model.split(n, at: caret, intoChildren: intoChildren) else { return }
        n.height = nil
        n.estimate = nil
        list.cell(of: n)?.bind(n, force: true)
        list.rebuild()
        edit(r.node, at: 0)
    }

    func merge(_ n: OutlineNode, into target: OutlineNode) {
        guard let r = try? model.merge(n, into: target) else { return }
        if !target.children.isEmpty { target.expanded = true }
        target.height = nil
        target.estimate = nil
        list.cell(of: target)?.bind(target, force: true)
        list.rebuild()
        edit(target, at: r.caret)
    }

    func indent(_ nodes: [OutlineNode], caret: Int?) {
        for n in nodes {
            n.previousSibling?.expanded = true
            _ = try? model.indent(n)
            n.estimate = nil
        }
        list.rebuild()
        refocus(nodes, caret: caret)
    }

    func outdent(_ nodes: [OutlineNode], caret: Int?) {
        for n in nodes.reversed() {
            _ = try? model.outdent(n)
            n.estimate = nil
        }
        list.rebuild()
        refocus(nodes, caret: caret)
    }

    func move(_ n: OutlineNode, down: Bool, caret: Int?) {
        guard (try? model.move(n, down: down)) != nil else { return }
        list.rebuild()
        refocus([n], caret: caret)
    }

    /// After a command the cursor stays in place, or the items stay selected.
    private func refocus(_ nodes: [OutlineNode], caret: Int?) {
        if let caret, let n = nodes.first {
            edit(n, at: caret)
        } else {
            list.select(IndexSet(nodes.compactMap { list.row(of: $0) }))
        }
    }

    /// Only the items down to `depth` show; 1 shows the top level.
    func collapse(toDepth depth: Int) {
        func walk(_ n: OutlineNode, _ d: Int) {
            for c in n.children {
                c.expanded = d < depth - 1
                walk(c, d + 1)
            }
        }
        walk(model.root, 0)
        list.rebuild()
    }

    func expandAll() {
        func walk(_ n: OutlineNode) { for c in n.children { c.expanded = true; walk(c) } }
        walk(model.root)
        list.rebuild()
    }

    // MARK: Navigation mode

    func navigate(_ n: OutlineNode) {
        window.makeFirstResponder(list)
        if let r = list.row(of: n) { list.select([r]) }
    }

    /// The keys of the navigation mode that are commands. True if the key was a command.
    func navigationKey(_ e: NSEvent) -> Bool {
        let nodes = list.selectedNodes
        let shift = e.modifierFlags.contains(.shift)
        switch Int(e.keyCode) {
        case 36, 76: // Return
            if let n = nodes.first { edit(n) }
            return true
        case 48: // Tab
            timed(shift ? "outdent" : "indent") { shift ? outdent(nodes, caret: nil) : indent(nodes, caret: nil) }
            return true
        default:
            break
        }
        guard e.modifierFlags.intersection([.command, .control, .option]).isEmpty, let c = e.characters, let d = Int(c) else { return false }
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

    // MARK: Monitors: move keys and the drag to a selection of items

    private func installMonitors() {
        monitors.append(NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] e in
            guard let self, e.window === self.window,
                  e.modifierFlags.intersection([.command, .shift, .option, .control]) == [.command, .shift],
                  e.keyCode == 125 || e.keyCode == 126, let n = self.currentNode else { return e }
            let caret = (self.window.firstResponder as? NSTextView)?.selectedRange().location
            self.timed("move a branch") { self.move(n, down: e.keyCode == 125, caret: caret) }
            return nil
        } as Any)
        monitors.append(NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp]) { [weak self] e in
            guard let self, e.window === self.window, self.list.count > 0 else { return e }
            let row = self.list.row(atY: self.list.convert(e.locationInWindow, from: nil).y)
            switch e.type {
            case .leftMouseDown:
                self.dragRow = row
                self.draggingItems = false
            case .leftMouseDragged:
                guard self.dragRow >= 0, self.window.firstResponder is NSTextView || self.draggingItems else { return e }
                if row != self.dragRow { self.draggingItems = true }
                guard self.draggingItems else { return e }
                if self.window.firstResponder !== self.list { self.window.makeFirstResponder(self.list) }
                self.list.select(IndexSet(integersIn: min(row, self.dragRow)...max(row, self.dragRow)), anchor: self.dragRow)
                return nil
            default:
                self.dragRow = -1
            }
            return e
        } as Any)
    }

    func windowWillClose(_ notification: Notification) {
        for m in monitors { NSEvent.removeMonitor(m) }
        monitors = []
    }

    // MARK: Time

    /// Runs a command, lays out and draws the window, and keeps the time.
    func timed(_ name: String, _ f: () -> Void) {
        let t = Date()
        f()
        window.contentView?.layoutSubtreeIfNeeded()
        window.displayIfNeeded()
        let ms = Date().timeIntervalSince(t) * 1000
        timings[name] = ms
        window.subtitle = String(format: "%@: %.1f ms", name, ms)
    }
}
