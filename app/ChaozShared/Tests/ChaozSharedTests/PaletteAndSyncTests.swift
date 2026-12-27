import ChaozCore
import Foundation
import Testing
@testable import ChaozShared

/// The palette model with commands of any source (F111): the Mac app gives its menu items, the
/// iOS app its own commands.
@MainActor
@Suite struct PaletteModelTests {
    func model(_ ran: @escaping (String) -> Void = { _ in }) -> PaletteModel {
        let commands = [
            PaletteCommand(title: "Bold", menu: "Format", key: "⌘B") { ran("bold") },
            PaletteCommand(title: "Toggle Done", menu: "Format") { ran("done") },
            PaletteCommand(title: "New Note", menu: "File", key: "⌘N") { ran("new") },
            PaletteCommand(title: "Sync Now", menu: "File") { ran("sync") },
        ]
        return PaletteModel(commands: commands) { q in
            q.isEmpty ? [] : [PaletteModel.Note(id: "n1", title: "Note with \(q)", detail: "")]
        }
    }

    func titles(_ rows: [PaletteModel.Row]) -> [String] {
        rows.map { row in
            switch row {
            case .command(let c): c.title
            case .note(let n): "note: " + n.title
            }
        }
    }

    @Test func commandsComeFirstThenNotes() {
        #expect(titles(model().rows(for: "no")) == ["New Note", "Sync Now", "note: Note with no"],
                "a title that starts with the query comes first")
        #expect(titles(model().rows(for: "")) == [], "an empty query shows no command")
    }

    @Test func aGreaterSignShowsOnlyCommands() {
        #expect(titles(model().rows(for: ">")) == ["Bold", "Toggle Done", "New Note", "Sync Now"])
        #expect(titles(model().rows(for: "> format done")) == ["Toggle Done"], "each word in the title or the menu")
    }

    @Test func aCommandRunsItsAction() {
        var ran: [String] = []
        let m = model { ran.append($0) }
        if case .command(let c) = m.rows(for: ">sync").first { c.run() }
        #expect(ran == ["sync"])
    }

    @Test func atMostFiveCommandsShowAboveTheNotes() {
        let many = (1...8).map { i in PaletteCommand(title: "Go \(i)", menu: "Go") {} }
        let m = PaletteModel(commands: many) { _ in [PaletteModel.Note(id: "n", title: "go", detail: "")] }
        #expect(titles(m.rows(for: "go")).count == PaletteModel.commandsWithNotes + 1)
    }
}

/// The sync controller with no sign-in, on each platform (F111, ADR-048).
@MainActor
@Suite struct SyncControllerTests {
    @Test func withNoSignInNothingSyncsAndDoneStillRuns() {
        let s = SyncController(platform: SyncPlatform(device: "chaoz on test", here: "this device", openURL: { _ in }))
        #expect(!s.signedIn)
        #expect(s.user == "" && s.account == "")
        #expect(s.statusText == "")
        var done = false
        s.syncNow { done = true }
        #expect(done, "Sync Now with no sign-in ends at once")
    }

    @Test func theWakeOfThePlatformIsOptional() {
        let center = NotificationCenter()
        let p = SyncPlatform(device: "d", here: "this iPhone", openURL: { _ in }, wake: (center, Notification.Name("wake")))
        #expect(p.wake?.name == Notification.Name("wake"))
        #expect(SyncController.size(1536).hasSuffix("KB"), "the storage as text, in binary units")
    }
}
