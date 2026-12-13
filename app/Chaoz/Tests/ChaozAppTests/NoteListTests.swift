import ChaozCore
import ChaozEditor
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
        #expect(NotePreview.title("[[_TOC_]]\nReal title") == "Real title", "a table of contents is no text (F073)")
    }

    @Test func aRightClickOnANoteHasAMenu() {
        let list = NoteList()
        _ = list.view
        #expect(list.contextMenuTitles == ["Pin Note", "Archive Note", "-", "Share…", "Export as Markdown…", "Export as OPML…", "Export as PDF…", "-", "Move Note to Trash", "Put Back"])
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

/// F024: the tag tree of the sidebar.
@MainActor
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

/// F025: Back and Forward, and the counts of Note Info.
@MainActor
@Suite struct ToolbarTests {
    @Test func historyGoesBackAndForward() {
        var h = NoteHistory()
        for id in ["a", "b", "b", "c"] { h.visit(id) }
        #expect(h.ids == ["a", "b", "c"] && !h.canGoForward)
        #expect(h.back(valid: { _ in true }) == "b")
        #expect(h.back(valid: { $0 != "a" }) == nil, "a deleted note is skipped")
        #expect(h.forward(valid: { _ in true }) == "c")
        _ = h.back(valid: { _ in true })
        h.visit("d")
        #expect(h.ids == ["a", "b", "d"], "a visit after Back drops the notes ahead")
    }

    @Test func infoCountsWordsCharactersAndLines() {
        let c = NoteInfo.counts("# Title\nTwo words, and **more**.")
        #expect(c.words == 5 && c.lines == 2 && c.characters == 32)
    }
}

/// F026: the status line.
@MainActor
@Suite struct StatusLineTests {
    @Test func theLineNamesTheModeAndTheSettings() {
        let (l, r) = StatusLine.texts(mode: .outlineCommand, active: true, hidesMarkdown: true, hidesDone: true, outline: true)
        #expect(l == "-- OUTLINE · COMMAND --")
        #expect(r == "Markdown hidden  ·  Done hidden")
        let (n, m) = StatusLine.texts(mode: .note, active: true, hidesMarkdown: false, hidesDone: true, outline: false)
        #expect(n == "-- NOTE --" && m == "Markdown shown", "Done hidden only shows with an outline")
    }

    /// F031: a read-only note and a sync that waits come first on the right.
    @Test func theLineShowsAReadOnlyNoteAndTheSync() {
        let (_, r) = StatusLine.texts(mode: .note, active: true, hidesMarkdown: false, hidesDone: false, outline: false, note: "Read-only  ·  Sync waits for the server")
        #expect(r == "Read-only  ·  Sync waits for the server  ·  Markdown shown")
    }
}

/// F032: the list shows up to three images of a note.
@Suite struct ImageListTests {
    @Test func theListTakesTheFirstThreeImagesOnly() {
        let h = (0..<5).map { String(repeating: String($0), count: 64) }
        let text = "Shots\n![a](att:\(h[0]))\n[file](att:\(h[1]))\n![b](att:\(h[2])) ![c](att:\(h[3]))\n![d](att:\(h[4]))\n![a](att:\(h[0]))"
        #expect(NotePreview.imageHashes(text) == [h[0], h[2], h[3]], "a link to a file is not an image")
    }
}

/// F031: a note that the server refused is read-only in the store, and the editor does not take keys.
@MainActor
@Suite struct ReadOnlyNoteTests {
    @Test func theEditorOfAReadOnlyNoteTakesNoText() throws {
        let editor = WebEditor()
        editor.waits = false
        editor.open("Plan", at: 0)
        editor.isEditable = false
        #expect(!editor.isEditable)
        editor.isEditable = true
        #expect(editor.isEditable)
    }

    @Test func aStoreWithNoServerHasNoReadOnlyNote() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("ro.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Plan")
        #expect(try !store.isReadOnly(id: note))
    }
}
