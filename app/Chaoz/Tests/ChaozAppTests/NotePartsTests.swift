import AppKit
import ChaozCore
import ChaozEditor
import Foundation
import Testing
@testable import ChaozApp

/// F021: named outlines between the paragraphs of a note (ADR-022).
@MainActor
@Suite(.serialized) struct NotePartsTests {
    @Test func markersSplitTheText() {
        let m = NoteParts.marker("a")
        #expect(NoteParts.split("plain text") == nil)
        #expect(NoteParts.split("one\n\(m)\ntwo") == [
            .prose(start: 0, length: 3, fix: nil), .outline("a"), .prose(start: 5 + m.utf16.count, length: 3, fix: nil),
        ])
        // At the start, next to a marker, and at the end: empty parts, with the line break to come.
        let b = NoteParts.marker("b")
        let text = "\(m)\n\(b)"
        #expect(NoteParts.split(text) == [
            .prose(start: 0, length: 0, fix: 0), .outline("a"),
            .prose(start: m.utf16.count + 1, length: 0, fix: m.utf16.count + 1), .outline("b"),
            .prose(start: text.utf16.count + 1, length: 0, fix: text.utf16.count),
        ])
        #expect(NoteParts.id(inLine: "<!-- outline:x y -->") == nil, "an id has no space")
        #expect(NotePreview.preview("Title\n\(m)\nmore") == "more")
    }

    @Test func insertOutlineKeepsTheTextAroundIt() throws {
        _ = NSApplication.shared
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("parts.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Title\nIntro")
        let old = try store.create(position: .lastIn(parent: note), text: "Old item")
        let (outline, window) = hostOutliner(try OutlineModel(store: store, note: note), inlineNote: true)
        defer { outline.close(); window.close() }

        outline.edit(outline.note, at: 2)
        outline.insertOutline()
        let group = try #require(outline.naming)
        let marker = NoteParts.marker(group.id)
        #expect(try store.get(id: note).text == "Title\n\(marker)\nIntro", "after the line of the cursor")
        #expect(try store.children(parent: note) == [group.id])
        #expect(try store.children(parent: group.id) == [old], "the items of a note with no marker go into the outline")
        #expect(outline.list.rows.map(\.text) == ["Title", "Outline", "Old item", "Intro"])

        // The name, then Return adds the first item of the outline.
        try #require(outline.focusedEditor).simulate(.type("Bugs"))
        try #require(outline.focusedEditor).simulate(.returnKey)
        try #require(outline.focusedEditor).simulate(.type("fix it"))
        #expect(try store.get(id: group.id).text == "Bugs")
        #expect(try store.children(parent: group.id).count == 2)

        // Prose before and after the outline.
        let parts = outline.model.proseNodes
        #expect(parts.count == 2)
        outline.edit(parts[0], at: 5)
        try #require(outline.focusedEditor).simulate(.type(" page"))
        outline.edit(parts[1], at: 5)
        try #require(outline.focusedEditor).simulate(.type(" text"))
        #expect(try store.get(id: note).text == "Title page\n\(marker)\nIntro text")
        #expect(outline.list.rows.map(\.text) == ["Title page", "Bugs", "fix it", "Old item", "Intro text"])

        // An outline in the trash takes its marker with it; the text stays.
        outline.navigate(group)
        outline.trash([group])
        #expect(try store.get(id: note).text == "Title page\nIntro text")
        #expect(outline.list.rows.map(\.text) == ["Title page\nIntro text"])
    }

    @Test func textAfterAnOutlineAtTheEnd() throws {
        _ = NSApplication.shared
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("end.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Title")
        let model = try OutlineModel(store: store, note: note)
        let group = try model.insertOutline(in: nil, at: 5)
        let marker = NoteParts.marker(group.id)
        #expect(try store.get(id: note).text == "Title\n\(marker)")
        let (outline, window) = hostOutliner(try OutlineModel(store: store, note: note), inlineNote: true)
        defer { outline.close(); window.close() }
        let after = try #require(outline.model.proseNodes.last)
        #expect(outline.list.rows.last === after, "an empty part after the outline, to type in")
        outline.edit(after, at: 0)
        try #require(outline.focusedEditor).simulate(.type("After"))
        #expect(try store.get(id: note).text == "Title\n\(marker)\nAfter")
    }

    @Test func undoPutsTheMarkerBack() throws {
        _ = NSApplication.shared
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: url) }
        let store = try ChaozStore.open(path: url.appendingPathComponent("undo.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Title\nBelow")
        let model = try OutlineModel(store: store, note: note)
        let group = try model.insertOutline(in: nil, at: 2)
        let item = try store.create(position: .lastIn(parent: group.id), text: "Item")
        let text = try store.get(id: note).text
        let (outline, window) = hostOutliner(try OutlineModel(store: store, note: note), inlineNote: true)
        defer { outline.close(); window.close() }

        let g = try #require(outline.model.byId[group.id])
        outline.navigate(g)
        outline.trash([g])
        #expect(try store.get(id: note).text == "Title\nBelow")
        outline.undo()
        #expect(try store.get(id: note).text == text, "the outline is back at its place in the text")
        #expect(outline.list.rows.map(\.text) == ["Title", "Outline", "Item", "Below"])

        // Undo of a duplicate selects the original.
        let i = try #require(outline.model.byId[item])
        outline.navigate(i)
        outline.duplicate([i])
        outline.undo()
        #expect(outline.list.selectedNodes.map(\.id) == [item])
    }
}
