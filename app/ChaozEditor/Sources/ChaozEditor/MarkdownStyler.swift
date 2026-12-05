import Foundation

// The styler gives style names for ranges of one line, not attributes of AppKit (ADR-006), so
// that each editor engine can use it. It is for the display only: the parser of the core is the
// truth for the structure (ADR-012), and a test compares the two. The styler reads one line and
// knows only whether the line is in a code block, which the fence index tells it.

/// The name of a style. The editor maps each name to fonts and colors.
public enum StyleName: Hashable, Sendable {
    case heading(Int)
    case strong, emphasis, strikethrough
    /// Inline code, with its backticks.
    case code
    /// A line in a fenced code block.
    case codeBlock
    /// A line that opens or closes a code block.
    case fence
    /// Each line of a block quote.
    case quote
    /// The mark of a list item, such as "- " or "1. ".
    case listMark
    /// The mark "[ ]" or "[x]" of a task.
    case task(done: Bool)
    /// The text of a done task.
    case doneText
    /// A link, "[text](url)" or "[[name]]".
    case link
    /// A tag, such as #idea or #area/project.
    case tag
    /// A line of a table: it starts with "|". The pipes are `.syntax`; the cells get inline styles.
    /// The editor decides from the lines around it whether the line is in a table.
    case tableRow
    /// The delimiter line of a table, such as "|---|:--:|".
    case tableRule
    /// A Markdown character, such as * or #. The editor shows it quieter.
    case syntax
}

/// One styled range. Positions are in UTF-16 units.
public struct StyledRun: Hashable, Sendable {
    public var range: Range<Int>
    public var style: StyleName

    public init(range: Range<Int>, style: StyleName) {
        self.range = range
        self.style = style
    }
}

public enum MarkdownStyler {
    public typealias Emit = (Range<Int>, StyleName) -> Void

    private static let sp: UInt16 = 32, hash: UInt16 = 35, star: UInt16 = 42, plus: UInt16 = 43
    private static let dash: UInt16 = 45, dot: UInt16 = 46, gt: UInt16 = 62, lb: UInt16 = 91
    private static let bs: UInt16 = 92, rb: UInt16 = 93, under: UInt16 = 95, bt: UInt16 = 96
    private static let lp: UInt16 = 40, rp: UInt16 = 41, tilde: UInt16 = 126, x: UInt16 = 120, X: UInt16 = 88
    private static let pipe: UInt16 = 124, colon: UInt16 = 58

    /// The position of the "|" that starts a table line (after up to three spaces), or nil.
    public static func tableStart(_ c: UnsafeBufferPointer<UInt16>) -> Int? {
        var i = 0
        while i < 3 && i < c.count && c[i] == sp { i += 1 }
        return i < c.count && c[i] == pipe ? i : nil
    }

    /// True if the line from `i` has only "|", "-", ":", and spaces, with at least one "-".
    private static func isTableRule(_ c: UnsafeBufferPointer<UInt16>, _ i: Int) -> Bool {
        var dash = false
        for k in i..<c.count {
            switch c[k] {
            case Self.dash: dash = true
            case pipe, colon, sp, 9: break
            default: return false
            }
        }
        return dash
    }

    /// True if the line opens or closes a code block: up to three spaces, then ```.
    public static func isFence(_ c: UnsafeBufferPointer<UInt16>) -> Bool {
        var i = 0
        while i < 3 && i < c.count && c[i] == sp { i += 1 }
        return i + 2 < c.count && c[i] == bt && c[i + 1] == bt && c[i + 2] == bt
    }

    /// Calls `emit` for each styled run of one line, without its line end. Later runs go over
    /// earlier ones: the line styles first, then the inline styles, then the Markdown characters.
    public static func style(_ c: UnsafeBufferPointer<UInt16>, inFence: Bool, _ emit: Emit) {
        let n = c.count
        if n == 0 { return }
        if isFence(c) { emit(0..<n, .fence); return }
        if inFence { emit(0..<n, .codeBlock); return }
        if let t = tableStart(c) {
            if isTableRule(c, t) {
                emit(0..<n, .tableRule)
                emit(t..<n, .syntax)
                return
            }
            emit(0..<n, .tableRow)
            var k = t, cell = t + 1
            while k < n {
                if c[k] == bs && k + 1 < n { k += 2; continue }
                if c[k] == bt { k = skipCode(c, k, n); continue }
                if c[k] == pipe {
                    if k > cell { inline(c, cell, k, emit) }
                    emit(k..<(k + 1), .syntax)
                    cell = k + 1
                }
                k += 1
            }
            if cell < n { inline(c, cell, n, emit) }
            return
        }
        var p = 0
        var quoted = false
        while true {
            var i = p
            while i < n && i - p < 3 && c[i] == sp { i += 1 }
            guard i < n && c[i] == gt else { break }
            if !quoted { emit(0..<n, .quote); quoted = true }
            var e = i + 1
            if e < n && c[e] == sp { e += 1 }
            emit(i..<e, .syntax)
            p = e
        }
        var i = p
        while i < n && c[i] == sp { i += 1 }
        if i - p <= 3 {
            var h = 0
            while i + h < n && h < 7 && c[i + h] == hash { h += 1 }
            if h >= 1 && h <= 6 && (i + h == n || c[i + h] == sp) {
                let e = min(n, i + h + 1)
                emit(p..<n, .heading(h))
                emit(i..<e, .syntax)
                inline(c, e, n, emit)
                return
            }
        }
        var mark = -1
        if i + 1 < n && (c[i] == dash || c[i] == star || c[i] == plus) && c[i + 1] == sp {
            mark = i + 2
        } else {
            var d = i
            while d < n && d - i < 9 && c[d] >= 48 && c[d] <= 57 { d += 1 }
            if d > i && d + 1 < n && (c[d] == dot || c[d] == rp) && c[d + 1] == sp { mark = d + 2 }
        }
        var start = p
        if mark > 0 {
            emit(i..<mark, .listMark)
            start = mark
            let m = mark
            if m + 3 < n && c[m] == lb && c[m + 2] == rb && c[m + 3] == sp
                && (c[m + 1] == sp || c[m + 1] == x || c[m + 1] == X) {
                let done = c[m + 1] != sp
                emit(m..<(m + 3), .task(done: done))
                start = m + 4
                if done && start < n { emit(start..<n, .doneText) }
            }
        }
        inline(c, start, n, emit)
    }

    /// The runs of one line, for a line as a string.
    public static func runs(line: String, inFence: Bool = false) -> [StyledRun] {
        let u = Array(line.utf16)
        var out: [StyledRun] = []
        u.withUnsafeBufferPointer { b in style(b, inFence: inFence) { out.append(StyledRun(range: $0, style: $1)) } }
        return out
    }

    /// The runs of a full document, with positions in the document.
    public static func runs(document text: String) -> [StyledRun] {
        let u = Array(text.utf16)
        let fences = FenceIndex()
        fences.rebuild(text as NSString)
        var out: [StyledRun] = []
        u.withUnsafeBufferPointer { all in
            var s = 0
            while s <= u.count {
                var e = s
                while e < u.count && u[e] != 10 { e += 1 }
                var b = e
                if b > s && u[b - 1] == 13 { b -= 1 }
                let line = UnsafeBufferPointer(rebasing: all[s..<b])
                style(line, inFence: fences.inFence(s)) { r, name in
                    out.append(StyledRun(range: (r.lowerBound + s)..<(r.upperBound + s), style: name))
                }
                s = e + 1
            }
        }
        return out
    }

    private static func isSpace(_ ch: UInt16) -> Bool { ch == sp || ch == 9 }

    private static func isAlnum(_ ch: UInt16) -> Bool {
        (ch >= 48 && ch <= 57) || (ch >= 65 && ch <= 90) || (ch >= 97 && ch <= 122) || ch > 127
    }

    private static func isPunct(_ ch: UInt16) -> Bool {
        (ch >= 33 && ch <= 47) || (ch >= 58 && ch <= 64) || (ch >= 91 && ch <= 96) || (ch >= 123 && ch <= 126)
    }

    private static func inline(_ c: UnsafeBufferPointer<UInt16>, _ from: Int, _ to: Int, _ emit: Emit) {
        var i = from
        while i < to {
            let ch = c[i]
            if ch == bs && i + 1 < to && isPunct(c[i + 1]) {
                i += 2
            } else if ch == bt {
                i = codeSpan(c, i, to, emit)
            } else if ch == star || ch == under || ch == tilde {
                i = delimited(c, i, to, emit)
            } else if ch == lb {
                i = link(c, i, to, emit)
            } else if ch == hash && (i == 0 || isSpace(c[i - 1])) && i + 1 < to && isAlnum(c[i + 1]) {
                var j = i + 1
                while j < to && !isSpace(c[j]) { j += 1 }
                emit(i..<j, .tag)
                i = j
            } else {
                i += 1
            }
        }
    }

    /// A code span: a run of backticks up to a run of the same length.
    private static func codeSpan(_ c: UnsafeBufferPointer<UInt16>, _ i: Int, _ to: Int, _ emit: Emit) -> Int {
        var k = i
        while k < to && c[k] == bt { k += 1 }
        let len = k - i
        var j = k
        while j < to {
            if c[j] == bt {
                var e = j
                while e < to && c[e] == bt { e += 1 }
                if e - j == len {
                    emit(i..<e, .code)
                    emit(i..<k, .syntax)
                    emit(j..<e, .syntax)
                    return e
                }
                j = e
            } else {
                j += 1
            }
        }
        return k
    }

    /// Strong (** or __), emphasis (* or _), or strikethrough (~~), up to a run of the same length.
    private static func delimited(_ c: UnsafeBufferPointer<UInt16>, _ i: Int, _ to: Int, _ emit: Emit) -> Int {
        let ch = c[i]
        var k = i
        while k < to && c[k] == ch { k += 1 }
        let len = k - i
        let style: StyleName
        switch (ch, len) {
        case (tilde, 2): style = .strikethrough
        case (tilde, _): return k
        case (_, 1): style = .emphasis
        case (_, 2): style = .strong
        default: return k
        }
        // The opening run is before text, and "_" does not open inside a word.
        guard k < to && !isSpace(c[k]) else { return k }
        if ch == under && i > 0 && isAlnum(c[i - 1]) { return k }
        var j = k
        while j < to {
            if c[j] == bt { j = skipCode(c, j, to); continue }
            if c[j] == ch {
                var e = j
                while e < to && c[e] == ch { e += 1 }
                let closes = e - j == len && !isSpace(c[j - 1]) && !(ch == under && e < to && isAlnum(c[e]))
                if closes && j > k {
                    emit(i..<e, style)
                    inline(c, k, j, emit)
                    emit(i..<k, .syntax)
                    emit(j..<e, .syntax)
                    return e
                }
                j = e
            } else {
                j += 1
            }
        }
        return k
    }

    /// The end of a code span at j, or j + 1 if the backticks do not close.
    private static func skipCode(_ c: UnsafeBufferPointer<UInt16>, _ j: Int, _ to: Int) -> Int {
        let e = codeSpan(c, j, to) { _, _ in }
        var k = j
        while k < to && c[k] == bt { k += 1 }
        return e > k ? e : k
    }

    /// "[[name]]" or "[text](url)". The text of a link gets inline styles; the url does not.
    private static func link(_ c: UnsafeBufferPointer<UInt16>, _ i: Int, _ to: Int, _ emit: Emit) -> Int {
        if i + 1 < to && c[i + 1] == lb {
            var j = i + 2
            while j + 1 < to && !(c[j] == rb && c[j + 1] == rb) && c[j] != lb { j += 1 }
            if j + 1 < to && c[j] == rb && j > i + 2 {
                emit(i..<(j + 2), .link)
                emit(i..<(i + 2), .syntax)
                emit(j..<(j + 2), .syntax)
                return j + 2
            }
            return i + 1
        }
        var j = i + 1
        while j < to && c[j] != rb && c[j] != lb {
            if c[j] == bt { j = skipCode(c, j, to) } else { j += 1 }
        }
        guard j + 1 < to && c[j] == rb && c[j + 1] == lp else { return i + 1 }
        var k = j + 2
        while k < to && c[k] != rp && !isSpace(c[k]) { k += 1 }
        guard k < to && c[k] == rp else { return i + 1 }
        emit(i..<(k + 1), .link)
        inline(c, i + 1, j, emit)
        emit(i..<(i + 1), .syntax)
        emit(j..<(k + 1), .syntax)
        return k + 1
    }
}

/// The start offsets of the fence lines. A line is in a code block if an odd number of fence
/// lines comes before it. An edit updates the index from the changed lines only.
public final class FenceIndex {
    public private(set) var starts: [Int] = []

    public init() {}

    public func rebuild(_ s: NSString) {
        starts = []
        starts = scan(s, NSRange(location: 0, length: s.length))
    }

    public func inFence(_ location: Int) -> Bool { lowerBound(location) % 2 == 1 }

    /// Updates the index after an edit of `editedRange` (in the new text) that changed the length
    /// by `delta`. True if the number of fences changed: the rest of the text needs new styles.
    public func edit(_ s: NSString, editedRange: NSRange, delta: Int) -> Bool {
        let loc = min(editedRange.location, s.length)
        let line = s.lineRange(for: NSRange(location: loc, length: min(editedRange.length, s.length - loc)))
        let oldEnd = line.location + line.length - delta
        let lo = lowerBound(line.location), hi = max(lo, lowerBound(max(oldEnd, line.location)))
        let before = hi - lo
        let after = scan(s, line)
        for k in hi..<starts.count { starts[k] += delta }
        starts.replaceSubrange(lo..<hi, with: after)
        return before != after.count
    }

    private func scan(_ s: NSString, _ r: NSRange) -> [Int] {
        var found: [Int] = []
        s.enumerateSubstrings(in: r, options: [.byLines, .substringNotRequired]) { _, lr, _, _ in
            var i = 0
            while i < 3 && i < lr.length && s.character(at: lr.location + i) == 32 { i += 1 }
            if i + 3 <= lr.length && (0..<3).allSatisfy({ s.character(at: lr.location + i + $0) == 96 }) {
                found.append(lr.location)
            }
        }
        return found
    }

    private func lowerBound(_ x: Int) -> Int {
        var lo = 0, hi = starts.count
        while lo < hi {
            let m = (lo + hi) / 2
            if starts[m] < x { lo = m + 1 } else { hi = m }
        }
        return lo
    }
}
