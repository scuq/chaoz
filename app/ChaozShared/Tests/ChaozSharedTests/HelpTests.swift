import ChaozCore
import Foundation
import Testing
@testable import ChaozShared

/// F036: the texts of a help request in the bar over the note and in the note list, and the
/// request in a store through the interface of the core.
@MainActor
@Suite struct HelpTests {
    func request(_ state: RequestState, agent: String = "", answer: String = "", versions: [UInt64] = []) -> HelpRequest {
        HelpRequest(text: "make a clean note of this", askedBy: "alice", askedMs: 0, state: state, agent: agent, changedMs: 0, answer: answer, versions: versions)
    }

    @Test func theBarShowsTheStateAndTheAnswer() {
        #expect(HelpText.bar(nil) == "")
        #expect(HelpText.bar(request(.open)) == "Ask AI: “make a clean note of this”. No agent took the request yet.")
        #expect(HelpText.bar(request(.taken, agent: "Claude")) == "Claude works on the request “make a clean note of this”.")
        #expect(HelpText.bar(request(.done, agent: "Claude", answer: "I made a list.")) == "Claude: I made a list.")
        #expect(HelpText.bar(request(.canceled)) == "", "a canceled request hides the bar")
        #expect(HelpText.endTitle(.open) == "Cancel Request")
        #expect(HelpText.endTitle(.done) == "Dismiss")
    }

    @Test func showChangesOpensTheNewestVersionOfTheAgent() {
        #expect(HelpText.changes(request(.done, versions: [4, 7])) == [7, 4])
        #expect(HelpText.changes(request(.taken, versions: [4])) == [])
    }

    @Test func theListMarksANoteWithARequest() {
        #expect(HelpText.mark(nil) == "")
        #expect(HelpText.mark(.open) == "Ask AI")
        #expect(HelpText.mark(.taken) == "AI works")
        #expect(HelpText.mark(.done) == "AI answered")
        #expect(HelpText.mark(.canceled) == "")
    }

    @Test func undoAIChangeNamesTheAgent() {
        #expect(HelpText.undoTitle(nil) == "Undo AI Change")
        #expect(HelpText.undoTitle("Claude Code") == "Undo Change of Claude Code")
    }

    @Test func aRequestOfTheStoreGoesFromOpenToCanceled() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("chaoz-help-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: dir.appendingPathComponent("s.db").path)
        let note = try store.create(position: .lastIn(parent: rootId()), text: "Board")
        #expect(try store.requestState(note: note) == nil)
        try store.askHelp(note: note, text: "sort this", askedBy: "alice")
        #expect(try store.requestState(note: note) == .open)
        #expect(try store.helpRequest(note: note)?.text == "sort this")
        try store.cancelHelp(note: note)
        #expect(try store.requestState(note: note) == .canceled)
        #expect(throws: ChaozError.self) { try store.askHelp(note: note, text: "  ", askedBy: "alice") }
        // F037: a note that no agent changed has nothing to undo.
        #expect(try store.lastAgentChange(note: note) == nil)
        #expect(try store.undoAgentChange(note: note) == false)
    }
}
