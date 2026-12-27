import Foundation

/// The marker lines of ADR-022 (superseded by ADR-023): a line `<!-- outline:ID -->` stood where
/// an outline showed in the text of a note. The app removes them; this finds them.
public enum NoteParts {
    public static let prefix = "<!-- outline:"
    public static let suffix = " -->"

    /// The id of a marker line; nil if the line is no marker.
    public static func id(inLine line: String) -> String? {
        let t = line.trimmingCharacters(in: .whitespaces)
        guard t.hasPrefix(prefix), t.hasSuffix(suffix), t.count > prefix.count + suffix.count else { return nil }
        let id = t.dropFirst(prefix.count).dropLast(suffix.count)
        guard id.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == "_") }) else { return nil }
        return String(id)
    }

    /// The text without its marker lines; the same text if it has none.
    public static func strip(_ text: String) -> String {
        guard text.contains(prefix) else { return text }
        return text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { id(inLine: String($0)) == nil }
            .joined(separator: "\n")
    }
}
