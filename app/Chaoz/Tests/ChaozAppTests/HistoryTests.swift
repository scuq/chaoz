import AppKit
import ChaozCore
import Foundation
import Testing
@testable import ChaozApp

/// F034: the texts of Note › History, and a restore with its undo in a scratch store.
@MainActor
@Suite struct HistoryTests {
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
