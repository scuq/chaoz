import ChaozCore
import Foundation

/// Export of a note with its outline (F017): Markdown, and OPML for other outliners. An outline
/// with a marker stands at its marker (ADR-022); the items with no marker follow the text.
enum OutlineExport {
    /// The text of the note; each marker line becomes its outline as a list, and the items with
    /// no marker follow as a list. A task is a task list item; more lines of an item are indented.
    static func markdown(_ note: OutlineNode) -> String {
        let byId = Dictionary(note.children.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        var used = Set<String>()
        var out = ""
        for line in note.text.isEmpty ? [] : note.text.split(separator: "\n", omittingEmptySubsequences: false) {
            if let id = NoteParts.id(inLine: String(line)) {
                if let g = byId[id], used.insert(id).inserted { listItem(g, 0, &out) }
                continue
            }
            out += line + "\n"
        }
        // The text without a line break at its end gets one, as the command-line tool does.
        if note.text.hasSuffix("\n") { out.removeLast() }
        let rest = note.children.filter { !used.contains($0.id) }
        if !rest.isEmpty {
            if !out.isEmpty { out += "\n" }
            for c in rest { listItem(c, 0, &out) }
        }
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

    /// OPML 2.0: the note is the top outline, with its text after the title as its note; the
    /// outlines follow in the order of the text, then the items with no marker.
    static func opml(_ note: OutlineNode) -> String {
        let title = NotePreview.title(note.text)
        let marked = NoteParts.ids(note.text)
        let order = marked.compactMap { id in note.children.first { $0.id == id } }
        let children = order + note.children.filter { c in !order.contains { $0 === c } }
        let prose = note.text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { NoteParts.id(inLine: String($0)) == nil }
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
