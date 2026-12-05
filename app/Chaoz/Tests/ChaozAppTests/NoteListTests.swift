import Foundation
import Testing
@testable import ChaozApp

/// F023: the cells of the note list.
@MainActor
@Suite struct NoteListTests {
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
    }

    @Test func theDateIsShortForRecentChanges() {
        let list = NoteList()
        let now = Date()
        let cal = Calendar.current
        let today = list.dateText(now.addingTimeInterval(-60), now: now)
        #expect(today.contains(":") || today.contains("."), "a time: \(today)")
        let lastYear = cal.date(byAdding: .year, value: -1, to: now)!
        #expect(list.dateText(lastYear, now: now).contains(String(cal.component(.year, from: lastYear))))
    }
}
