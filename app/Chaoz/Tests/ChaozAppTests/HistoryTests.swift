import AppKit
import ChaozCore
import Foundation
import Testing
@testable import ChaozApp
import ChaozShared

/// F034: the texts of Note › History, and a restore with its undo in a scratch store.
@MainActor
@Suite struct HistoryTests {
    @Test func theComparisonMarksTheAddedAndTheRemovedLines() {
        let font = NSFont.systemFont(ofSize: 12)
        let s = HistoryText.body(version: "Plan\nold line\nend", current: "Plan\nnew line\nend", font: font)
        #expect(s.string == "  Plan\n− old line\n+ new line\n  end\n")
        let removed = (s.string as NSString).range(of: "− old line")
        #expect(s.attribute(.strikethroughStyle, at: removed.location, effectiveRange: nil) as? Int == NSUnderlineStyle.single.rawValue)
        #expect(HistoryText.body(version: "only", current: nil, font: font).string == "only")
    }

    @Test func aRestoreAndItsUndoGoThroughTheStore() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: dir.appendingPathComponent("s.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Trip")
        let item = try store.create(position: .lastIn(parent: note), text: "train")
        let old = try store.noteVersion(note: note)
        try store.saveText(id: note, change: .replace(text: "Trip to Vienna"))
        try store.delete(id: item)
        let before = try store.noteVersion(note: note)
        try store.restoreNote(version: old)
        #expect(try store.noteVersion(note: note).markdown() == "Trip\n\n- train")
        try store.restoreNote(version: before)
        #expect(try store.noteVersion(note: note).markdown() == "Trip to Vienna")
    }
}
