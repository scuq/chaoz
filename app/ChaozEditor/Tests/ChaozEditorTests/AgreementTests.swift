import ChaozCore
import ChaozEditor
import Foundation
import Testing

/// The styler of the editor and the parser of the core must agree on the same documents
/// (ADR-006, ADR-012). The styler reads one line at a time, so the documents use the common
/// forms of Markdown. Known differences, where the styler is simpler than CommonMark: indented
/// code blocks, setext headings, lazy continuation lines of quotes and lists, HTML, tables,
/// nested brackets in links, and runs of three or more * or _.
@Suite struct AgreementTests {
    static let documents: [String] = [
        """
        # Title with **bold** and `code`

        Some *emphasis*, __strong__, _under_, ~~gone~~, and a [link **x**](https://a.b/c).
        Escaped \\*stars\\* and snake_case_word and ``two `ticks` here``.

        ## A list

        - one **b**
        - two
          - nested *i*
        1. first
        2) second

        - [ ] open task
        - [x] done task with `code`
        * [X] done again

        > quote with **bold**
        > > nested

        ```swift
        let **x** = `y`
        ```

        ###### Six
        #
        ####### seven is text
        """,
        testNote(words: 20_000, longParagraphWords: 2_000).0,
    ]

    /// The facts that both sides give: inline ranges by kind, and lines by kind.
    struct Facts: Equatable {
        var inline: Set<String> = []
        var lines: Set<String> = []
    }

    static func lineStarts(_ u: [UInt16]) -> [Int] {
        var s = [0]
        for (i, c) in u.enumerated() where c == 10 { s.append(i + 1) }
        return s
    }

    static func line(_ starts: [Int], _ at: Int) -> Int {
        var lo = 0, hi = starts.count
        while lo < hi {
            let m = (lo + hi) / 2
            if starts[m] <= at { lo = m + 1 } else { hi = m }
        }
        return lo - 1
    }

    static func core(_ text: String) -> Facts {
        let starts = lineStarts(Array(text.utf16))
        var f = Facts()
        for s in markdownSpans(text: text) {
            let a = Int(s.start), b = Int(s.start + s.length)
            let l = line(starts, a)
            switch s.kind {
            case .strong: f.inline.insert("strong \(a) \(b)")
            case .emphasis: f.inline.insert("emphasis \(a) \(b)")
            case .strikethrough: f.inline.insert("strike \(a) \(b)")
            case .code: f.inline.insert("code \(a) \(b)")
            case .link: f.inline.insert("link \(a) \(b)")
            case .heading(let level): f.lines.insert("heading\(level) \(l)")
            case .listItem: f.lines.insert("item \(l)")
            case .task(let done): f.lines.insert("task \(done) \(l)")
            case .quote:
                for k in l...line(starts, max(a, b - 1)) { f.lines.insert("quote \(k)") }
            case .codeBlock:
                for k in l...line(starts, max(a, b - 1)) { f.lines.insert("code \(k)") }
            case .table: break
            }
        }
        return f
    }

    static func styler(_ text: String) -> Facts {
        let starts = lineStarts(Array(text.utf16))
        var f = Facts()
        for r in MarkdownStyler.runs(document: text) {
            let a = r.range.lowerBound, b = r.range.upperBound
            let l = line(starts, a)
            switch r.style {
            case .strong: f.inline.insert("strong \(a) \(b)")
            case .emphasis: f.inline.insert("emphasis \(a) \(b)")
            case .strikethrough: f.inline.insert("strike \(a) \(b)")
            case .code: f.inline.insert("code \(a) \(b)")
            case .link: f.inline.insert("link \(a) \(b)")
            case .heading(let level): f.lines.insert("heading\(level) \(l)")
            case .listMark: f.lines.insert("item \(l)")
            case .task(let done): f.lines.insert("task \(done) \(l)")
            case .quote: f.lines.insert("quote \(l)")
            case .codeBlock, .fence: f.lines.insert("code \(l)")
            case .doneText, .tag, .syntax, .tableRow, .tableRule: break
            }
        }
        return f
    }

    @Test(arguments: 0..<documents.count)
    func theStylerAgreesWithTheParserOfTheCore(_ i: Int) {
        let text = Self.documents[i]
        let c = Self.core(text), s = Self.styler(text)
        #expect(c.inline.count > 10)
        #expect(c.inline.subtracting(s.inline).sorted().prefix(10) == [], "only the core")
        #expect(s.inline.subtracting(c.inline).sorted().prefix(10) == [], "only the styler")
        #expect(c.lines.subtracting(s.lines).sorted().prefix(10) == [], "only the core")
        #expect(s.lines.subtracting(c.lines).sorted().prefix(10) == [], "only the styler")
    }
}
