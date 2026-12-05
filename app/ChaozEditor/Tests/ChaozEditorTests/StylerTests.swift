import ChaozEditor
import Foundation
import Testing

@Suite struct StylerTests {
    func names(_ line: String, _ style: StyleName) -> [String] {
        let u = Array(line.utf16)
        return MarkdownStyler.runs(line: line).filter { $0.style == style }.map {
            String(utf16CodeUnits: Array(u[$0.range]), count: $0.range.count)
        }
    }

    @Test func inlineStyles() {
        let l = "a **b *c* d** `e*f*` ~~g~~ [h **i**](u) [[j]] #tag snake_case_word \\*no\\*"
        #expect(names(l, .strong) == ["**b *c* d**", "**i**"])
        #expect(names(l, .emphasis) == ["*c*"])
        #expect(names(l, .code) == ["`e*f*`"])
        #expect(names(l, .strikethrough) == ["~~g~~"])
        #expect(names(l, .link) == ["[h **i**](u)", "[[j]]"])
        #expect(names(l, .tag) == ["#tag"])
    }

    @Test func lineStyles() {
        #expect(names("## Head", .heading(2)) == ["## Head"])
        #expect(names("#nohead", .heading(1)).isEmpty)
        #expect(names("  - [x] done", .task(done: true)) == ["[x]"])
        #expect(names("  - [x] done", .doneText) == ["done"])
        #expect(names("12. item", .listMark) == ["12. "])
        #expect(names("> > quote", .quote) == ["> > quote"])
        #expect(names("```swift", .fence) == ["```swift"])
        #expect(names("**x**", .codeBlock).isEmpty)
        #expect(MarkdownStyler.runs(line: "**x**", inFence: true) == [StyledRun(range: 0..<5, style: .codeBlock)])
    }

    @Test func theFenceIndexFollowsEdits() {
        let s = NSMutableString(string: "a\n```\ncode\n```\nb")
        let f = FenceIndex()
        f.rebuild(s)
        #expect(f.starts == [2, 11])
        #expect(f.inFence(6) && !f.inFence(15))
        s.insert("xy", at: 0)
        #expect(!f.edit(s, editedRange: NSRange(location: 0, length: 2), delta: 2))
        #expect(f.starts == [4, 13])
        s.deleteCharacters(in: NSRange(location: 13, length: 3))
        #expect(f.edit(s, editedRange: NSRange(location: 13, length: 0), delta: -3))
        #expect(f.starts == [4])
        #expect(f.inFence(s.length - 1))
    }

    @Test func commandsAsEdits() {
        func run(_ c: EditorCommand, _ t: String, _ loc: Int, _ len: Int = 0) -> String {
            guard let e = MarkdownCommands.edit(c, in: t as NSString, selection: EditorSelection(location: loc, length: len))
            else { return t }
            return (t as NSString).replacingCharacters(in: e.range, with: e.replacement)
        }
        #expect(run(.italic, "a b", 2, 1) == "a *b*")
        #expect(run(.italic, "a *b*", 3, 1) == "a b")
        #expect(run(.code, "x", 1) == "x``")
        #expect(run(.heading(2), "# t", 0) == "## t")
        #expect(run(.heading(0), "### t", 0) == "t")
        // F025: a table under the line, or on an empty line.
        #expect(run(.table, "text", 2) == "text\n\n| Column | Column |\n|---|---|\n|  |  |\n")
        #expect(run(.table, "a\n\nb", 2) == "a\n| Column | Column |\n|---|---|\n|  |  |\nb")
        #expect(run(.task, "  - item", 0) == "  - [ ] item")
        #expect(run(.task, "- [x] item", 0) == "item")
        #expect(run(.bulletList, "a\nb\n", 0, 3) == "- a\n- b\n")
        #expect(run(.toggleDone, "plain", 0) == "plain")
        #expect(run(.task, "* item", 0) == "* [ ] item")
        #expect(run(.task, "3. item", 0) == "3. [ ] item")
        #expect(run(.toggleDone, "+ [ ] t", 0) == "+ [x] t")
        #expect(run(.toggleDone, "* [X] t", 0) == "* [ ] t")
        #expect(run(.bulletList, "* [ ] t", 0) == "t")
    }

    @Test func returnContinuesListsAndQuotes() {
        func enter(_ t: String) -> String {
            let at = (t as NSString).length
            guard let e = MarkdownCommands.newline(in: t as NSString, selection: EditorSelection(location: at)) else {
                return t + "\n"
            }
            return (t as NSString).replacingCharacters(in: e.range, with: e.replacement)
        }
        #expect(enter("* item") == "* item\n* ")
        #expect(enter("- item") == "- item\n- ")
        #expect(enter("  + item") == "  + item\n  + ")
        #expect(enter("9. item") == "9. item\n10. ")
        #expect(enter("1) item") == "1) item\n2) ")
        #expect(enter("* [x] done") == "* [x] done\n* [ ] ")
        #expect(enter("> quote") == "> quote\n> ")
        #expect(enter("> * item") == "> * item\n> * ")
        #expect(enter("a\n* ") == "a\n", "an empty item ends the list")
        #expect(enter("plain") == "plain\n")
        #expect(enter("*bold*") == "*bold*\n")
    }
}
