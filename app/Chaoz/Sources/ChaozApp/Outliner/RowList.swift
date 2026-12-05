import AppKit
import ChaozCore
import ChaozEditor

/// The list of rows of the outliner (F011): our own view, not NSOutlineView, which needs about
/// 25 µs for each row that a change moves and misses the 16 ms budget at 10,000 rows (ADR-008).
///
/// The rows are a flat array of the visible items, made again after each structure command. The
/// top of each row comes from a prefix sum of the heights; a row at a position is a binary search.
/// Only the rows on the screen have a view with an editor, and the views are used again.
@MainActor
final class RowList: NSView {
    private(set) var root: OutlineNode
    let indent = 16.0
    var inlineNote = false
    /// The rows of the note view in the order of the note text (F021); nil gives the note, then
    /// its children.
    var parts: (() -> [OutlineNode]?)?
    private var hasParts = false
    /// The branch in focus (F014): only it and its items show, in the outline view.
    var hoist: OutlineNode?
    var proseLineWidth: Int?
    var itemMenu: ((Int) -> NSMenu?)?
    private let edgeInset = 4.0
    private let outlineLabel = NSTextField(labelWithString: "Outline")
    /// The label over the items. Its commands are in the Outline and View menus (F025).
    private var outlineLabelHeight: Double {
        if inlineNote { return hasParts ? 0 : 32 }
        return rows.count > 1 || hoist != nil ? 24 : 0
    }
    /// The left and right space of the rows. With a line width, the note text and the items are
    /// one centered column, in the note view and in the outline view alike, as the text of a note
    /// without items is.
    private var sideInset: Double {
        guard let chars = proseLineWidth else { return edgeInset }
        return max(edgeInset, (bounds.width - Double(chars) * charWidth - RowCell.textX) / 2)
    }
    private var columnWidth: Double { max(0, bounds.width - sideInset * 2) }
    /// A new view for a row, with its editor.
    var makeCell: () -> RowCell = { fatalError("set makeCell") }
    /// A cell shows an item for the first time: measure it.
    var onShow: ((RowCell) -> Void)?
    /// The keys and the copy of the navigation mode.
    var onKey: ((NSEvent) -> Bool)?
    var onCopy: (() -> Void)?
    /// Done items and their branches do not show (F016).
    var hidesDone = false
    /// A double-click on a row: edit it (ADR-020).
    var onDoubleClick: ((Int, NSEvent) -> Void)?

    private(set) var rows: [OutlineNode] = []
    private(set) var depths: [Int] = []
    private var tops: [Double] = [0]
    private var index: [ObjectIdentifier: Int] = [:]
    private var shown: [ObjectIdentifier: RowCell] = [:]
    private var pool: [RowCell] = []
    /// The selected rows of the navigation mode, and the row where a Shift selection starts.
    private(set) var selection = IndexSet()
    private var anchor = 0
    /// The height of a row with one line, of each more line, and the width of a character.
    var lineHeight = 24.0, lineStep = 20.0, charWidth = 8.0
    var reading = ReadingSettings()

    init(root: OutlineNode) {
        self.root = root
        super.init(frame: .zero)
        outlineLabel.font = .systemFont(ofSize: 11, weight: .semibold)
        outlineLabel.textColor = Noir.secondaryText
        addSubview(outlineLabel)
        rebuild()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override var isFlipped: Bool { true }
    override var acceptsFirstResponder: Bool { true }

    var count: Int { rows.count }
    func node(at row: Int) -> OutlineNode? { rows.indices.contains(row) ? rows[row] : nil }
    func row(of n: OutlineNode) -> Int? { index[ObjectIdentifier(n)] }
    func cell(at row: Int) -> RowCell? { node(at: row).flatMap { shown[ObjectIdentifier($0)] } }
    func cell(of n: OutlineNode) -> RowCell? { shown[ObjectIdentifier(n)] }
    /// All views of rows, shown or in the pool: for a change of the theme or the reading settings.
    var allCells: [RowCell] { Array(shown.values) + pool }

    /// Shows a new tree, read again from the store: all views go back to the pool.
    func reset(root r: OutlineNode) {
        for c in shown.values { recycle(c) }
        shown = [:]
        selection = []
        root = r
        rebuild()
    }

    // MARK: Rows and positions

    /// Makes the rows from the tree and the expanded state.
    func rebuild() {
        rows.removeAll(keepingCapacity: true)
        depths.removeAll(keepingCapacity: true)
        func walk(_ n: OutlineNode, _ depth: Int) {
            for c in n.children {
                if hidesDone, c.state == .done { continue }
                rows.append(c)
                depths.append(depth)
                if c.expanded { walk(c, depth + 1) }
            }
        }
        hasParts = false
        if let h = hoist, inlineNote || !isInTree(h) { hoist = nil }
        outlineLabel.stringValue = hoist.map(breadcrumb) ?? "Outline"
        if let h = hoist {
            rows.append(h)
            depths.append(0)
            if h.expanded { walk(h, 1) }
        } else if inlineNote, let parts = parts?() {
            hasParts = true
            for p in parts {
                if p.proseStart != nil { rows.append(p); depths.append(0); continue }
                if hidesDone, p.state == .done { continue }
                rows.append(p)
                depths.append(1)
                if p.expanded { walk(p, 2) }
            }
        } else {
            walk(root, 0)
        }
        index.removeAll(keepingCapacity: true)
        for (i, n) in rows.enumerated() { index[ObjectIdentifier(n)] = i }
        tops = [Double](repeating: 0, count: rows.count + 1)
        sumHeights(from: 0)
        selection = selection.filteredIndexSet { $0 < rows.count }
        needsLayout = true
    }

    private func height(_ i: Int) -> Double {
        let n = rows[i]
        if let h = n.height { return h }
        if let e = n.estimate { return e }
        let isTitle = n.parent === root || n === hoist
        let scale = isTitle ? RowCell.titleScale : 1
        let checkWidth = n.state != .none && !(inlineNote && i == 0) ? RowCell.checkWidth : 0
        let width = max(60, rowWidth(depths[i]) - RowCell.textX - checkWidth - 8)
        let lines = max(1, (Double((n.text as NSString).length) * charWidth * scale / width).rounded(.up))
        let e = (lineHeight + (lines - 1) * lineStep) * scale + RowCell.rowPadding
        n.estimate = e
        return e
    }

    private func sumHeights(from start: Int) {
        guard !rows.isEmpty else {
            outlineLabel.isHidden = true
            tops = [0]
            resize()
            return
        }
        if start == 0 { tops[0] = edgeInset }
        for i in start..<rows.count {
            tops[i + 1] = tops[i] + height(i) + (i == 0 ? outlineLabelHeight : 0)
        }
        let labelHeight = outlineLabelHeight
        outlineLabel.isHidden = labelHeight == 0
        resize()
        if labelHeight > 0 {
            // Under the text of the title, in both views.
            let x = sideInset + RowCell.textX
            let h = outlineLabel.fittingSize.height
            outlineLabel.frame = NSRect(x: x, y: tops[1] - (labelHeight + h) / 2,
                                        width: max(0, bounds.width - x), height: h)
        }
        // The lines of the levels show only in the note view: a switch of the view clears them.
        needsDisplay = true
    }

    private func resize() {
        let clip = enclosingScrollView?.contentView.bounds.size ?? bounds.size
        let size = NSSize(width: clip.width, height: max(tops.last ?? 0, clip.height))
        if frame.size != size { setFrameSize(size) }
    }

    /// The row at a position, the last row below the end.
    func row(atY y: Double) -> Int {
        var lo = 0, hi = rows.count - 1
        while lo < hi {
            let mid = (lo + hi + 1) / 2
            if tops[mid] <= y { lo = mid } else { hi = mid - 1 }
        }
        return max(0, lo)
    }

    private func rowWidth(_ depth: Int) -> Double {
        max(min(120, columnWidth), columnWidth - Double(depth) * indent)
    }

    /// True while the item is in the tree of the root, not in the trash or merged away.
    private func isInTree(_ n: OutlineNode) -> Bool {
        var x = n
        while let p = x.parent {
            guard p.children.contains(where: { $0 === x }) else { return false }
            if p === root { return true }
            x = p
        }
        return false
    }

    /// The path to the branch in focus, from the note: "Note › Topic › Item".
    private func breadcrumb(_ n: OutlineNode) -> String {
        var names: [String] = []
        var x: OutlineNode? = n.parent
        while let p = x, p !== root {
            names.insert(NotePreview.title(p.text), at: 0)
            x = p.parent
        }
        return names.joined(separator: " › ")
    }

    /// A row of the note text in the note view: no selection and no item commands.
    func isProse(_ i: Int) -> Bool {
        guard inlineNote, rows.indices.contains(i) else { return false }
        return rows[i].proseStart != nil || rows[i] === root.children.first
    }

    func rect(of row: Int) -> NSRect {
        let width = rowWidth(depths[row])
        let x = sideInset + columnWidth - width
        let height = tops[row + 1] - tops[row] - (row == 0 ? outlineLabelHeight : 0)
        return NSRect(x: x, y: tops[row], width: width, height: height)
    }

    /// The height of an item changed, for example while the user types.
    func heightChanged(_ n: OutlineNode) {
        guard let i = row(of: n) else { return }
        sumHeights(from: i)
        needsLayout = true
    }

    /// The scroll view changed its size: a new width makes each height old.
    func clipChanged() {
        let w = enclosingScrollView?.contentView.bounds.width ?? bounds.width
        if abs(w - bounds.width) > 0.5 { widthChanged() } else { resize() }
        needsLayout = true
    }

    /// A new width: each estimate is old.
    func widthChanged() {
        for n in rows { n.estimate = nil; n.height = nil }
        resize()
        sumHeights(from: 0)
        needsLayout = true
    }

    func scrollTo(row: Int) {
        guard rows.indices.contains(row) else { return }
        scrollToVisible(rect(of: row))
    }

    // MARK: Views of the rows on the screen

    override func layout() {
        super.layout()
        placeCells()
    }

    override func draw(_ dirtyRect: NSRect) {
        guard inlineNote, rows.count > 1 else { return }
        Noir.secondaryText.withAlphaComponent(0.35).setFill()
        let first = row(atY: dirtyRect.minY)
        let last = row(atY: dirtyRect.maxY)
        for row in first...last where depths[row] > 1 {
            let frame = rect(of: row)
            NSRect(x: frame.minX - indent + 10, y: frame.minY, width: 1, height: frame.height).fill()
        }
    }

    private func placeCells() {
        guard !rows.isEmpty else {
            for c in shown.values { recycle(c) }
            shown = [:]
            return
        }
        // The first row on the screen keeps its place when rows above it get their measured height.
        let anchor = row(atY: visibleRect.minY)
        let offset = visibleRect.minY - tops[anchor]
        // Twice at most: a measured height moves the rows below it.
        for _ in 0..<2 {
            let visible = visibleRect.insetBy(dx: 0, dy: -100)
            let first = row(atY: visible.minY), last = row(atY: visible.maxY)
            var keep: [ObjectIdentifier: RowCell] = [:]
            var measured = Int.max
            for i in first...last {
                let n = rows[i], key = ObjectIdentifier(n)
                let cell = shown.removeValue(forKey: key) ?? reuse()
                cell.editsProse = isProse(i)
                var settings = reading
                // The list centers the column; the note text has no width of its own.
                settings.lineWidth = nil
                cell.setReading(settings, isTitle: n.parent === root || n === hoist)
                cell.bind(n)
                cell.frame = rect(of: i)
                cell.show(selected: selection.contains(i), children: !n.children.isEmpty, expanded: n.expanded)
                keep[key] = cell
                if n.height == nil {
                    onShow?(cell)
                    if n.height != nil, abs(n.height! - cell.frame.height) > 0.5 { measured = min(measured, i) }
                }
            }
            // The row with the cursor stays, also off the screen, so that typing goes on.
            for (key, c) in shown {
                if let fr = window?.firstResponder as? NSView, fr.isDescendant(of: c), let n = c.node, let i = row(of: n) {
                    c.frame = rect(of: i)
                    keep[key] = c
                } else {
                    recycle(c)
                }
            }
            shown = keep
            guard measured < Int.max else { return }
            sumHeights(from: measured)
            if measured < anchor, let clip = enclosingScrollView?.contentView {
                clip.scroll(to: NSPoint(x: 0, y: tops[anchor] + offset))
                enclosingScrollView?.reflectScrolledClipView(clip)
            }
        }
    }

    /// Makes the views for the rows of a full screen before the first command: a new editor
    /// costs about 0.5 ms.
    func prepareCells(for height: Double) {
        let n = Int((height + 200) / max(1, lineHeight)) + 4 - pool.count - shown.count
        guard n > 0 else { return }
        for _ in 0..<n {
            let c = makeCell()
            c.isHidden = true
            addSubview(c)
            pool.append(c)
        }
    }

    private func reuse() -> RowCell {
        if let c = pool.popLast() { c.isHidden = false; return c }
        let c = makeCell()
        addSubview(c)
        return c
    }

    private func recycle(_ c: RowCell) {
        c.isHidden = true
        pool.append(c)
    }

    // MARK: Navigation mode

    func select(_ rows: IndexSet, anchor a: Int? = nil) {
        let picked = rows.filteredIndexSet { !isProse($0) }
        selection = picked
        if let a { anchor = a } else if let f = picked.first { anchor = f }
        if let f = picked.first { scrollTo(row: f) }
        needsLayout = true
    }

    var selectedNodes: [OutlineNode] { selection.compactMap { node(at: $0) } }

    override func keyDown(with e: NSEvent) {
        if onKey?(e) == true { return }
        switch Int(e.keyCode) {
        case 125, 126: moveSelection(by: e.keyCode == 125 ? 1 : -1, extend: e.modifierFlags.contains(.shift))
        case 123: collapseOrParent()
        case 124: expandCurrent()
        default: super.keyDown(with: e)
        }
    }

    /// Down or Up (j, k): the next item, past the note text; with `extend`, more items.
    func moveSelection(by step: Int, extend: Bool) {
        let current = selection.last ?? 0
        var next = current + step
        while isProse(next) { next += step }
        if !rows.indices.contains(next) { next = current }
        if isProse(next) { return }
        if extend {
            select(IndexSet(integersIn: min(anchor, next)...max(anchor, next)), anchor: anchor)
        } else {
            select([next])
        }
    }

    /// Left (h): collapse the item, or select its parent.
    func collapseOrParent() {
        let current = selection.last ?? 0
        guard !isProse(current), let n = node(at: current) else { return }
        if n.expanded, !n.children.isEmpty {
            n.expanded = false
            rebuild()
            select([current])
        } else if let p = n.parent, let r = row(of: p), !isProse(r) {
            select([r])
        }
    }

    /// Right (l): expand the item.
    func expandCurrent() {
        let current = selection.last ?? 0
        guard let n = node(at: current), !n.children.isEmpty, !n.expanded else { return }
        n.expanded = true
        rebuild()
        select([current])
    }

    /// g g and G: the first or the last item.
    func selectEdge(last: Bool) {
        let all = Array(rows.indices).filter { !isProse($0) }
        if let r = last ? all.last : all.first { select([r]) }
    }

    @objc func copy(_ sender: Any?) { onCopy?() }

    /// Undo of the commands of the command mode (F015); the text of a row has the undo of its editor.
    var onUndo: (() -> Void)?
    /// Paste in the command mode: the lines become items (F017).
    var onPaste: (() -> Void)?
    @objc func paste(_ sender: Any?) { onPaste?() }
    var undoName: (() -> String?)?
    @objc func undo(_ sender: Any?) { onUndo?() }

    /// Command-A in the command mode: all items.
    override func selectAll(_ sender: Any?) {
        select(IndexSet(integersIn: 0..<rows.count), anchor: 0)
    }

    override func menu(for event: NSEvent) -> NSMenu? {
        let p = convert(event.locationInWindow, from: nil)
        let row = row(atY: p.y)
        guard rows.indices.contains(row), rect(of: row).contains(p) else { return nil }
        return itemMenu?(row)
    }

    override func mouseDown(with e: NSEvent) {
        window?.makeFirstResponder(self)
        let y = convert(e.locationInWindow, from: nil).y
        let i = row(atY: y)
        if i == 0, outlineLabelHeight > 0, y >= tops[1] - outlineLabelHeight { return }
        if e.clickCount == 2, !e.modifierFlags.contains(.shift) {
            onDoubleClick?(i, e)
            return
        }
        if e.modifierFlags.contains(.shift) {
            select(IndexSet(integersIn: min(anchor, i)...max(anchor, i)), anchor: anchor)
        } else {
            select([i])
        }
    }

    /// Expands or collapses the item from its triangle.
    func toggle(_ n: OutlineNode) {
        n.expanded.toggle()
        rebuild()
    }
}

extension RowList: NSMenuItemValidation {
    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        guard item.action == #selector(undo(_:)) else { return true }
        let name = undoName?()
        item.title = name.map { "Undo " + $0 } ?? "Undo"
        return name != nil
    }
}

/// A row: a triangle or a bullet, and the editor of the item. A selected row has a lighter or
/// darker gray with a bar of Blood Red (ADR-018).
@MainActor
final class RowCell: NSView {
    static let textX = 20.0
    static let titleScale = 1.15
    static let rowPadding = 4.0
    let editor: TextKit2Editor
    private(set) var node: OutlineNode?
    var onToggle: ((OutlineNode) -> Void)?
    /// A click on the box of a task.
    var onCheck: ((OutlineNode) -> Void)?
    private let marker = NSButton()
    private let check = NSButton()
    private var shownState: TaskState?
    static let checkWidth = 17.0
    private static let boxes: [NSImage?] = [
        NSImage(systemSymbolName: "square", accessibilityDescription: "Open task")?.withSymbolConfiguration(.init(pointSize: 12, weight: .regular)),
        NSImage(systemSymbolName: "checkmark.square.fill", accessibilityDescription: "Done task")?.withSymbolConfiguration(.init(pointSize: 12, weight: .regular)),
    ]
    private var selected = false
    private var isTitle = false
    var editsProse = false
    private var markerKind = -1
    /// A bullet, an open branch, a closed branch: made once, because a symbol image is slow to make.
    private static let markers: [NSImage?] = [
        NSImage(systemSymbolName: "circle.fill", accessibilityDescription: nil)?.withSymbolConfiguration(.init(pointSize: 5, weight: .semibold)),
        NSImage(systemSymbolName: "chevron.down", accessibilityDescription: "Collapse")?.withSymbolConfiguration(.init(pointSize: 10, weight: .semibold)),
        NSImage(systemSymbolName: "chevron.right", accessibilityDescription: "Expand")?.withSymbolConfiguration(.init(pointSize: 10, weight: .semibold)),
    ]

    init(editor: TextKit2Editor) {
        self.editor = editor
        super.init(frame: NSRect(x: 0, y: 0, width: 400, height: 24))
        marker.isBordered = false
        marker.imagePosition = .imageOnly
        marker.contentTintColor = Noir.secondaryText
        marker.target = self
        marker.action = #selector(toggle)
        marker.frame = NSRect(x: 2, y: 4, width: 16, height: 16)
        addSubview(marker)
        check.isBordered = false
        check.imagePosition = .imageOnly
        check.contentTintColor = Noir.secondaryText
        check.target = self
        check.action = #selector(checked)
        check.frame = NSRect(x: 2, y: 4, width: 16, height: 16)
        check.isHidden = true
        addSubview(check)
        editor.view.frame = NSRect(x: Self.textX, y: 0, width: 400 - Self.textX, height: 24)
        editor.view.autoresizingMask = [.width]
        addSubview(editor.view)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override var isFlipped: Bool { true }

    /// A click on a row that is not in the edit goes to the list, which selects the row; only the
    /// row in the edit takes clicks in its text (ADR-020).
    override func hitTest(_ p: NSPoint) -> NSView? {
        guard let v = super.hitTest(p) else { return nil }
        if editsProse || v === marker || v === check { return v }
        if let fr = window?.firstResponder as? NSView, fr.isDescendant(of: editor.view) || fr === editor.view { return v }
        return self
    }

    override func menu(for event: NSEvent) -> NSMenu? { superview?.menu(for: event) }

    override func mouseDown(with e: NSEvent) { superview?.mouseDown(with: e) }

    /// Shows the item. An editor that shows the item keeps its cursor and undo, unless `force`.
    func bind(_ n: OutlineNode, force: Bool = false) {
        guard force || node !== n || editor.text != n.text else { return }
        node = n
        _ = editor.takeChanges()
        editor.open(n.text)
        needsLayout = true
    }

    func setReading(_ settings: ReadingSettings, isTitle: Bool) {
        if self.isTitle != isTitle {
            self.isTitle = isTitle
            needsDisplay = true
        }
        var settings = settings
        if isTitle { settings.fontSize = (settings.fontSize * Self.titleScale).rounded() }
        guard editor.reading != settings else { return }
        editor.reading = settings
        needsLayout = true
        (editor.view as? NSTextView)?.drawsBackground = false
    }

    func show(selected s: Bool, children: Bool, expanded: Bool) {
        if s != selected { selected = s; needsDisplay = true }
        let kind = children ? (expanded ? 1 : 2) : 0
        if kind != markerKind {
            markerKind = kind
            marker.image = Self.markers[kind]
            marker.isEnabled = children
        }
        let state = node?.state ?? .none
        marker.isHidden = editsProse || !children && (isTitle || state != .none)
        check.frame.origin.x = Self.textX
        updateEditorFrame(hasTask: state != .none)
        check.isHidden = editsProse || state == .none
        if state != shownState {
            shownState = state
            check.image = Self.boxes[state == .done ? 1 : 0]
            check.contentTintColor = state == .done ? Noir.bloodRed : Noir.secondaryText
        }
        let alpha = !editsProse && state == .done ? 0.45 : 1.0
        if editor.view.alphaValue != alpha { editor.view.alphaValue = alpha }
    }

    private func updateEditorFrame(hasTask: Bool) {
        // The note text starts where the text of a title starts in the outline view.
        let x = editsProse ? Self.textX : Self.textX + (hasTask ? Self.checkWidth : 0)
        let frame = NSRect(x: x, y: Self.rowPadding / 2, width: max(1, bounds.width - x - 4),
                           height: max(1, bounds.height - Self.rowPadding))
        if editor.view.frame != frame {
            editor.view.frame = frame
            needsLayout = true
        }
    }

    /// The bullet or triangle and the box stand at the middle of the capital letters of the first
    /// line, at each text size.
    override func layout() {
        super.layout()
        let mid = firstLineMid()
        marker.frame.origin.y = (mid - marker.frame.height / 2).rounded()
        check.frame.origin.y = (mid - check.frame.height / 2).rounded()
    }

    private func firstLineMid() -> Double {
        guard let tv = editor.view as? NSTextView, let lm = tv.textLayoutManager else { return bounds.midY }
        let start = lm.documentRange.location
        if let firstPosition = NSTextRange(location: start, end: start) {
            lm.ensureLayout(for: firstPosition)
        }
        guard let f = lm.textLayoutFragment(for: start), let line = f.textLineFragments.first else {
            return min(bounds.midY, editor.view.frame.minY + editor.reading.fontSize)
        }
        // The middle of the capital letters: the baseline less half the cap height.
        let font = (tv.textStorage?.length ?? 0) > 0
            ? tv.textStorage?.attribute(.font, at: 0, effectiveRange: nil) as? NSFont
            : tv.typingAttributes[.font] as? NSFont
        let top = editor.view.frame.minY + tv.textContainerInset.height + f.layoutFragmentFrame.minY + line.typographicBounds.minY
        guard let font else { return top + line.typographicBounds.height / 2 }
        return top + line.glyphOrigin.y - font.capHeight / 2
    }

    @objc private func toggle() { if let n = node { onToggle?(n) } }
    @objc private func checked() { if let n = node { onCheck?(n) } }

    override func draw(_ dirtyRect: NSRect) {
        guard selected, !editsProse else { return }
        let r = bounds.insetBy(dx: 0, dy: 1)
        Noir.selectedRow.withAlphaComponent(0.30).setFill()
        NSBezierPath(roundedRect: r, xRadius: 7, yRadius: 7).fill()
        let markerHeight = min(8.0, r.height)
        let y = min(max(r.minY, firstLineMid() - markerHeight / 2), r.maxY - markerHeight)
        Noir.bloodRed.setFill()
        NSBezierPath(roundedRect: NSRect(x: 0, y: y.rounded(), width: 2, height: markerHeight),
                     xRadius: 1, yRadius: 1).fill()
    }

    func textHeight() -> Double {
        Self.height(of: editor) + Self.rowPadding
    }

    static func height(of editor: TextKit2Editor) -> Double {
        guard let tv = editor.view as? NSTextView, let lm = tv.textLayoutManager else { return 24 }
        lm.ensureLayout(for: lm.documentRange)
        return (lm.usageBoundsForTextContainer.height + tv.textContainerInset.height * 2).rounded(.up)
    }
}
