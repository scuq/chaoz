import AppKit
import ChaozEditor
import Foundation
import Testing

/// F022: headings, tables, and tags as a typeset page.
@MainActor
@Suite struct TypeScaleTests {
    static let note = """
    # Results

    Some text with #tag and #area/project in it.

    | Variant | AUC | Speed |
    |---|---|---|
    | SecureBERT (live) | 0.80 | ~3 s per tick |
    | bge **combined** | 0.96 | half |

    ## Why not switch yet

    Body text after the table.
    """

    @Test func tableLinesHaveTheirStyles() {
        #expect(MarkdownStyler.runs(line: "|---|:-:|").map(\.style).contains(.tableRule))
        let line = "| a **b** | `x|y` |"
        let row = MarkdownStyler.runs(line: line)
        let u = Array(line.utf16)
        #expect(row.contains { $0.style == .tableRow })
        #expect(row.contains { $0.style == .strong })
        // The pipe in the code span is no cell border.
        #expect(row.filter { $0.style == .syntax && $0.range.count == 1 && u[$0.range.lowerBound] == 124 }.count == 3)
        #expect(!MarkdownStyler.runs(line: "a | b").contains { $0.style == .tableRow })
    }

    /// The pipes of each row stand at the same x, except on the line of the cursor.
    @Test func theColumnsOfATableAlign() throws {
        let host = Host(size: NSSize(width: 900, height: 700))
        defer { host.close() }
        let e = try #require(host.editor as? TextKit2Editor)
        e.theme = .dark
        e.open(Self.note, at: 0)
        let s = Self.note as NSString
        func pipes(_ line: String) -> [Double] {
            let start = s.range(of: line).location
            return (0..<(line as NSString).length).compactMap { i in
                (line as NSString).character(at: i) == 124 ? e.characterFrame(at: start + i).map { Double($0.minX) } : nil
            }
        }
        let header = pipes("| Variant | AUC | Speed |")
        let first = pipes("| SecureBERT (live) | 0.80 | ~3 s per tick |")
        let second = pipes("| bge **combined** | 0.96 | half |")
        #expect(header.count == 4 && first.count == 4 && second.count == 4)
        for k in 0..<4 {
            #expect(abs(header[k] - first[k]) < 1 && abs(first[k] - second[k]) < 1, "column \(k)")
        }
        // CHAOZ_SNAPSHOT=dir writes the image of the note, to look at the type scale.
        if let dir = ProcessInfo.processInfo.environment["CHAOZ_SNAPSHOT"], let png = e.snapshot()?.representation(using: .png, properties: [:]) {
            try png.write(to: URL(fileURLWithPath: dir).appendingPathComponent("f022.png"))
        }
        // The cursor goes into a row: that row shows its Markdown and loses the alignment.
        e.selection = EditorSelection(location: s.range(of: "half").location)
        e.flush()
        #expect(abs(pipes("| bge **combined** | 0.96 | half |")[1] - first[1]) > 5)
        #expect(e.styles(at: 0).contains(.heading(1)))
    }
}
