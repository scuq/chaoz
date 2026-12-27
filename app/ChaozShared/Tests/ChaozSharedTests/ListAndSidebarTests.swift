import ChaozCore
import Foundation
import Testing
@testable import ChaozShared

/// F023, F032: the texts of the note list.
@Suite struct NotePreviewTests {
    @Test func thePreviewHasNoMarkdownMarks() {
        let note = """
        # The **benchmark** finished

        ## Results (7 days)
        - [x] a *done* task with `code`
        > a quote with a [link](https://a.b) and [[Other note]] and ![img](a.png)
        snake_case_word stays, _this_ goes, ~~gone~~ too

        ```
        let x = 1
        ```
        | Variant | AUC |
        |---|---|
        | SecureBERT | 0.80 |
        ---
        """
        #expect(NotePreview.title(note) == "The benchmark finished")
        #expect(NotePreview.preview(note) ==
            "Results (7 days) a done task with code a quote with a link and Other note and "
            + "snake_case_word stays, this goes, gone too Variant · AUC SecureBERT · 0.80")
        #expect(NotePreview.preview("only a title") == "")
        #expect(NotePreview.preview("t\n" + String(repeating: "word ", count: 200)).count == 240)
        #expect(NotePreview.title("") == "New note")
        #expect(NotePreview.title("[[_TOC_]]\nReal title") == "Real title", "a table of contents is no text (F073)")
    }

@Test func theListTakesTheFirstThreeImagesOnly() {
        let h = (0..<5).map { String(repeating: String($0), count: 64) }
        let text = "Shots\n![a](att:\(h[0]))\n[file](att:\(h[1]))\n![b](att:\(h[2])) ![c](att:\(h[3]))\n![d](att:\(h[4]))\n![a](att:\(h[0]))"
        #expect(NotePreview.imageHashes(text) == [h[0], h[2], h[3]], "a link to a file is not an image")
    }
}

/// F024: the entries of the sidebar.
@Suite struct SidebarTests {
    @Test func tagsNestAtTheSlash() {
        let roots = SidebarNode.tree(["idea", "work/chaoz", "Work/ops/net", "work"])
        #expect(roots.map(\.title) == ["idea", "work"])
        let work = roots[1]
        #expect(work.entry == .tag("work"))
        #expect(work.children.map(\.title) == ["chaoz", "ops"])
        #expect(work.children[1].children.map(\.entry) == [.tag("Work/ops/net")])
    }

    @Test func todayStartsAtMidnight() {
        let now = Date()
        guard case .changedSince(let ms) = SidebarEntry.today.filter(now: now) else { Issue.record("no time"); return }
        #expect(Double(ms) / 1000 == Calendar.current.startOfDay(for: now).timeIntervalSince1970)
    }
}

/// F034: the first line of a row of Note › History.
@MainActor
@Suite struct HistoryTextTests {
    @Test func aRowShowsTheTimeTheAuthorAndTheAgent() {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        let at: UInt64 = 1_796_515_200_000 // 2026-12-06 00:00 UTC
        let v = VersionEntry(seq: 3, atMs: at + 9 * 3_600_000, author: "Claude", agent: true, summary: "+3 words")
        let sameDay = Date(timeIntervalSince1970: Double(at) / 1000 + 20 * 3600)
        #expect(HistoryText.title(v, calendar: cal, now: sameDay) == "09:00  ·  Claude (agent)")
        let later = Date(timeIntervalSince1970: Double(at) / 1000 + 3 * 86400)
        let first = VersionEntry(seq: 1, atMs: at, author: "", agent: false, summary: "first version")
        #expect(HistoryText.title(first, calendar: cal, now: later) == "2026-12-06 00:00  ·  before the history")
    }
}
