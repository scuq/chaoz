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

    private static let taskMarks = ["- [ ] ", "- [x] ", "- [X] "]

    static func task(_ line: String) -> String {
        let (indent, rest) = split(line)
        if let m = taskMarks.first(where: { rest.hasPrefix($0) }) { return String(indent + rest.dropFirst(m.count)) }
        for b in ["- ", "* ", "+ "] where rest.hasPrefix(b) { return String(indent) + "- [ ] " + rest.dropFirst(2) }
        return String(indent) + "- [ ] " + rest
    }

    static func toggleDone(_ line: String) -> String {
        let (indent, rest) = split(line)
        if rest.hasPrefix("- [ ] ") { return String(indent) + "- [x] " + rest.dropFirst(6) }
        if rest.hasPrefix("- [x] ") || rest.hasPrefix("- [X] ") { return String(indent) + "- [ ] " + rest.dropFirst(6) }
        return line
    }

    static func quote(_ line: String) -> String {
        if line.hasPrefix("> ") { return String(line.dropFirst(2)) }
        if line.hasPrefix(">") { return String(line.dropFirst()) }
        return "> " + line
    }

    static func bullet(_ line: String) -> String {
        let (indent, rest) = split(line)
        if let m = taskMarks.first(where: { rest.hasPrefix($0) }) { return String(indent + rest.dropFirst(m.count)) }
        for b in ["- ", "* ", "+ "] where rest.hasPrefix(b) { return String(indent + rest.dropFirst(2)) }
        return String(indent) + "- " + rest
    }
}
