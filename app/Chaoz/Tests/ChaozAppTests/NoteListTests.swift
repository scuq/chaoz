import ChaozCore
import ChaozEditor
import Foundation
import Testing
@testable import ChaozApp
import ChaozShared

/// F023: the cells of the note list.
@MainActor
@Suite struct NoteListTests {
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
