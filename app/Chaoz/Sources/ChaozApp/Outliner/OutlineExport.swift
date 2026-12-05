import ChaozCore
import Foundation

/// Export of a note with its outline (F017): Markdown, and OPML for other outliners. The items
/// follow the text of the note (ADR-023).
enum OutlineExport {
    /// The text of the note, then the items as a list. A task is a task list item; more lines of
    /// an item are indented.
    static func markdown(text: String, items: [OutlineNode]) -> String {
        let text = NoteParts.strip(text)
        guard !items.isEmpty else { return text }
        let body = text.trimmingCharacters(in: .newlines)
        return (body.isEmpty ? "" : body + "\n\n") + list(items)
    }

    /// The items with their branches as Markdown list lines.
    static func list(_ items: [OutlineNode]) -> String {
        var out = ""
        for c in items { listItem(c, 0, &out) }
        return out
    }

    private static func listItem(_ n: OutlineNode, _ depth: Int, _ out: inout String) {
        let indent = String(repeating: "  ", count: depth)
        let mark = n.state == .done ? "- [x] " : n.state == .open ? "- [ ] " : "- "
        let lines = n.text.split(separator: "\n", omittingEmptySubsequences: false)
        out += indent + mark + (lines.first ?? "") + "\n"
        for l in lines.dropFirst() { out += l.isEmpty ? "\n" : indent + "  " + l + "\n" }
        for c in n.children { listItem(c, depth + 1, &out) }
    }

    /// OPML 2.0: the note is the top outline, with its text after the title as its note, and the
    /// items below it.
    static func opml(text: String, items children: [OutlineNode]) -> String {
        let text = NoteParts.strip(text)
        let title = NotePreview.title(text)
        let prose = text.split(separator: "\n", omittingEmptySubsequences: false)
            .dropFirst()
            .joined(separator: "\n")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        var out = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n"
        out += "  <head>\n    <title>\(escape(title))</title>\n  </head>\n  <body>\n"
        out += "    <outline text=\"\(escape(title))\"" + (prose.isEmpty ? "" : " _note=\"\(escape(prose))\"")
        if children.isEmpty {
            out += "/>\n"
        } else {
            out += ">\n"
            for c in children { outline(c, 3, &out) }
            out += "    </outline>\n"
        }
        return out + "  </body>\n</opml>\n"
    }

    private static func outline(_ n: OutlineNode, _ level: Int, _ out: inout String) {
        let pad = String(repeating: "  ", count: level)
        let lines = n.text.split(separator: "\n", omittingEmptySubsequences: false)
        var attrs = "text=\"\(escape(String(lines.first ?? "")))\""
        if lines.count > 1 { attrs += " _note=\"\(escape(lines.dropFirst().joined(separator: "\n")))\"" }
        if n.state != .none { attrs += " _status=\"\(n.state == .done ? "checked" : "unchecked")\"" }
        if n.children.isEmpty {
            out += pad + "<outline \(attrs)/>\n"
        } else {
            out += pad + "<outline \(attrs)>\n"
            for c in n.children { outline(c, level + 1, &out) }
            out += pad + "</outline>\n"
        }
    }

    static func escape(_ s: String) -> String {
        s.replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
            .replacingOccurrences(of: "\"", with: "&quot;")
            .replacingOccurrences(of: "\n", with: "&#10;")
    }
}
