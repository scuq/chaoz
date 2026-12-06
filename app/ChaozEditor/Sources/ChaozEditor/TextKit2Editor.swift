import AppKit
import QuartzCore

// The editor engine of phase 1: NSTextView with TextKit 2 (ADR-006).
//
// - Lazy styles: TextKit 2 asks the content storage delegate for each paragraph when it lays
//   it out, and the delegate styles that paragraph only. Opening a long note styles the screen.
// - The fence index tells the styler which lines are in a code block. If an edit adds or removes
//   a fence, the paragraphs after it are styled again, also lazily.
// - Open at a location lays out the fragment at the target and scrolls to it.
// - Changes for the save come from the text storage as splices in UTF-16 units.
// - Tables and tags: the paragraph gets attributes that a layout fragment of our own draws as
//   a grid and as pills (DecoratedFragment). Kerning aligns the columns; the text stays as it is.

@MainActor
public final class TextKit2Editor: NSObject, NoteEditor {
    public let view: NSView
    public weak var delegate: (any NoteEditorDelegate)?
    public var theme: EditorTheme { didSet { applyLook() } }
    public var reading: ReadingSettings { didSet { applyLook() } }

    private let textView: NSTextView
    private let scrollView: NSScrollView?
    private let fences = FenceIndex()
    private let undo = UndoManager()
    private var sheet: StyleSheet
    private var changes: [TextSplice] = []
    private var loading = false
    private var restyleFrom: Int?
    private var buffer: [UInt16] = []
    /// The column widths of each table, by the start of its first line, with the text of the table.
    private var tableWidths: [Int: (text: String, widths: [CGFloat])] = [:]
    /// The location of an edit in a table line: the whole table gets new styles after the edit.
    private var tableEdit: Int?
    /// True once a line that starts with "|" was laid out: before that, edits and moves of the
    /// cursor skip the table checks, which cost time in a long paragraph.
    private var seenTable = false
    /// The image of an attachment by its hash (F032). A line that is only `![name](att:HASH)`
    /// shows the image under it.
    public var imageProvider: ((String) -> NSImage?)? { didSet { restyle(from: 0) } }

    /// - Parameter scrolls: false for a small editor that grows with its text, such as a row of
    ///   the outliner; its owner scrolls.
    public init(theme: EditorTheme = .light, reading: ReadingSettings = ReadingSettings(), scrolls: Bool = true) {
        self.theme = theme
        self.reading = reading
        sheet = StyleSheet(theme: theme, reading: reading)
        if scrolls {
            let sv = FileTextView.scrollableTextView()
            sv.hasVerticalScroller = true
            sv.autohidesScrollers = true
            textView = sv.documentView as! NSTextView
            scrollView = sv
            view = sv
        } else {
            let tv = FileTextView(usingTextLayoutManager: true)
            tv.isVerticallyResizable = true
            tv.isHorizontallyResizable = false
            tv.textContainer?.widthTracksTextView = true
            textView = tv
            scrollView = nil
            view = tv
        }
        super.init()
        precondition(textView.textLayoutManager != nil, "the editor needs TextKit 2")
        (textView as? FileTextView)?.onFiles = { [weak self] files in self?.insertFiles(files) ?? false }
        textView.registerForDraggedTypes(textView.registeredDraggedTypes + [.png, .tiff, .fileURL])
        textView.isRichText = false
        textView.importsGraphics = false
        textView.allowsUndo = true
        textView.usesFindBar = true
        textView.isAutomaticQuoteSubstitutionEnabled = false
        textView.isAutomaticDashSubstitutionEnabled = false
        textView.isAutomaticTextReplacementEnabled = false
        textView.textContentStorage?.delegate = self
        textView.textLayoutManager?.delegate = self
        textView.textStorage?.delegate = self
        textView.delegate = self
        view.postsFrameChangedNotifications = true
        NotificationCenter.default.addObserver(self, selector: #selector(frameChanged),
                                               name: NSView.frameDidChangeNotification, object: view)
        applyLook()
    }

    // MARK: NoteEditor

    public func open(_ text: String, at location: Int = 0) {
        loading = true
        seenTable = false
        fences.rebuild(text as NSString)
        textView.textStorage?.setAttributedString(NSAttributedString(string: text, attributes: sheet.base))
        loading = false
        restyleFrom = nil
        changes = []
        undo.removeAllActions()
        let loc = max(0, min(location, (text as NSString).length))
        textView.setSelectedRange(NSRange(location: loc, length: 0))
        // A row of the outliner has no scroll view of its own: a scroll here would move the list.
        if scrollView == nil {
            return
        } else if loc == 0 {
            textView.scroll(.zero)
        } else {
            scrollToShow(loc)
        }
    }

    public var text: String { textView.string }

    public var isEditable: Bool {
        get { textView.isEditable }
        set { textView.isEditable = newValue }
    }

    public func takeChanges() -> [TextSplice] {
        defer { changes = [] }
        return changes
    }

    public var selection: EditorSelection {
        get { EditorSelection(textView.selectedRange()) }
        set {
            let len = (textView.string as NSString).length
            let loc = max(0, min(newValue.location, len))
            textView.setSelectedRange(NSRange(location: loc, length: max(0, min(newValue.length, len - loc))))
        }
    }

    public func perform(_ command: EditorCommand) {
        switch command {
        case .undo: undo.undo()
        case .redo: undo.redo()
        default:
            guard let e = MarkdownCommands.edit(command, in: textView.string as NSString, selection: selection) else { return }
            textView.breakUndoCoalescing()
            apply(e)
        }
    }

    /// One edit of a command, as one step of undo.
    private func apply(_ e: CommandEdit) {
        guard textView.shouldChangeText(in: e.range, replacementString: e.replacement) else { return }
        textView.textStorage?.replaceCharacters(in: e.range, with: e.replacement)
        textView.didChangeText()
        selection = e.selection
    }

    public func focus() {
        view.window?.makeFirstResponder(textView)
    }

    public func placeCaret(at edge: EditorEdge, x: Double) {
        let line = edge == .top ? firstLine() : lastLine()
        let y = line.map { $0.midY } ?? 0
        let origin = textView.textContainerOrigin
        let i = textView.characterIndexForInsertion(at: NSPoint(x: x + origin.x, y: y + origin.y))
        textView.setSelectedRange(NSRange(location: i, length: 0))
        focus()
    }

    public func simulate(_ input: EditorInput) {
        switch input {
        case .type(let s):
            for ch in s { textView.insertText(String(ch), replacementRange: textView.selectedRange()) }
        case .returnKey: textView.doCommand(by: #selector(NSResponder.insertNewline(_:)))
        case .backspace: textView.doCommand(by: #selector(NSResponder.deleteBackward(_:)))
        case .tab: textView.doCommand(by: #selector(NSResponder.insertTab(_:)))
        case .shiftTab: textView.doCommand(by: #selector(NSResponder.insertBacktab(_:)))
        case .escape: textView.doCommand(by: #selector(NSResponder.cancelOperation(_:)))
        case .up: textView.doCommand(by: #selector(NSResponder.moveUp(_:)))
        case .down: textView.doCommand(by: #selector(NSResponder.moveDown(_:)))
        }
    }

    public func flush() {
        if let w = view.window {
            w.contentView?.layoutSubtreeIfNeeded()
            w.displayIfNeeded()
        } else {
            view.layoutSubtreeIfNeeded()
        }
        CATransaction.flush()
    }

    public func isVisible(_ location: Int) -> Bool {
        guard let tlm = textView.textLayoutManager, let loc = textLocation(location) else { return false }
        let visible = textView.visibleRect
        let origin = textView.textContainerOrigin
        var on = false
        tlm.enumerateTextLayoutFragments(from: loc, options: []) { f in
            on = !f.layoutFragmentFrame.isEmpty && f.layoutFragmentFrame.offsetBy(dx: origin.x, dy: origin.y).intersects(visible)
            return false
        }
        return on
    }

    public func styles(at location: Int) -> Set<StyleName> {
        let s = textView.string as NSString
        let line = lineBody(s, s.lineRange(for: NSRange(location: min(location, s.length), length: 0)))
        let rel = location - line.location
        var out = Set<StyleName>()
        style(s, line) { r, name in if r.contains(rel) { out.insert(name) } }
        return out
    }

    // MARK: Styles

    /// Shows the images again, for example after an attachment arrived.
    public func refreshImages() { restyle(from: 0) }

    /// Turns pasted or dropped files into Markdown through the delegate, at the cursor.
    private func insertFiles(_ files: [(Data, String)]) -> Bool {
        guard let delegate else { return false }
        let parts = files.compactMap { delegate.editor(self, attach: $0.0, name: $0.1) }
        guard !parts.isEmpty else { return false }
        let range = textView.selectedRange()
        let s = textView.string as NSString
        // An image is a line of its own.
        let before = range.location > 0 && s.character(at: range.location - 1) != 10 ? "\n" : ""
        textView.insertText(before + parts.joined(separator: "\n") + "\n", replacementRange: range)
        return true
    }

    private func applyLook() {
        sheet = StyleSheet(theme: theme, reading: reading)
        tableWidths = [:]
        textView.typingAttributes = sheet.base
        textView.backgroundColor = sheet.background
        textView.drawsBackground = true
        scrollView?.backgroundColor = sheet.background
        textView.insertionPointColor = sheet.accent
        textView.selectedTextAttributes = [.backgroundColor: sheet.selection]
        updateInsets()
        restyle(from: 0)
    }

    /// Centers a column of `lineWidth` characters.
    private func updateInsets() {
        // A row of the outliner has its own indent: a small pad only.
        let pad = 48.0
        var side = scrollView == nil ? 2.0 : pad
        if let chars = reading.lineWidth {
            let column = Double(chars) * sheet.averageCharWidth
            side = max(pad, (view.bounds.width - column) / 2)
        }
        let inset = NSSize(width: side, height: scrollView == nil ? 2 : 28)
        if textView.textContainerInset != inset { textView.textContainerInset = inset }
    }

    @objc private func frameChanged() { updateInsets() }

    /// TextKit 2 builds the paragraphs from `from` again when it lays them out.
    private func restyle(from: Int) {
        guard let storage = textView.textStorage, let tcs = textView.textContentStorage else { return }
        let s = storage.string as NSString
        guard from <= s.length else { return }
        let start = s.lineRange(for: NSRange(location: from, length: 0)).location
        let range = NSRange(location: start, length: s.length - start)
        tcs.performEditingTransaction {
            storage.edited(.editedAttributes, range: range, changeInLength: 0)
        }
    }

    private func style(_ s: NSString, _ line: NSRange, _ emit: MarkdownStyler.Emit) {
        if buffer.count < line.length { buffer = [UInt16](repeating: 0, count: max(line.length, 256)) }
        let inFence = fences.inFence(line.location)
        buffer.withUnsafeMutableBufferPointer { p in
            s.getCharacters(p.baseAddress!, range: line)
            MarkdownStyler.style(UnsafeBufferPointer(rebasing: p[0..<line.length]), inFence: inFence, emit)
        }
    }

    private func lineBody(_ s: NSString, _ r: NSRange) -> NSRange {
        var len = r.length
        while len > 0 {
            let c = s.character(at: r.location + len - 1)
            if c == 10 || c == 13 { len -= 1 } else { break }
        }
        return NSRange(location: r.location, length: len)
    }

    fileprivate func paragraph(_ s: NSString, _ range: NSRange) -> NSTextParagraph {
        let line = lineBody(s, range)
        let cursor = isCursorLine(line)
        let (out, pipes, tags) = styled(s, range, line, hide: reading.hidesMarkdown && !cursor)
        if !pipes.isEmpty || isTableLine(s, line.location) {
            seenTable = true
            decorateTable(out, s, line, pipes: pipes, cursor: cursor)
        }
        if !cursor || !reading.hidesMarkdown, let image = imageLine(s, line), out.length > 0 {
            let width = max(40, textView.bounds.width - 2 * textView.textContainerInset.width - 8)
            let scale = min(1, width / max(1, image.size.width), ImageMark.maxHeight / max(1, image.size.height))
            let size = NSSize(width: image.size.width * scale, height: image.size.height * scale)
            let para = ((out.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle)?.mutableCopy() as? NSMutableParagraphStyle) ?? NSMutableParagraphStyle()
            para.paragraphSpacing += size.height + 8
            out.addAttribute(.paragraphStyle, value: para, range: NSRange(location: 0, length: out.length))
            out.addAttribute(ImageMark.key, value: ImageMark(image: image, size: size), range: NSRange(location: 0, length: 1))
            out.addAttribute(DecoratedFragment.marker, value: true, range: NSRange(location: 0, length: 1))
        }
        // The mark tells the layout delegate to make a DecoratedFragment, without a scan of the text.
        if (tags || out.attribute(TableRowMark.key, at: 0, effectiveRange: nil) != nil) && out.length > 0 {
            out.addAttribute(DecoratedFragment.marker, value: true, range: NSRange(location: 0, length: 1))
        }
        return NSTextParagraph(attributedString: out)
    }

    /// The image of a line that is only an image of an attachment.
    private func imageLine(_ s: NSString, _ line: NSRange) -> NSImage? {
        guard let provider = imageProvider, line.length > 70, line.length < 400 else { return nil }
        let text = s.substring(with: line).trimmingCharacters(in: .whitespaces)
        guard text.hasPrefix("!["), text.hasSuffix(")"), let open = text.range(of: "](att:") else { return nil }
        let hash = String(text[open.upperBound..<text.index(before: text.endIndex)])
        guard hash.count == 64 else { return nil }
        return provider(hash)
    }

    /// The styled text of one line, the positions of the pipes of a table row in it, and whether
    /// it has a tag.
    private func styled(_ s: NSString, _ range: NSRange, _ line: NSRange, hide: Bool) -> (NSMutableAttributedString, [Int], Bool) {
        let out = NSMutableAttributedString(string: s.substring(with: range), attributes: sheet.base)
        var pipes: [Int] = []
        var tags = false
        out.beginEditing()
        style(s, line) { r, name in
            let nr = NSRange(location: r.lowerBound, length: r.count)
            let ch = s.character(at: line.location + r.lowerBound)
            if name == .syntax && r.count == 1 && ch == 124 { pipes.append(r.lowerBound) }
            if name == .tag { tags = true }
            // The marks of a quote stay, as the list marks do: they show the structure.
            if hide && name == .syntax && ch != 62 {
                sheet.hide(out, range: nr)
            } else {
                sheet.apply(name, to: out, range: nr)
            }
        }
        out.endEditing()
        return (out, pipes, tags)
    }

    // MARK: Tables

    /// True if the line at `start` starts with "|" and is not in a code block.
    private func isTableLine(_ s: NSString, _ start: Int) -> Bool {
        var i = start
        while i < s.length && i - start < 3 && s.character(at: i) == 32 { i += 1 }
        return i < s.length && s.character(at: i) == 124 && !fences.inFence(start)
    }

    /// The lines of the table block around `line` (without line ends) and the index of `line`.
    /// A table has a header line and a delimiter line under it, as in GitHub Markdown.
    private func tableBlock(_ s: NSString, _ line: NSRange) -> (rows: [NSRange], index: Int)? {
        var above: [NSRange] = [], below: [NSRange] = []
        var r = s.lineRange(for: NSRange(location: line.location, length: 0))
        while r.location > 0 && above.count < 2000 {
            let prev = s.lineRange(for: NSRange(location: r.location - 1, length: 0))
            guard isTableLine(s, prev.location) else { break }
            above.append(lineBody(s, prev))
            r = prev
        }
        r = s.lineRange(for: NSRange(location: line.location, length: 0))
        while NSMaxRange(r) < s.length && below.count < 2000 {
            let next = s.lineRange(for: NSRange(location: NSMaxRange(r), length: 0))
            guard isTableLine(s, next.location) else { break }
            below.append(lineBody(s, next))
            r = next
        }
        let rows = above.reversed() + [line] + below
        guard rows.count >= 2, isRule(s, rows[1]) else { return nil }
        return (rows, above.count)
    }

    private func isRule(_ s: NSString, _ line: NSRange) -> Bool {
        var out = false
        style(s, line) { _, name in if name == .tableRule { out = true } }
        return out
    }

    /// The text ranges of the cells between the pipes.
    private func cells(_ pipes: [Int]) -> [NSRange] {
        guard pipes.count > 1 else { return [] }
        return (0..<(pipes.count - 1)).map { NSRange(location: pipes[$0] + 1, length: pipes[$0 + 1] - pipes[$0] - 1) }
    }

    /// The widest cell of each column, as the rows show outside the line of the cursor.
    private func columnWidths(_ s: NSString, _ rows: [NSRange]) -> [CGFloat] {
        let key = rows[0].location
        let text = s.substring(with: NSRange(location: key, length: NSMaxRange(rows[rows.count - 1]) - key))
        if let c = tableWidths[key], c.text == text { return c.widths }
        var widths: [CGFloat] = []
        for (k, row) in rows.enumerated() where k != 1 {
            let (a, pipes, _) = styled(s, row, row, hide: reading.hidesMarkdown)
            if k == 0 { for c in cells(pipes) { sheet.bold(a, c) } }
            for (j, cell) in cells(pipes).enumerated() {
                let w = cell.length > 0 ? a.attributedSubstring(from: cell).size().width : 0
                if j < widths.count { widths[j] = max(widths[j], w) } else { widths.append(w) }
            }
        }
        if tableWidths.count > 64 { tableWidths = [:] }
        tableWidths[key] = (text, widths)
        return widths
    }

    /// Lays out a table row: the header in bold, the columns aligned with kerning, and the pipes
    /// clear, because the fragment draws the grid. The line of the cursor keeps its Markdown
    /// (ADR-014); the delimiter line folds to a rule outside it.
    private func decorateTable(_ out: NSMutableAttributedString, _ s: NSString, _ line: NSRange, pipes: [Int], cursor: Bool) {
        guard let (rows, k) = tableBlock(s, line) else { return }
        let all = NSRange(location: 0, length: out.length)
        let mark = TableRowMark(first: k == 0, last: k == rows.count - 1, header: k == 0, rule: k == 1 && !cursor,
                                cursor: cursor, pipes: pipes, border: sheet.syntax, fill: sheet.tableFill)
        if mark.rule {
            sheet.hide(out, range: all)
            out.addAttributes([.paragraphStyle: sheet.tableRule, TableRowMark.key: mark], range: all)
            return
        }
        out.addAttributes([.paragraphStyle: sheet.tableRow, TableRowMark.key: mark], range: all)
        // The header in bold, without its pipes: a bold pipe is wider, and the columns move.
        if k == 0 { for c in cells(pipes) { sheet.bold(out, c) } }
        guard !cursor, k != 1 else { return }
        let widths = columnWidths(s, rows)
        let pad: CGFloat = 10
        var kern: [Int: CGFloat] = [:]
        let chars = out.string as NSString
        for (j, cell) in cells(pipes).enumerated() where j < widths.count {
            let w = cell.length > 0 ? out.attributedSubstring(from: cell).size().width : 0
            kern[pipes[j], default: 0] += pad
            // CoreText splits the kern of a space with the next character: the fill goes on the
            // last character that is not a space, or on the pipe of an empty cell.
            var last = NSMaxRange(cell) - 1
            while last >= cell.location && chars.character(at: last) == 32 { last -= 1 }
            kern[last >= cell.location ? last : pipes[j], default: 0] += widths[j] - w + pad
        }
        for (i, v) in kern { out.addAttribute(.kern, value: v, range: NSRange(location: i, length: 1)) }
        for p in pipes { out.addAttribute(.foregroundColor, value: NSColor.clear, range: NSRange(location: p, length: 1)) }
    }

    /// Styles the table around `location` again, after an edit changed the width of a column.
    private func restyleTable(at location: Int) {
        guard let storage = textView.textStorage, let tcs = textView.textContentStorage else { return }
        let s = storage.string as NSString
        guard location <= s.length else { return }
        var r = s.lineRange(for: NSRange(location: location, length: 0))
        while r.location > 0 {
            let prev = s.lineRange(for: NSRange(location: r.location - 1, length: 0))
            guard isTableLine(s, prev.location) else { break }
            r = NSUnionRange(prev, r)
        }
        while NSMaxRange(r) < s.length {
            let next = s.lineRange(for: NSRange(location: NSMaxRange(r), length: 0))
            guard isTableLine(s, next.location) else { break }
            r = NSUnionRange(r, next)
        }
        tcs.performEditingTransaction { storage.edited(.editedAttributes, range: r, changeInLength: 0) }
    }

    // MARK: Hidden marks

    /// The start of the line whose marks show, with hidesMarkdown.
    private var shownLine: Int?

    /// True if the selection touches the line (without its line end).
    private func isCursorLine(_ line: NSRange) -> Bool {
        let sel = textView.selectedRange()
        return sel.location <= line.location + line.length && sel.location + sel.length >= line.location
    }

    /// The marks of the old line hide and the marks of the new line show.
    fileprivate func selectionChanged() {
        if !movingVertically { goalX = nil }
        guard let storage = textView.textStorage, let tcs = textView.textContentStorage else { return }
        let s = storage.string as NSString
        let sel = textView.selectedRange()
        let now = s.lineRange(for: NSRange(location: min(sel.location, s.length), length: 0)).location
        guard now != shownLine || sel.length > 0 else { return }
        // A table row shows its Markdown on the line of the cursor, also without hidesMarkdown.
        let table = seenTable && isTableLine(s, now) || shownLine.map { $0 <= s.length && isTableLine(s, $0) } == true
        guard reading.hidesMarkdown || table else { shownLine = now; return }
        var ranges = [s.lineRange(for: sel)]
        if let old = shownLine, old <= s.length { ranges.append(s.lineRange(for: NSRange(location: old, length: 0))) }
        shownLine = now
        tcs.performEditingTransaction {
            for r in ranges { storage.edited(.editedAttributes, range: r, changeInLength: 0) }
        }
    }

    // MARK: Changes and keys

    fileprivate func didEdit(_ ts: NSTextStorage, _ actions: NSTextStorageEditActions, _ range: NSRange, _ delta: Int) {
        guard actions.contains(.editedCharacters) else { return }
        let s = ts.string as NSString
        if loading { return }
        if fences.edit(s, editedRange: range, delta: delta) {
            restyleFrom = min(restyleFrom ?? range.location, range.location)
        }
        if seenTable || s.character(at: min(range.location, max(0, s.length - 1))) == 124 {
            let start = s.lineRange(for: NSRange(location: min(range.location, s.length), length: 0)).location
            if isTableLine(s, start) { tableEdit = start }
        }
        record(TextSplice(at: range.location, delete: range.length - delta, insert: s.substring(with: range)))
    }

    /// Joins typing and backspaces in a row into one splice.
    private func record(_ c: TextSplice) {
        if var last = changes.last {
            let lastEnd = last.at + (last.insert as NSString).length
            if c.delete == 0 && c.at == lastEnd {
                last.insert += c.insert
                changes[changes.count - 1] = last
                return
            }
            if c.insert.isEmpty && last.insert.isEmpty && c.at + c.delete == last.at {
                changes[changes.count - 1] = TextSplice(at: c.at, delete: c.delete + last.delete, insert: "")
                return
            }
        }
        changes.append(c)
    }

    fileprivate func textChanged() {
        if let f = restyleFrom {
            restyleFrom = nil
            restyle(from: f)
        }
        if let t = tableEdit {
            tableEdit = nil
            restyleTable(at: t)
        }
        delegate?.editorTextDidChange(self)
    }

    fileprivate func command(_ sel: Selector) -> Bool {
        if sel == #selector(NSResponder.insertNewline(_:)) {
            if delegate?.editor(self, didPress: .returnKey) == true { return true }
            guard let e = MarkdownCommands.newline(in: textView.string as NSString, selection: selection) else { return false }
            apply(e)
            return true
        }
        let up = sel == #selector(NSResponder.moveUp(_:)), down = sel == #selector(NSResponder.moveDown(_:))
        if up || down {
            if let d = delegate, let c = caret() {
                if up, let line = firstLine(), c.midY < line.maxY, d.editor(self, leaveAt: .top, x: c.minX) { return true }
                if down, let line = lastLine(), c.midY > line.minY, d.editor(self, leaveAt: .bottom, x: c.minX) { return true }
            }
            return reading.hidesMarkdown && moveVertically(up: up)
        }
        guard let d = delegate else { return false }
        switch sel {
        case #selector(NSResponder.insertTab(_:)):
            return d.editor(self, didPress: .tab)
        case #selector(NSResponder.insertBacktab(_:)):
            return d.editor(self, didPress: .shiftTab)
        case #selector(NSResponder.cancelOperation(_:)), #selector(NSTextView.complete(_:)):
            return d.editor(self, didPress: .escape)
        case #selector(NSResponder.deleteBackward(_:)):
            let r = textView.selectedRange()
            return r.location == 0 && r.length == 0 && d.editor(self, didPress: .backspaceAtStart)
        default:
            return false
        }
    }

    /// The x of the cursor where a run of Up and Down started.
    private var goalX: Double?
    private var movingVertically = false

    /// Up or Down with hidden marks. TextKit picks the character by the x in the line with
    /// hidden marks; then the marks show and the text moves. So the cursor goes again to the x
    /// where the run of Up and Down started, in the line as it shows now.
    private func moveVertically(up: Bool) -> Bool {
        guard let x = goalX ?? caret().map({ Double($0.minX) }) else { return false }
        movingVertically = true
        defer { movingVertically = false }
        if up { textView.moveUp(nil) } else { textView.moveDown(nil) }
        if let tlm = textView.textLayoutManager, let loc = textLocation(textView.selectedRange().location) {
            tlm.enumerateTextLayoutFragments(from: loc, options: [.ensuresLayout]) { _ in false }
        }
        if let c = caret() {
            let origin = textView.textContainerOrigin
            let i = textView.characterIndexForInsertion(at: NSPoint(x: x + origin.x, y: c.midY + origin.y))
            textView.setSelectedRange(NSRange(location: i, length: 0))
        }
        goalX = x
        return true
    }

    /// For tests: the x of the cursor in the text container.
    public var caretX: Double? { caret().map { Double($0.minX) } }

    /// For tests: the frame of the character at `location`, in the coordinates of the text container.
    public func characterFrame(at location: Int) -> CGRect? {
        guard let tlm = textView.textLayoutManager, let tcs = textView.textContentStorage,
              let a = textLocation(location), let b = textLocation(location + 1),
              let r = NSTextRange(location: a, end: b) else { return nil }
        tlm.ensureLayout(for: tcs.documentRange)
        var frame: CGRect?
        tlm.enumerateTextSegments(in: r, type: .standard, options: [.rangeNotRequired]) { _, f, _, _ in
            frame = f
            return false
        }
        return frame
    }

    /// For tests: the image of the editor as it shows now.
    public func snapshot() -> NSBitmapImageRep? {
        flush()
        let v = scrollView ?? textView
        guard let rep = v.bitmapImageRepForCachingDisplay(in: v.bounds) else { return nil }
        v.cacheDisplay(in: v.bounds, to: rep)
        return rep
    }

    // MARK: Layout

    private func textLocation(_ offset: Int) -> NSTextLocation? {
        guard let tcs = textView.textContentStorage else { return nil }
        return tcs.location(tcs.documentRange.location, offsetBy: offset)
    }

    /// Lays out only the fragment at the target, then scrolls it to a third of the height.
    private func scrollToShow(_ offset: Int) {
        guard let tlm = textView.textLayoutManager, let loc = textLocation(offset) else { return }
        // The layout of the first screen gives the view the height of the new text. Without it,
        // the scroll stops at the end of the old text.
        view.layoutSubtreeIfNeeded()
        var frame = CGRect.zero
        tlm.enumerateTextLayoutFragments(from: loc, options: [.ensuresLayout]) { f in
            frame = f.layoutFragmentFrame
            return false
        }
        let height = scrollView?.contentView.bounds.height ?? 0
        textView.scroll(NSPoint(x: 0, y: max(0, frame.minY + textView.textContainerOrigin.y - height / 3)))
    }

    /// The frame of the cursor, in the coordinates of the text container.
    private func caret() -> CGRect? {
        guard let tlm = textView.textLayoutManager, let loc = textLocation(textView.selectedRange().location)
        else { return nil }
        var frame: CGRect?
        tlm.enumerateTextSegments(in: NSTextRange(location: loc), type: .selection, options: [.rangeNotRequired]) { _, f, _, _ in
            frame = f
            return false
        }
        return frame
    }

    private func firstLine() -> CGRect? {
        guard let tlm = textView.textLayoutManager, let tcs = textView.textContentStorage else { return nil }
        var line: CGRect?
        tlm.enumerateTextLayoutFragments(from: tcs.documentRange.location, options: [.ensuresLayout]) { f in
            line = f.textLineFragments.first.map {
                $0.typographicBounds.offsetBy(dx: f.layoutFragmentFrame.minX, dy: f.layoutFragmentFrame.minY)
            }
            return false
        }
        return line
    }

    private func lastLine() -> CGRect? {
        guard let tlm = textView.textLayoutManager, let tcs = textView.textContentStorage else { return nil }
        var line: CGRect?
        tlm.enumerateTextLayoutFragments(from: tcs.documentRange.endLocation, options: [.reverse, .ensuresLayout]) { f in
            line = f.textLineFragments.last.map {
                $0.typographicBounds.offsetBy(dx: f.layoutFragmentFrame.minX, dy: f.layoutFragmentFrame.minY)
            }
            return false
        }
        return line
    }
}

// MARK: Delegates of AppKit

extension TextKit2Editor: NSTextContentStorageDelegate {
    nonisolated public func textContentStorage(_ cs: NSTextContentStorage, textParagraphWith range: NSRange) -> NSTextParagraph? {
        // TextKit calls this on the main thread. The paragraph does not leave it.
        nonisolated(unsafe) var out: NSTextParagraph?
        MainActor.assumeIsolated {
            if let s = cs.textStorage?.string as NSString? { out = paragraph(s, range) }
        }
        return out
    }
}

extension TextKit2Editor: NSTextLayoutManagerDelegate {
    nonisolated public func textLayoutManager(_ m: NSTextLayoutManager, textLayoutFragmentFor location: NSTextLocation,
                                              in textElement: NSTextElement) -> NSTextLayoutFragment {
        let range = textElement.elementRange
        guard let p = textElement as? NSTextParagraph, DecoratedFragment.needs(p.attributedString) else {
            return NSTextLayoutFragment(textElement: textElement, range: range)
        }
        return DecoratedFragment(textElement: p, range: range)
    }
}

extension TextKit2Editor: NSTextStorageDelegate {
    nonisolated public func textStorage(_ ts: NSTextStorage, didProcessEditing actions: NSTextStorageEditActions,
                                        range: NSRange, changeInLength delta: Int) {
        MainActor.assumeIsolated { didEdit(ts, actions, range, delta) }
    }
}

extension TextKit2Editor: NSTextViewDelegate {
    nonisolated public func textView(_ textView: NSTextView, doCommandBy selector: Selector) -> Bool {
        MainActor.assumeIsolated { command(selector) }
    }

    nonisolated public func textDidChange(_ notification: Notification) {
        MainActor.assumeIsolated { textChanged() }
    }

    nonisolated public func textViewDidChangeSelection(_ notification: Notification) {
        MainActor.assumeIsolated { selectionChanged() }
    }

    nonisolated public func undoManager(for view: NSTextView) -> UndoManager? {
        MainActor.assumeIsolated { undo }
    }
}

// MARK: Style sheet

/// The fonts and colors for the style names, from the theme and the reading settings.
@MainActor
struct StyleSheet {
    let base: [NSAttributedString.Key: Any]
    let background, text, secondary, syntax, accent, selection: NSColor
    /// The fill of a tag pill and of the header row of a table.
    let pillFill, tableFill: NSColor
    let mono: NSFont
    let heads: [NSFont]
    /// The spacing of a heading line, by level.
    let headParas: [NSParagraphStyle]
    /// Table rows touch each other; the delimiter line folds to almost no height.
    let tableRow, tableRule: NSParagraphStyle
    let averageCharWidth: Double
    let hidden = NSFont.systemFont(ofSize: 0.01)
    private let fonts = FontCache()

    init(theme: EditorTheme, reading: ReadingSettings) {
        let size = CGFloat(reading.fontSize)
        let body = Self.font(theme.textFamily, size: size, mono: false)
        mono = Self.font(theme.monoFamily, size: size * 0.92, mono: true)
        heads = [1.9, 1.5, 1.25, 1.1, 1.0, 1.0].map {
            NSFontManager.shared.convert(body.withSize(size * $0), toHaveTrait: .boldFontMask)
        }
        background = Self.color(theme.background)
        text = Self.color(theme.text)
        secondary = Self.color(theme.secondary)
        syntax = Self.color(theme.syntax)
        accent = Self.color(theme.accent)
        selection = Self.color(theme.selection)
        pillFill = secondary.withAlphaComponent(0.22)
        tableFill = secondary.withAlphaComponent(0.12)
        let para = NSMutableParagraphStyle()
        para.lineHeightMultiple = CGFloat(reading.lineHeight)
        para.paragraphSpacing = size * 0.25
        base = [.font: body, .foregroundColor: text, .paragraphStyle: para]
        // Space above a heading: more for the higher levels, so the sections of a note stand apart.
        headParas = [1.2, 1.0, 0.8, 0.6, 0.5, 0.5].map { above in
            let h = para.mutableCopy() as! NSMutableParagraphStyle
            h.lineHeightMultiple = 1.1
            h.paragraphSpacingBefore = size * above
            h.paragraphSpacing = size * 0.45
            return h
        }
        let row = para.mutableCopy() as! NSMutableParagraphStyle
        row.lineHeightMultiple = 1.0
        row.paragraphSpacing = size * 0.45
        row.paragraphSpacingBefore = size * 0.45
        tableRow = row
        let rule = NSMutableParagraphStyle()
        rule.minimumLineHeight = 1
        rule.maximumLineHeight = 1
        tableRule = rule
        averageCharWidth = Double(("abcdefghijklmnopqrstuvwxyz " as NSString).size(withAttributes: [.font: body]).width) / 27
    }

    /// The family if it can load, with SF Pro for characters it does not have; else SF Pro or SF Mono.
    /// A direct lookup: the list of all font families costs about 33 ms at the start of the app.
    static func font(_ family: String, size: CGFloat, mono: Bool) -> NSFont {
        let system = mono ? NSFont.monospacedSystemFont(ofSize: size, weight: .regular) : NSFont.systemFont(ofSize: size)
        guard let f = NSFontManager.shared.font(withFamily: family, traits: [], weight: 5, size: size),
              f.familyName == family else { return system }
        let d = f.fontDescriptor.addingAttributes([.cascadeList: [NSFont.systemFont(ofSize: size).fontDescriptor]])
        return NSFont(descriptor: d, size: size) ?? f
    }

    static func color(_ c: EditorColor) -> NSColor {
        NSColor(srgbRed: c.red, green: c.green, blue: c.blue, alpha: c.alpha)
    }

    func apply(_ name: StyleName, to s: NSMutableAttributedString, range r: NSRange) {
        switch name {
        case .heading(let n):
            let k = max(1, min(n, 6)) - 1
            s.addAttributes([.font: heads[k], .foregroundColor: accent, .paragraphStyle: headParas[k]], range: r)
        case .strong: trait(.boldFontMask, s, r)
        case .emphasis: trait(.italicFontMask, s, r)
        case .strikethrough:
            s.addAttributes([.strikethroughStyle: NSUnderlineStyle.single.rawValue, .foregroundColor: secondary], range: r)
        case .code: s.addAttribute(.font, value: mono, range: r)
        case .codeBlock: s.addAttributes([.font: mono, .foregroundColor: secondary], range: r)
        case .fence: s.addAttributes([.font: mono, .foregroundColor: syntax], range: r)
        case .quote: s.addAttribute(.foregroundColor, value: secondary, range: r)
        case .listMark: s.addAttribute(.foregroundColor, value: syntax, range: r)
        case .task: s.addAttributes([.font: mono, .foregroundColor: accent], range: r)
        case .doneText:
            s.addAttributes([.strikethroughStyle: NSUnderlineStyle.single.rawValue, .foregroundColor: secondary], range: r)
        case .link: s.addAttribute(.foregroundColor, value: accent, range: r)
        case .tag: s.addAttributes([.foregroundColor: accent, DecoratedFragment.pill: pillFill], range: r)
        case .syntax: s.addAttribute(.foregroundColor, value: syntax, range: r)
        case .tableRow: break
        case .tableRule: s.addAttribute(.foregroundColor, value: syntax, range: r)
        }
    }

    func bold(_ s: NSMutableAttributedString, _ r: NSRange) { trait(.boldFontMask, s, r) }

    /// A hidden mark stays in the text, with almost no width and no color.
    func hide(_ s: NSMutableAttributedString, range r: NSRange) {
        s.addAttributes([.font: hidden, .foregroundColor: NSColor.clear], range: r)
    }

    /// NSFontManager.convert is slow, and a long paragraph has hundreds of bold and italic runs.
    private func trait(_ t: NSFontTraitMask, _ s: NSMutableAttributedString, _ r: NSRange) {
        s.enumerateAttribute(.font, in: r) { v, sub, _ in
            guard let f = v as? NSFont else { return }
            let key = FontKey(font: f, trait: t.rawValue)
            let converted = fonts.converted[key] ?? {
                let c = NSFontManager.shared.convert(f, toHaveTrait: t)
                fonts.converted[key] = c
                return c
            }()
            s.addAttribute(.font, value: converted, range: sub)
        }
    }
}

private struct FontKey: Hashable {
    let font: NSFont
    let trait: UInt
}

/// The bold and italic forms of the fonts of one style sheet.
private final class FontCache {
    var converted: [FontKey: NSFont] = [:]
}

// MARK: Tables and tags

/// The facts about one table row that its layout fragment needs to draw the grid.
final class TableRowMark: NSObject {
    static let key = NSAttributedString.Key("chaoz.tableRow")
    let first, last, header, rule, cursor: Bool
    /// The positions of the pipes in the paragraph.
    let pipes: [Int]
    let border, fill: NSColor

    init(first: Bool, last: Bool, header: Bool, rule: Bool, cursor: Bool, pipes: [Int], border: NSColor, fill: NSColor) {
        self.first = first
        self.last = last
        self.header = header
        self.rule = rule
        self.cursor = cursor
        self.pipes = pipes
        self.border = border
        self.fill = fill
    }
}

/// The layout fragment of a paragraph with a tag or of a table row. It draws the pills behind
/// the tags, and the grid of the table: lines at the pipes and between the rows.
final class DecoratedFragment: NSTextLayoutFragment {
    /// The fill color of a tag pill, on the range of the tag.
    static let pill = NSAttributedString.Key("chaoz.pill")

    /// On the first character of a paragraph with a tag or of a table row.
    static let marker = NSAttributedString.Key("chaoz.decorated")

    static func needs(_ a: NSAttributedString) -> Bool {
        a.length > 0 && a.attribute(marker, at: 0, effectiveRange: nil) != nil
    }

    private var text: NSAttributedString? { (textElement as? NSTextParagraph)?.attributedString }

    override var renderingSurfaceBounds: CGRect {
        super.renderingSurfaceBounds.union(CGRect(origin: .zero, size: layoutFragmentFrame.size)).insetBy(dx: -6, dy: 0)
    }

    override func draw(at point: CGPoint, in ctx: CGContext) {
        guard let a = text else { return super.draw(at: point, in: ctx) }
        if let mark = a.attribute(ImageMark.key, at: 0, effectiveRange: nil) as? ImageMark, let last = textLineFragments.last {
            let x = point.x + (textLineFragments.first?.typographicBounds.minX ?? 0)
            let y = point.y + last.typographicBounds.maxY + 4
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
            mark.image.draw(in: NSRect(x: x, y: y, width: mark.size.width, height: mark.size.height), from: .zero,
                            operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
            NSGraphicsContext.restoreGraphicsState()
        }
        let row = a.length > 0 ? a.attribute(TableRowMark.key, at: 0, effectiveRange: nil) as? TableRowMark : nil
        if let row, row.header, let (l, r) = edges(row, point) {
            ctx.setFillColor(row.fill.cgColor)
            ctx.fill(CGRect(x: l, y: point.y, width: r - l, height: layoutFragmentFrame.height))
        }
        drawPills(a, point, ctx)
        super.draw(at: point, in: ctx)
        if let row { drawGrid(row, point, ctx) }
    }

    /// The x of the middle of the pipe at `i` in the paragraph, in the drawing.
    private func pipeX(_ i: Int, _ point: CGPoint) -> CGFloat? {
        guard let lf = textLineFragments.first(where: { NSLocationInRange(i, $0.characterRange) }) else { return nil }
        let a = lf.locationForCharacter(at: i).x, b = lf.locationForCharacter(at: i + 1).x
        return point.x + lf.typographicBounds.minX + (a + b) / 2
    }

    private func edges(_ row: TableRowMark, _ point: CGPoint) -> (CGFloat, CGFloat)? {
        guard let f = row.pipes.first, let l = row.pipes.last, let x0 = pipeX(f, point), let x1 = pipeX(l, point), x1 > x0
        else { return nil }
        return (x0, x1)
    }

    private func drawGrid(_ row: TableRowMark, _ point: CGPoint, _ ctx: CGContext) {
        guard !row.rule, let (l, r) = edges(row, point) else { return }
        let top = point.y, bottom = point.y + layoutFragmentFrame.height
        ctx.setStrokeColor(row.border.cgColor)
        ctx.setLineWidth(1)
        // Each row draws the line above it; the next fragment can paint over the bottom edge.
        var lines: [(CGPoint, CGPoint)] = [(CGPoint(x: l, y: top + 0.5), CGPoint(x: r, y: top + 0.5))]
        if row.last { lines.append((CGPoint(x: l, y: bottom - 0.5), CGPoint(x: r, y: bottom - 0.5))) }
        // The line of the cursor shows its Markdown: its pipes are not at the columns.
        if !row.cursor {
            for p in row.pipes {
                guard let x = pipeX(p, point) else { continue }
                let px = x.rounded() + 0.5
                lines.append((CGPoint(x: px, y: top), CGPoint(x: px, y: bottom)))
            }
        }
        for (a, b) in lines {
            ctx.move(to: a)
            ctx.addLine(to: b)
        }
        ctx.strokePath()
    }

    /// One pass over the lines and the tags, both in text order; lines outside the clip are skipped.
    private func drawPills(_ a: NSAttributedString, _ point: CGPoint, _ ctx: CGContext) {
        var pills: [(NSRange, NSColor)] = []
        a.enumerateAttribute(Self.pill, in: NSRange(location: 0, length: a.length)) { v, range, _ in
            if let c = v as? NSColor { pills.append((range, c)) }
        }
        guard !pills.isEmpty else { return }
        let clip = ctx.boundingBoxOfClipPath
        var k = 0
        for lf in textLineFragments {
            let lr = lf.characterRange
            let top = point.y + lf.typographicBounds.minY, bottom = point.y + lf.typographicBounds.maxY
            while k < pills.count && NSMaxRange(pills[k].0) <= lr.location { k += 1 }
            guard bottom >= clip.minY && top <= clip.maxY else { continue }
            var j = k
            while j < pills.count && pills[j].0.location < NSMaxRange(lr) {
                let (range, color) = pills[j]
                j += 1
                let part = NSIntersectionRange(range, lr)
                guard part.length > 0,
                      let font = a.attribute(.font, at: range.location, effectiveRange: nil) as? NSFont else { continue }
                let x0 = lf.locationForCharacter(at: part.location).x
                let x1 = lf.locationForCharacter(at: NSMaxRange(part)).x
                let base = top + lf.glyphOrigin.y
                let rect = CGRect(x: point.x + lf.typographicBounds.minX + x0 - 4, y: base - font.ascender - 2,
                                  width: x1 - x0 + 8, height: font.ascender - font.descender + 4)
                ctx.setFillColor(color.cgColor)
                ctx.addPath(CGPath(roundedRect: rect, cornerWidth: rect.height / 2, cornerHeight: rect.height / 2, transform: nil))
                ctx.fillPath()
            }
        }
    }
}

/// The image of an attachment under its line (F032).
final class ImageMark: NSObject {
    static let key = NSAttributedString.Key("chaoz.image")
    /// The highest image in the text, in points.
    static let maxHeight: CGFloat = 320
    let image: NSImage
    let size: NSSize

    init(image: NSImage, size: NSSize) {
        self.image = image
        self.size = size
    }
}

/// The text view of the editor. A paste or a drop of images or files gives them to the editor,
/// which asks its delegate for the Markdown of each (F032). Text pastes as before.
final class FileTextView: NSTextView {
    var onFiles: (([(Data, String)]) -> Bool)?

    /// The files or the image on a pasteboard, or nil if it has text or nothing else.
    static func files(_ pb: NSPasteboard) -> [(Data, String)]? {
        if let urls = pb.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL], !urls.isEmpty {
            let files = urls.compactMap { u in (try? Data(contentsOf: u)).map { ($0, u.lastPathComponent) } }
            return files.isEmpty ? nil : files
        }
        if pb.string(forType: .string) != nil { return nil }
        if let png = pb.data(forType: .png) { return [(png, "image.png")] }
        if let tiff = pb.data(forType: .tiff), let png = NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:]) {
            return [(png, "image.png")]
        }
        return nil
    }

    override func paste(_ sender: Any?) {
        if isEditable, let files = Self.files(.general), onFiles?(files) == true { return }
        super.paste(sender)
    }

    override func draggingEntered(_ sender: any NSDraggingInfo) -> NSDragOperation {
        if isEditable, Self.files(sender.draggingPasteboard) != nil { return .copy }
        return super.draggingEntered(sender)
    }

    override func draggingUpdated(_ sender: any NSDraggingInfo) -> NSDragOperation {
        if isEditable, Self.files(sender.draggingPasteboard) != nil {
            let at = characterIndexForInsertion(at: convert(sender.draggingLocation, from: nil))
            setSelectedRange(NSRange(location: at, length: 0))
            return .copy
        }
        return super.draggingUpdated(sender)
    }

    override func performDragOperation(_ sender: any NSDraggingInfo) -> Bool {
        if isEditable, let files = Self.files(sender.draggingPasteboard) {
            let at = characterIndexForInsertion(at: convert(sender.draggingLocation, from: nil))
            setSelectedRange(NSRange(location: at, length: 0))
            return onFiles?(files) ?? false
        }
        return super.performDragOperation(sender)
    }
}
