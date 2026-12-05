import AppKit
import ChaozCore
import ChaozEditor
import Foundation
import Testing
@testable import ChaozApp

/// F027: a note is a text note or an outline, set by its items (ADR-023).
@MainActor
@Suite(.serialized) struct NoteModeTests {
    private func store() throws -> (ChaozStore, URL) {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return (try ChaozStore.open(path: url.appendingPathComponent("mode.db").path), url)
    }

    @Test func oldMarkerLinesGo() {
        let m = "<!-- outline:01a2-b_c -->"
        #expect(NoteParts.strip("one\n\(m)\ntwo") == "one\ntwo")
        #expect(NoteParts.strip("plain") == "plain")
        #expect(NoteParts.id(inLine: "<!-- outline:x y -->") == nil, "an id has no space")
        #expect(NotePreview.preview("Title\n\(m)\nmore") == "more")
    }

    /// The outline shows the title only; an edit of the title keeps the text after it.
    @Test func theOutlineShowsTheTitleAndKeepsTheRest() throws {
        _ = NSApplication.shared
        let (store, url) = try store()
        defer { try? FileManager.default.removeItem(at: url) }
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Title\nBody text")
        _ = try store.create(position: .lastIn(parent: note), text: "Item")
        let (outline, window) = hostOutliner(try OutlineModel(store: store, note: note))
        defer { outline.close(); window.close() }

        #expect(outline.list.rows.map(\.text) == ["Title", "Item"])
        outline.beginEdit(outline.note)
        try #require(outline.focusedEditor).simulate(.type(" page"))
        #expect(try store.get(id: note).text == "Title page\nBody text")
        #expect(outline.model.noteText == "Title page\nBody text")
    }

    /// Convert to Outline: the lines after the title become items; Convert to Text: the items
    /// become list lines after the text and go to the trash.
    @Test func aNoteConvertsBothWays() throws {
        let (store, url) = try store()
        defer { try? FileManager.default.removeItem(at: url) }
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Plan\n- one\n  - two\n- three")
        let made = try OutlineModel(store: store, note: note).linesToItems()
        #expect(made.map(\.text) == ["one", "two", "three"])
        #expect(try store.get(id: note).text == "Plan")

        let m = try OutlineModel(store: store, note: note)
        try m.setState(try #require(m.byId[made[2].id]), .done)
        let text = try m.itemsToText()
        #expect(text == "Plan\n\n- one\n  - two\n- [x] three\n")
        #expect(try store.get(id: note).text == text)
        #expect(try store.children(parent: note).isEmpty, "the items are in the trash")
        #expect(try store.inTrash(id: made[0].id))
    }

    /// A text note with hidden text after its title keeps it when it converts back to text.
    @Test func itemsToTextKeepsTheWholeText() throws {
        let (store, url) = try store()
        defer { try? FileManager.default.removeItem(at: url) }
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Title\nKept\n")
        _ = try store.create(position: .lastIn(parent: note), text: "Item")
        let text = try OutlineModel(store: store, note: note).itemsToText()
        #expect(text == "Title\nKept\n\n- Item\n")
    }
}
