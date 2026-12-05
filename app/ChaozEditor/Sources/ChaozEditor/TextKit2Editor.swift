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

    /// - Parameter scrolls: false for a small editor that grows with its text, such as a row of
    ///   the outliner; its owner scrolls.
    public init(theme: EditorTheme = .light, reading: ReadingSettings = ReadingSettings(), scrolls: Bool = true) {
        self.theme = theme
        self.reading = reading
        sheet = StyleSheet(theme: theme, reading: reading)
        if scrolls {
            let sv = NSTextView.scrollableTextView()
            sv.hasVerticalScroller = true
            sv.autohidesScrollers = true
            textView = sv.documentView as! NSTextView
            scrollView = sv
            view = sv
        } else {
            let tv = NSTextView(usingTextLayoutManager: true)
            tv.isVerticallyResizable = true
            tv.isHorizontallyResizable = false
            tv.textContainer?.widthTracksTextView = true
            textView = tv
            scrollView = nil
            view = tv
        }
        super.init()
        precondition(textView.textLayoutManager != nil, "the editor needs TextKit 2")
        textView.isRichText = false
        textView.importsGraphics = false
        textView.allowsUndo = true
        textView.usesFindBar = true
        textView.isAutomaticQuoteSubstitutionEnabled = false
        textView.isAutomaticDashSubstitutionEnabled = false
        textView.isAutomaticTextReplacementEnabled = false
        textView.textContentStorage?.delegate = self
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

    private func applyLook() {
        sheet = StyleSheet(theme: theme, reading: reading)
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
        let pad = 24.0
        var side = scrollView == nil ? 2.0 : pad
        if let chars = reading.lineWidth {
            let column = Double(chars) * sheet.averageCharWidth
            side = max(pad, (view.bounds.width - column) / 2)
        }
        let inset = NSSize(width: side, height: scrollView == nil ? 2 : pad)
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
        let out = NSMutableAttributedString(string: s.substring(with: range), attributes: sheet.base)
        let line = lineBody(s, range)
        let hide = reading.hidesMarkdown && !isCursorLine(line)
        out.beginEditing()
        style(s, line) { r, name in
            let nr = NSRange(location: r.lowerBound, length: r.count)
            // The marks of a quote stay, as the list marks do: they show the structure.
            if hide && name == .syntax && s.character(at: line.location + r.lowerBound) != 62 {
                sheet.hide(out, range: nr)
            } else {
                sheet.apply(name, to: out, range: nr)
            }
        }
        out.endEditing()
        return NSTextParagraph(attributedString: out)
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
        guard reading.hidesMarkdown, let storage = textView.textStorage, let tcs = textView.textContentStorage else { return }
        let s = storage.string as NSString
        let sel = textView.selectedRange()
        let now = s.lineRange(for: NSRange(location: min(sel.location, s.length), length: 0)).location
        guard now != shownLine || sel.length > 0 else { return }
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
    let mono: NSFont
    let heads: [NSFont]
    let averageCharWidth: Double
    let hidden = NSFont.systemFont(ofSize: 0.01)
    private let fonts = FontCache()

    init(theme: EditorTheme, reading: ReadingSettings) {
        let size = CGFloat(reading.fontSize)
        let body = Self.font(theme.textFamily, size: size, mono: false)
        mono = Self.font(theme.monoFamily, size: size * 0.92, mono: true)
        heads = [1.6, 1.35, 1.2, 1.1, 1.0, 1.0].map {
            NSFontManager.shared.convert(body.withSize(size * $0), toHaveTrait: .boldFontMask)
        }
        background = Self.color(theme.background)
        text = Self.color(theme.text)
        secondary = Self.color(theme.secondary)
        syntax = Self.color(theme.syntax)
        accent = Self.color(theme.accent)
        selection = Self.color(theme.selection)
        let para = NSMutableParagraphStyle()
        para.lineHeightMultiple = CGFloat(reading.lineHeight)
        para.paragraphSpacing = size * 0.25
        base = [.font: body, .foregroundColor: text, .paragraphStyle: para]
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
        case .heading(let n): s.addAttribute(.font, value: heads[max(1, min(n, 6)) - 1], range: r)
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
        case .tag: s.addAttribute(.foregroundColor, value: accent, range: r)
        case .syntax: s.addAttribute(.foregroundColor, value: syntax, range: r)
        }
    }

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
