import Foundation

/// One replacement that an editor command makes, and the selection after it.
public struct CommandEdit: Equatable, Sendable {
    public var range: NSRange
    public var replacement: String
    public var selection: EditorSelection
}

/// The editor commands as text edits, so that each engine does them the same way.
public enum MarkdownCommands {
    /// The edit of the command, or nil if the command does not change the text.
    public static func edit(_ command: EditorCommand, in s: NSString, selection: EditorSelection) -> CommandEdit? {
        switch command {
        case .bold: return wrap("**", s, selection)
        case .italic: return wrap("*", s, selection)
        case .code: return wrap("`", s, selection)
        case .strikethrough: return wrap("~~", s, selection)
        case .link: return link(s, selection)
        case .heading(let n): return lines(s, selection) { heading($0, n) }
        case .task: return lines(s, selection, task)
        case .toggleDone: return lines(s, selection, toggleDone)
        case .quote: return lines(s, selection, quote)
        case .bulletList: return lines(s, selection, bullet)
        case .table: return table(s, selection)
        case .undo, .redo: return nil
        }
    }

    /// Puts the marks around the selection, or takes them away if they are already there.
    static func wrap(_ m: String, _ s: NSString, _ sel: EditorSelection) -> CommandEdit {
        let r = sel.range, ml = (m as NSString).length
        let inner = s.substring(with: r)
        let end = r.location + r.length
        if r.location >= ml && end + ml <= s.length
            && s.substring(with: NSRange(location: r.location - ml, length: ml)) == m
            && s.substring(with: NSRange(location: end, length: ml)) == m {
            return CommandEdit(range: NSRange(location: r.location - ml, length: r.length + 2 * ml), replacement: inner,
                               selection: EditorSelection(location: r.location - ml, length: r.length))
        }
        if r.length >= 2 * ml && inner.hasPrefix(m) && inner.hasSuffix(m) {
            let core = (inner as NSString).substring(with: NSRange(location: ml, length: r.length - 2 * ml))
            return CommandEdit(range: r, replacement: core,
                               selection: EditorSelection(location: r.location, length: r.length - 2 * ml))
        }
        return CommandEdit(range: r, replacement: m + inner + m,
                           selection: EditorSelection(location: r.location + ml, length: r.length))
    }

    /// A table of two columns: on the line of the cursor if it is empty, else under it after an
    /// empty line. The first header cell is selected, to type over it.
    static func table(_ s: NSString, _ sel: EditorSelection) -> CommandEdit {
        let t = "| Column | Column |\n|---|---|\n|  |  |\n"
        let line = s.lineRange(for: NSRange(location: min(sel.location + sel.length, s.length), length: 0))
        let body = s.substring(with: line).trimmingCharacters(in: .whitespacesAndNewlines)
        if body.isEmpty {
            return CommandEdit(range: line, replacement: t, selection: EditorSelection(location: line.location + 2, length: 6))
        }
        let end = NSMaxRange(line)
        let prefix = s.substring(with: line).hasSuffix("\n") ? "\n" : "\n\n"
        return CommandEdit(range: NSRange(location: end, length: 0), replacement: prefix + t,
                           selection: EditorSelection(location: end + (prefix as NSString).length + 2, length: 6))
    }

    /// "[selection]()" with the cursor between the parentheses, or "[]()" with it in the brackets.
    static func link(_ s: NSString, _ sel: EditorSelection) -> CommandEdit {
        let inner = s.substring(with: sel.range)
        let cursor = inner.isEmpty ? sel.location + 1 : sel.location + sel.length + 3
        return CommandEdit(range: sel.range, replacement: "[\(inner)]()", selection: EditorSelection(location: cursor))
    }

    /// Changes each line of the selection. One line keeps the cursor in its text.
    static func lines(_ s: NSString, _ sel: EditorSelection, _ change: (String) -> String) -> CommandEdit? {
        let r = s.lineRange(for: sel.range)
        let text = s.substring(with: r)
        var parts = text.components(separatedBy: "\n")
        let newline = text.hasSuffix("\n")
        if newline { parts.removeLast() }
        let new = parts.map(change).joined(separator: "\n") + (newline ? "\n" : "")
        if new == text { return nil }
        let newLength = (new as NSString).length
        let selection: EditorSelection
        if parts.count == 1 {
            let delta = newLength - r.length
            selection = EditorSelection(location: max(r.location, sel.location + delta), length: sel.length)
        } else {
            selection = EditorSelection(location: r.location, length: newLength - (newline ? 1 : 0))
        }
        return CommandEdit(range: r, replacement: new, selection: selection)
    }

    private static func split(_ line: String) -> (indent: Substring, rest: Substring) {
        let i = line.firstIndex { $0 != " " } ?? line.endIndex
        return (line[..<i], line[i...])
    }

    static func heading(_ line: String, _ n: Int) -> String {
        let level = line.prefix { $0 == "#" }.count
        var rest = Substring(line)
        var old = 0
        if (1...6).contains(level) && (line.count == level || line.dropFirst(level).first == " ") {
            old = level
            rest = line.dropFirst(level).drop { $0 == " " }
        }
        if n <= 0 || n > 6 || n == old { return String(rest) }
        return String(repeating: "#", count: n) + " " + rest
    }

    /// The list mark at the start of a line after its indentation: "- ", "* ", "+ ", "1. ", or
    /// "1) ", and the task box after it.
    struct ListMark {
        /// The mark with its space, such as "* " or "12. ".
        var mark: String
        var number: Int?
        /// " " for an open task, "x" for a done task, nil for no task.
        var task: Character?
        /// The characters of the mark and the task box with its space.
        var length: Int
    }

    static func listMark(_ rest: Substring) -> ListMark? {
        var m: ListMark
        if let c = rest.first, "-*+".contains(c), rest.dropFirst().first == " " {
            m = ListMark(mark: "\(c) ", number: nil, task: nil, length: 2)
        } else {
            let digits = rest.prefix { $0.isASCII && $0.isNumber }
            let after = rest.dropFirst(digits.count)
            guard (1...9).contains(digits.count), let d = after.first, d == "." || d == ")",
                  after.dropFirst().first == " " else { return nil }
            m = ListMark(mark: "\(digits)\(d) ", number: Int(digits), task: nil, length: digits.count + 2)
        }
        let box = rest.dropFirst(m.length)
        if box.count >= 4, box.first == "[", Array(box.prefix(4))[2] == "]", Array(box.prefix(4))[3] == " ",
           let t = box.dropFirst().first, t == " " || t == "x" || t == "X" {
            m.task = t == " " ? " " : "x"
            m.length += 4
        }
        return m
    }

    /// Makes the line a task with its own list mark, or a task a normal line again.
    static func task(_ line: String) -> String {
        let (indent, rest) = split(line)
        guard let m = listMark(rest) else { return String(indent) + "- [ ] " + rest }
        if m.task != nil { return String(indent + rest.dropFirst(m.length)) }
        return String(indent) + m.mark + "[ ] " + rest.dropFirst(m.length)
    }

    static func toggleDone(_ line: String) -> String {
        let (indent, rest) = split(line)
        guard let m = listMark(rest), let t = m.task else { return line }
        return String(indent) + m.mark + (t == " " ? "[x] " : "[ ] ") + rest.dropFirst(m.length)
    }

    static func quote(_ line: String) -> String {
        if line.hasPrefix("> ") { return String(line.dropFirst(2)) }
        if line.hasPrefix(">") { return String(line.dropFirst()) }
        return "> " + line
    }

    static func bullet(_ line: String) -> String {
        let (indent, rest) = split(line)
        if let m = listMark(rest) { return String(indent + rest.dropFirst(m.length)) }
        return String(indent) + "- " + rest
    }

    /// Return in a list item or a quote: a new item with the same mark, the next number, and an
    /// open task box. Return in an empty item ends the list. Nil for a normal new line.
    public static func newline(in s: NSString, selection sel: EditorSelection) -> CommandEdit? {
        guard sel.length == 0 else { return nil }
        let lineRange = s.lineRange(for: NSRange(location: sel.location, length: 0))
        let before = s.substring(with: NSRange(location: lineRange.location, length: sel.location - lineRange.location))
        var quote = ""
        var body = Substring(before)
        while body.hasPrefix(">") {
            let q = body.hasPrefix("> ") ? 2 : 1
            quote += String(body.prefix(q))
            body = body.dropFirst(q)
        }
        let (indent, rest) = split(String(body))
        let m = listMark(rest)
        if m == nil && quote.isEmpty { return nil }
        let text = rest.dropFirst(m?.length ?? 0)
        let after = s.substring(with: NSRange(location: sel.location, length: lineRange.location + lineRange.length - sel.location))
        if text.trimmingCharacters(in: .whitespaces).isEmpty && after.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            // An empty item: remove its mark, and the list ends.
            let range = NSRange(location: lineRange.location, length: sel.location - lineRange.location)
            return CommandEdit(range: range, replacement: "", selection: EditorSelection(location: lineRange.location))
        }
        var next = ""
        if let m {
            next = m.number.map { "\($0 + 1)\(m.mark.dropFirst(String($0).count))" } ?? m.mark
            if m.task != nil { next += "[ ] " }
        }
        let insert = "\n" + quote + indent + next
        return CommandEdit(range: NSRange(location: sel.location, length: 0), replacement: insert,
                           selection: EditorSelection(location: sel.location + (insert as NSString).length))
    }
}
