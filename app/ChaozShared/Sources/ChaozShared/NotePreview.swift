import Foundation

/// The text of a note as the note list shows it: the title, and a preview of the text after it
/// without the Markdown marks (F023).
public enum NotePreview {
    /// The hashes of the images of attachments in a text, up to `limit` (F032).
    public static func imageHashes(_ text: String, limit: Int = 3) -> [String] {
        var out: [String] = []
        var rest = Substring(text)
        while out.count < limit, let r = rest.range(of: "](att:") {
            let before = rest[..<r.lowerBound]
            let after = rest[r.upperBound...]
            let hash = String(after.prefix(64))
            let isImage = before.range(of: "![", options: .backwards).map { before[$0.upperBound...].contains("\n") == false } ?? false
            if isImage, hash.count == 64, after.dropFirst(64).first == ")", !out.contains(hash) { out.append(hash) }
            rest = after
        }
        return out
    }

    /// The lines of the text that have content, trimmed, without a table of contents (F073).
    public static func lines(_ text: String) -> [Substring] {
        text.split(separator: "\n", omittingEmptySubsequences: true)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && NoteParts.id(inLine: $0) == nil && $0.lowercased() != "[[_toc_]]" }
            .map { Substring($0) }
    }

    /// The first line with content, as plain text.
    public static func title(_ text: String) -> String {
        guard let l = lines(text).first else { return "New note" }
        let t = plain(l)
        return t.isEmpty ? "New note" : String(t.prefix(80))
    }

    /// The lines after the title as plain text in one paragraph, for two lines of the list.
    /// Code blocks, fences, table rules, and horizontal rules are left out.
    public static func preview(_ text: String, limit: Int = 240) -> String {
        var out = ""
        var inFence = false
        for l in lines(text).dropFirst() {
            if l.hasPrefix("```") { inFence.toggle(); continue }
            if inFence || isRule(l) { continue }
            let p = plain(l)
            if p.isEmpty { continue }
            if !out.isEmpty { out += " " }
            out += p
            if out.count >= limit { break }
        }
        return String(out.prefix(limit))
    }

    /// A table rule (|---|:-:|) or a horizontal rule (---, ***).
    private static func isRule(_ l: Substring) -> Bool {
        l.allSatisfy { "|-:* _".contains($0) } && (l.contains("-") || l.hasPrefix("***"))
    }

    /// One line without the marks of headings, quotes, lists, tasks, emphasis, code, links,
    /// images, and tables.
    public static func plain(_ line: Substring) -> String {
        var s = String(line)
        // Line marks: quotes, then a heading, list item, or task.
        while s.hasPrefix(">") { s = String(s.dropFirst()).trimmingCharacters(in: .whitespaces) }
        for pattern in [#"^#{1,6}\s+"#, #"^#{1,6}$"#, #"^([-*+]|\d{1,9}[.)])\s+"#, #"^\[[ xX]\]\s+"#] {
            if let r = s.range(of: pattern, options: .regularExpression) { s.removeSubrange(r) }
        }
        let inline: [(String, String)] = [
            (#"!\[([^\]]*)\]\([^)]*\)"#, ""),          // an image
            (#"\[\[([^\]]+)\]\]"#, "$1"),              // a wiki link
            (#"\[([^\]]*)\]\([^)\s]*\)"#, "$1"),       // a link
            (#"(\*\*|__)(\S(?:.*?\S)?)\1"#, "$2"),     // strong
            (#"(?<![\w*])\*(\S(?:.*?\S)?)\*(?!\*)"#, "$1"), // emphasis with *
            (#"(?<!\w)_(\S(?:.*?\S)?)_(?!\w)"#, "$1"), // emphasis with _
            (#"~~(.+?)~~"#, "$1"),                     // strikethrough
            (#"`+([^`]+)`+"#, "$1"),                   // code
        ]
        for (p, t) in inline {
            s = s.replacingOccurrences(of: p, with: t, options: .regularExpression)
        }
        if s.hasPrefix("|") {
            s = s.split(separator: "|").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }.joined(separator: " · ")
        }
        return s.trimmingCharacters(in: .whitespaces)
    }
}
