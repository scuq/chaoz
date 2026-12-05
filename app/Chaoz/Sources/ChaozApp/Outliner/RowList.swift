import AppKit
import ChaozEditor

/// The list of rows of the outliner (F011): our own view, not NSOutlineView, which needs about
/// 25 µs for each row that a change moves and misses the 16 ms budget at 10,000 rows (ADR-008).
///
/// The rows are a flat array of the visible items, made again after each structure command. The
/// top of each row comes from a prefix sum of the heights; a row at a position is a binary search.
/// Only the rows on the screen have a view with an editor, and the views are used again.
@MainActor
final class RowList: NSView {
    let root: OutlineNode
    let indent = 20.0
    /// A new view for a row, with its editor.
    var makeCell: () -> RowCell = { fatalError("set makeCell") }
    /// A cell shows an item for the first time: measure it.
    var onShow: ((RowCell) -> Void)?
    /// The keys and the copy of the navigation mode.
    var onKey: ((NSEvent) -> Bool)?
    var onCopy: (() -> Void)?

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

    init(root: OutlineNode) {
        self.root = root
        super.init(frame: .zero)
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

    // MARK: Rows and positions

    /// Makes the rows from the tree and the expanded state.
    func rebuild() {
        rows.removeAll(keepingCapacity: true)
        depths.removeAll(keepingCapacity: true)
        func walk(_ n: OutlineNode, _ depth: Int) {
            for c in n.children {
                rows.append(c)
                depths.append(depth)
                if c.expanded { walk(c, depth + 1) }
            }
        }
        walk(root, 0)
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
        let width = max(100, bounds.width - Double(depths[i]) * indent - RowCell.textX - 4)
        let lines = max(1, (Double((n.text as NSString).length) * charWidth / width).rounded(.up))
        let e = lineHeight + (lines - 1) * lineStep
        n.estimate = e
        return e
    }

    private func sumHeights(from start: Int) {
        guard !rows.isEmpty else { tops = [0]; resize(); return }
        for i in start..<rows.count { tops[i + 1] = tops[i] + height(i) }
        resize()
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

    func rect(of row: Int) -> NSRect {
        let x = Double(depths[row]) * indent
        return NSRect(x: x, y: tops[row], width: bounds.width - x, height: tops[row + 1] - tops[row])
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
                cell.bind(n)
                cell.frame = rect(of: i)
                cell.show(selected: selection.contains(i), children: !n.children.isEmpty, expanded: n.expanded)
                keep[key] = cell
                if n.height == nil {
                    onShow?(cell)
                    if n.height != nil, abs(n.height! - (tops[i + 1] - tops[i])) > 0.5 { measured = min(measured, i) }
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
        selection = rows
        if let a { anchor = a } else if let f = rows.first { anchor = f }
        if let f = rows.first { scrollTo(row: f) }
        needsLayout = true
    }

    var selectedNodes: [OutlineNode] { selection.compactMap { node(at: $0) } }

    override func keyDown(with e: NSEvent) {
        if onKey?(e) == true { return }
        let shift = e.modifierFlags.contains(.shift)
        let current = selection.last ?? 0
        switch Int(e.keyCode) {
        case 125, 126: // Down, Up
            let next = max(0, min(rows.count - 1, current + (e.keyCode == 125 ? 1 : -1)))
            if shift {
                select(IndexSet(integersIn: min(anchor, next)...max(anchor, next)), anchor: anchor)
            } else {
                select([next])
            }
        case 123: // Left: collapse, or to the parent
            guard let n = node(at: current) else { return }
            if n.expanded, !n.children.isEmpty {
                n.expanded = false
                rebuild()
                select([current])
            } else if let p = n.parent, let r = row(of: p) {
                select([r])
            }
        case 124: // Right: expand
            guard let n = node(at: current), !n.children.isEmpty, !n.expanded else { return }
            n.expanded = true
            rebuild()
            select([current])
        default:
            super.keyDown(with: e)
        }
    }

    @objc func copy(_ sender: Any?) { onCopy?() }

    override func mouseDown(with e: NSEvent) {
        window?.makeFirstResponder(self)
        let i = row(atY: convert(e.locationInWindow, from: nil).y)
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

/// A row: a triangle or a bullet, and the editor of the item. A selected row has a lighter or
/// darker gray with a bar of Blood Red (ADR-018).
@MainActor
final class RowCell: NSView {
    static let textX = 18.0
    let editor: TextKit2Editor
    private(set) var node: OutlineNode?
    var onToggle: ((OutlineNode) -> Void)?
    private let marker = NSButton()
    private var selected = false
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
        marker.frame = NSRect(x: 0, y: 4, width: 16, height: 16)
        addSubview(marker)
        editor.view.frame = NSRect(x: Self.textX, y: 0, width: 400 - Self.textX, height: 24)
        editor.view.autoresizingMask = [.width, .height]
        addSubview(editor.view)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override var isFlipped: Bool { true }

    /// Shows the item. An editor that shows the item keeps its cursor and undo, unless `force`.
    func bind(_ n: OutlineNode, force: Bool = false) {
        guard force || node !== n || editor.text != n.text else { return }
        node = n
        _ = editor.takeChanges()
        editor.open(n.text)
    }

    func show(selected s: Bool, children: Bool, expanded: Bool) {
        if s != selected { selected = s; needsDisplay = true }
        let kind = children ? (expanded ? 1 : 2) : 0
        if kind != markerKind {
            markerKind = kind
            marker.image = Self.markers[kind]
            marker.isEnabled = children
        }
    }

    @objc private func toggle() { if let n = node { onToggle?(n) } }

    override func draw(_ dirtyRect: NSRect) {
        guard selected else { return }
        let r = bounds.insetBy(dx: 0, dy: 1)
        Noir.selectedRow.setFill()
        NSBezierPath(roundedRect: r, xRadius: 5, yRadius: 5).fill()
        Noir.bloodRed.setFill()
        NSRect(x: r.minX, y: r.minY + 4, width: 3, height: r.height - 8).fill()
    }

    /// The height of the text at the width of the row.
    func textHeight() -> Double {
        if editor.view.frame.width != bounds.width - Self.textX {
            editor.view.frame.size.width = bounds.width - Self.textX
        }
        return Self.height(of: editor)
    }

    static func height(of editor: TextKit2Editor) -> Double {
        guard let tv = editor.view as? NSTextView, let lm = tv.textLayoutManager else { return 24 }
        lm.ensureLayout(for: lm.documentRange)
        return (lm.usageBoundsForTextContainer.height + tv.textContainerInset.height * 2).rounded(.up)
    }
}
