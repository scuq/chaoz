import Foundation

/// The places of the outlines in the text of a note (F021, ADR-022): a line
/// `<!-- outline:ID -->` stands where the outline of the top-level child ID shows. The text
/// between the markers shows as parts of prose.
enum NoteParts {
    static let prefix = "<!-- outline:"
    static let suffix = " -->"

    /// One part of the note: prose, or the place of an outline.
    enum Part: Equatable {
        /// The prose from `start`, `length` UTF-16 units long. If `fix` is set, the prose has no
        /// line between it and the next marker or the end yet: the first edit inserts a line
        /// break at `fix` first.
        case prose(start: Int, length: Int, fix: Int?)
        case outline(String)
    }

    static func marker(_ id: String) -> String { prefix + id + suffix }

    /// The id of a marker line; nil if the line is no marker.
    static func id(inLine line: String) -> String? {
        let t = line.trimmingCharacters(in: .whitespaces)
        guard t.hasPrefix(prefix), t.hasSuffix(suffix), t.count > prefix.count + suffix.count else { return nil }
        let id = t.dropFirst(prefix.count).dropLast(suffix.count)
        guard id.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == "_") }) else { return nil }
        return String(id)
    }

    /// The parts of the text; nil if the text has no marker. A marker that is the first line, the
    /// last line, or next to a marker gives an empty part of prose there, a place to type.
    static func split(_ text: String) -> [Part]? {
        guard text.contains(prefix) else { return nil }
        let s = text as NSString
        let len = s.length
        var out: [Part] = []
        var segStart = 0
        var lineStart = 0
        var found = false
        while lineStart <= len {
            let nl = s.range(of: "\n", options: [], range: NSRange(location: lineStart, length: len - lineStart)).location
            let lineEnd = nl == NSNotFound ? len : nl
            if let id = id(inLine: s.substring(with: NSRange(location: lineStart, length: lineEnd - lineStart))) {
                found = true
                if lineStart > segStart {
                    out.append(.prose(start: segStart, length: lineStart - 1 - segStart, fix: nil))
                } else {
                    out.append(.prose(start: segStart, length: 0, fix: segStart))
                }
                out.append(.outline(id))
                segStart = lineEnd + 1
            }
            if nl == NSNotFound { break }
            lineStart = nl + 1
        }
        guard found else { return nil }
        if segStart <= len {
            out.append(.prose(start: segStart, length: len - segStart, fix: nil))
        } else {
            out.append(.prose(start: len + 1, length: 0, fix: len))
        }
        return out
    }

    /// The ranges of the marker lines of the ids, each with one line break next to it.
    static func markerRanges(_ text: String, ids: Set<String>) -> [NSRange] {
        guard text.contains(prefix) else { return [] }
        let s = text as NSString
        let len = s.length
        var out: [NSRange] = []
        var lineStart = 0
        while lineStart <= len {
            let nl = s.range(of: "\n", options: [], range: NSRange(location: lineStart, length: len - lineStart)).location
            let lineEnd = nl == NSNotFound ? len : nl
            if let id = id(inLine: s.substring(with: NSRange(location: lineStart, length: lineEnd - lineStart))), ids.contains(id) {
                if lineStart > 0 {
                    out.append(NSRange(location: lineStart - 1, length: lineEnd - lineStart + 1))
                } else {
                    out.append(NSRange(location: 0, length: min(len, lineEnd + 1)))
                }
            }
            if nl == NSNotFound { break }
            lineStart = nl + 1
        }
        return out
    }

    /// The ids of the markers in the text, in order.
    static func ids(_ text: String) -> [String] {
        (split(text) ?? []).compactMap { if case .outline(let id) = $0 { id } else { nil } }
    }
}
