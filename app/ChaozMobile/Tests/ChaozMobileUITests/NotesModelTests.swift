import ChaozCore
import ChaozEditor
import ChaozShared
import SwiftUI
import Testing
import UIKit
@testable import ChaozMobileUI

/// Runs `body` from a block of the main run loop, not from the main queue: WKWebView answers on
/// the main queue (see Support.swift of ChaozEditorTests). Run with no parallel tests.
@MainActor
func onRunLoop(_ body: @escaping @MainActor () throws -> Void) async throws {
    var failure: Error?
    await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
        CFRunLoopPerformBlock(CFRunLoopGetMain(), CFRunLoopMode.commonModes.rawValue) {
            MainActor.assumeIsolated { do { try body() } catch { failure = error } }
            done.resume()
        }
        CFRunLoopWakeUp(CFRunLoopGetMain())
    }
    if let failure { throw failure }
}

@MainActor
func until(_ condition: () -> Bool, seconds: Double = 10) -> Bool {
    let end = Date().addingTimeInterval(seconds)
    while !condition() && Date() < end { RunLoop.current.run(mode: .default, before: Date().addingTimeInterval(0.005)) }
    return condition()
}

/// A scratch store and the model with the root view in a window of the given size.
@MainActor
final class Fixture {
    let dir: URL
    let path: String
    let store: ChaozStore
    let model: NotesModel
    let window: UIWindow

    init(size: CGSize = CGSize(width: 1180, height: 820)) throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        path = dir.appendingPathComponent("chaoz.db").path
        store = try ChaozStore.open(path: path)
        model = NotesModel(store: store, path: path)
        window = UIWindow(frame: CGRect(origin: .zero, size: size))
        window.rootViewController = UIHostingController(rootView: RootView(model: model))
        window.makeKeyAndVisible()
        _ = until({ false }, seconds: 0.2)
    }

    func note(_ text: String) throws -> String {
        try store.create(position: .firstIn(parent: rootId()), text: text)
    }

    func close() {
        window.isHidden = true
        try? FileManager.default.removeItem(at: dir)
    }
}

@MainActor
@Suite(.serialized) struct NotesModelTests {
    @Test func aNewNoteTakesTextAndTheListShowsIt() async throws {
        try await onRunLoop {
            let f = try Fixture()
            defer { f.close() }
            let id = try #require(f.model.newNote())
            #expect(f.model.selection == id)
            #expect(f.model.rows.first?.id == id)
            // The app does not wait for the page, and Return asks the app first: each step waits
            // for the page, as a person who types does.
            f.model.editor.simulate(.type("Groceries"))
            #expect(until { f.model.editor.text == "Groceries" })
            f.model.editor.simulate(.returnKey)
            #expect(until { f.model.editor.text.hasPrefix("Groceries\n") })
            f.model.editor.simulate(.type("milk"))
            let saved = until { (try? f.store.get(id: id).text) == "Groceries\nmilk" }
            #expect(saved, "the splices are saved in order: editor \(f.model.editor.text.debugDescription), store \(((try? f.store.get(id: id).text) ?? "-").debugDescription), editable \(f.model.editor.isEditable)")
            #expect(until { f.model.rows.first?.title == "Groceries" }, "the list shows the title soon")
            #expect(f.model.rows.first?.detail == "milk")
        }
    }

    @Test func theSidebarFiltersAndTheSearchFinds() async throws {
        try await onRunLoop {
            let f = try Fixture()
            defer { f.close() }
            _ = try f.note("Plan #work\n- [ ] call the bank")
            _ = try f.note("Poem\nroses are red")
            f.model.reload()
            #expect(f.model.rows.count == 2)
            #expect(f.model.tags.map(\.title) == ["work"])
            f.model.filter = .todo
            #expect(f.model.rows.map(\.title) == ["Plan #work"])
            f.model.filter = .tag("work")
            #expect(f.model.rows.map(\.title) == ["Plan #work"])
            f.model.filter = .all
            f.model.query = "roses"
            #expect(f.model.rows.map(\.title) == ["Poem"])
            #expect(f.model.rows.first?.detail.contains("roses") == true, "the row shows the match")
        }
    }

    @Test func aNoteWithItemsOpensAsAnOutline() async throws {
        try await onRunLoop {
            let f = try Fixture()
            defer { f.close() }
            let note = try f.note("Packing")
            _ = try f.store.outlineEdit(steps: #"[["create","last","\#(note)","shirts",""],["create","last","\#(note)","socks",""]]"#)
            let text = try f.note("Just text")
            f.model.reload()
            f.model.selection = note
            #expect(f.model.showsOutline)
            #expect(until { f.model.editor.showsOutline })
            // The snapshot waits for the page: the app does not wait (waits is false).
            f.model.editor.waits = true
            #expect(f.model.editor.outlineSnapshot()?["lines"] as? [String] == ["shirts", "socks"])
            f.model.editor.waits = false
            f.model.selection = text
            #expect(!f.model.showsOutline && !f.model.editor.showsOutline)
        }
    }

    @Test func trashRemovesTheNoteAndAWriteOfAnotherProcessShows() async throws {
        try await onRunLoop {
            let f = try Fixture()
            defer { f.close() }
            let a = try f.note("First")
            f.model.reload()
            f.model.selection = a
            f.model.trashNote()
            #expect(f.model.selection == nil)
            #expect(f.model.rows.isEmpty)
            // The share extension writes with its own handle (F114).
            let other = try ChaozStore.open(path: f.path)
            _ = try other.create(position: .firstIn(parent: rootId()), text: "From the share sheet")
            #expect(until { f.model.rows.first?.title == "From the share sheet" }, "the watcher of the store sees the write")
        }
    }

    /// F113: the sign-in comes back to the redirect that the server accepts for the app.
    @Test func theSignInOfTheAppComesBackToTheAppRedirect() {
        let platform = SyncPlatform.ios
        #expect(platform.appRedirect?.redirect == "chaoz://callback", "server/src/oauth.rs APP_CALLBACK")
        #expect(platform.device.hasPrefix("chaoz on "))
        #expect(BackgroundSync.identifier == "at.73c.chaoz.sync", "App/Info.plist BGTaskSchedulerPermittedIdentifiers")
    }

    /// F113: a merge of the sync shows in the list and in the open note, and a refresh with no
    /// sign-in ends at once.
    @Test func aChangeOfTheSyncShowsInTheOpenNote() async throws {
        let f = try Fixture()
        defer { f.close() }
        try await onRunLoop {
            let id = try f.note("Plan\nfirst")
            f.model.reload()
            f.model.selection = id
            #expect(until { f.model.editor.text == "Plan\nfirst" })
            // The merge writes through the same handle of the store as the app.
            _ = try f.store.saveText(id: id, change: .replace(text: "Plan\nfrom the Mac"))
            f.model.syncApplied(changed: [id])
            #expect(until { f.model.editor.text == "Plan\nfrom the Mac" }, "the open note shows the merge: \(f.model.editor.text.debugDescription)")
            #expect(f.model.rows.first?.detail == "from the Mac")
        }
        await f.model.sync.refresh()
        #expect(!f.model.sync.signedIn)
    }

    /// The search of the sidebar finds in all notes, whatever the filter, and opens a match with
    /// All Notes behind it.
    @Test func theSidebarSearchesAllNotesAndOpensAMatch() async throws {
        try await onRunLoop {
            let f = try Fixture(size: CGSize(width: 390, height: 844))
            defer { f.close() }
            let poem = try f.note("Poem\nroses are red")
            _ = try f.note("Plan #work\n- [ ] call the bank")
            f.model.reload()
            f.model.filter = .tag("work")
            f.model.sidebarQuery = "roses"
            #expect(f.model.matches.map(\.id) == [poem], "the tag does not hide the match")
            #expect(f.model.matches.first?.detail.contains("roses") == true)
            #expect(f.model.rows.map(\.title) == ["Plan #work"], "the list of the filter does not change")
            f.model.openMatch(poem)
            #expect(f.model.selection == poem)
            #expect(f.model.filter == .all && f.model.query.isEmpty)
            #expect(until { f.model.editor.text == "Poem\nroses are red" })
            // A new write shows in the matches.
            _ = try f.note("Ode\nroses again")
            f.model.reload()
            #expect(f.model.matches.count == 2)
            f.model.sidebarQuery = ""
            #expect(f.model.matches.isEmpty)
        }
    }

    /// A swipe trashes its row, not the open note.
    @Test func aSwipeTrashesItsRow() async throws {
        try await onRunLoop {
            let f = try Fixture()
            defer { f.close() }
            let a = try f.note("Open")
            let b = try f.note("Swiped")
            f.model.reload()
            f.model.selection = a
            f.model.trashNote(b)
            #expect(f.model.selection == a)
            #expect(f.model.rows.map(\.id) == [a])
        }
    }

    /// F119: a swipe archives its row; the open note goes to the archive and closes; the
    /// archive lists both, and the action takes a note out again.
    @Test func archiveMovesANoteIntoTheArchiveAndOut() async throws {
        try await onRunLoop {
            let f = try Fixture()
            defer { f.close() }
            let a = try f.note("Open")
            let b = try f.note("Swiped")
            f.model.reload()
            f.model.selection = a
            f.model.toggleArchived(b)
            #expect(f.model.selection == a)
            #expect(f.model.rows.map(\.id) == [a])
            #expect(f.model.isArchived(b))
            f.model.toggleArchived()
            #expect(f.model.selection == nil)
            #expect(f.model.rows.isEmpty)
            f.model.filter = .archive
            #expect(Set(f.model.rows.map(\.id)) == [a, b])
            f.model.toggleArchived(b)
            #expect(f.model.rows.map(\.id) == [a])
            #expect(!f.model.isArchived(b))
        }
    }

    @Test func theWindowFitsAnIPhoneAndAnIPad() async throws {
        try await onRunLoop {
            for size in [CGSize(width: 390, height: 844), CGSize(width: 1366, height: 1024)] {
                let f = try Fixture(size: size)
                defer { f.close() }
                _ = try f.note("A note")
                f.model.reload()
                f.window.layoutIfNeeded()
                #expect(f.window.rootViewController?.view.bounds.size == size)
                f.model.selection = f.model.rows.first?.id
                _ = until({ false }, seconds: 0.3)
                #expect(f.model.editor.view.window === f.window, "the editor is in the window at \(size)")
            }
        }
    }

    @Test func theKeysOfTheIPadAreTheKeysOfTheMac() {
        let model = NotesModel(store: try! ChaozStore.open(path: FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".db").path))
        let keys = KeyCommands.commands(model, search: {}).map { "\($0.0)" }
        #expect(keys.contains("New Note") && keys.contains("Convert to Outline") && keys.contains("Heading 6"))
        #expect(!keys.contains("Bold"), "the page takes Command-B itself")
    }
}
