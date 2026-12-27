import ChaozCore
import Foundation
import Testing
@testable import ChaozApp
import ChaozShared

/// F033: the texts of a shared note in the list, the status line, and Note › Share.
@MainActor
@Suite struct ShareTests {
    @Test func theListShowsTheOwnerAndTheRole() {
        #expect(NoteList.sharedText(nil) == "")
        #expect(NoteList.sharedText(ShareMark(owner: "alice", role: .read, members: 0)) == "alice · read-only")
        #expect(NoteList.sharedText(ShareMark(owner: "alice", role: .write, members: 0)) == "alice · can edit")
        #expect(NoteList.sharedText(ShareMark(owner: "", role: .owner, members: 2)) == "Shared with 2 users")
    }

    @Test func theShareWindowSaysWhatTheUserCanDo() {
        let mine = ShareInfo(owner: "alice", role: "owner", members: [])
        #expect(ShareWindow.summary(mine).hasPrefix("Only you have this note"))
        #expect(ShareWindow.summary(ShareInfo(owner: "alice", role: "read", members: [])) == "alice shares this note with you. You can read it.")
        #expect(ShareWindow.role(index: 1) == "write")
        #expect(ShareWindow.role(index: 0) == "read")
    }

    @Test func theSidebarHasTheFilterShared() {
        #expect(SidebarEntry.fixed.contains(.shared))
        if case .shared = SidebarEntry.shared.filter() {} else { Issue.record("Shared gives the filter shared") }
    }
}
