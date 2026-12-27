import AppKit
import ChaozCore
import Foundation
import Testing
@testable import ChaozApp
import ChaozShared

@MainActor
@Suite(.serialized) struct PaletteTests {
    /// Each menu item that does something, except the item that opens the palette.
    func menuCommands(_ menu: NSMenu) -> [NSMenuItem] {
        menu.items.flatMap { item -> [NSMenuItem] in
            if let sub = item.submenu { return menuCommands(sub) }
            guard !item.isSeparatorItem, let a = item.action, a != #selector(AppDelegate.openPalette(_:)) else { return [] }
            return [item]
        }
    }

    @Test func eachCommandOfTheAppIsInThePaletteWithItsKey() {
        _ = NSApplication.shared
        let menu = MainMenu.make()
        let model = PaletteModel(menu: menu) { _ in [] }
        let items = menuCommands(menu)
        #expect(items.count >= 25)
        #expect(model.rows(for: ">").count == items.count, "> alone shows each command")
        for item in items {
            let found = model.rows(for: ">" + item.title).compactMap { row -> PaletteCommand? in
                if case .command(let c) = row, c.source === item { return c }
                return nil
            }
            #expect(found.count == 1, "\(item.title) is in the palette")
            #expect(found.first?.key == PaletteModel.keyLabel(item))
            #expect(!item.keyEquivalent.isEmpty == !(found.first?.key.isEmpty ?? true))
        }
        let keys = Dictionary(model.commands.map { ($0.title, $0.key) }, uniquingKeysWith: { a, _ in a })
        #expect(keys["New Note"] == "⌘N")
        #expect(keys["Task"] == "⇧⌘T")
        #expect(keys["Move Note to Trash"] == "⌘⌫")
        #expect(keys["Done / Open"] == "⌘↩")
        #expect(keys["Show or Hide the Sidebar"] == "⌃⌘S")
        #expect(keys["Search in Sidebar"] == "⇧⌘F")
        #expect(keys["Open Palette"] == nil, "the palette does not list itself")
    }

    @Test func commandsComeBeforeNotesAndAngleBracketShowsOnlyCommands() {
        _ = NSApplication.shared
        let note = PaletteModel.Note(id: "1", title: "Bold ideas", detail: "")
        let model = PaletteModel(menu: MainMenu.make()) { q in q.isEmpty || q.lowercased().contains("bold") ? [note] : [] }
        let rows = model.rows(for: "bold")
        guard case .command(let first) = rows.first else { Issue.record("a command first"); return }
        #expect(first.title == "Bold")
        guard case .note(let last) = rows.last else { Issue.record("a note last"); return }
        #expect(last == note)
        #expect(model.rows(for: ">bold").allSatisfy { if case .command = $0 { true } else { false } })
        #expect(model.rows(for: "").count == 1, "an empty query shows the newest notes and no commands")
    }

    /// The user reaches a note and a command with the keyboard only.
    @Test func theKeyboardOpensANoteAtItsMatchAndRunsACommand() throws {
        _ = NSApplication.shared
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = try ChaozStore.open(path: dir.appendingPathComponent("s.db").path)
        _ = try store.create(position: .lastIn(parent: rootId()), text: "buy oat milk")
        let trip = try store.create(position: .lastIn(parent: rootId()), text: "Trip to Graz in May")

        final class Target: NSObject {
            var ran = 0
            @objc func ping(_ sender: Any?) { ran += 1 }
        }
        let target = Target()
        let menu = NSMenu()
        let tools = NSMenu(title: "Tools")
        let ping = tools.addItem(withTitle: "Ping the target", action: #selector(Target.ping(_:)), keyEquivalent: "p")
        ping.target = target
        let holder = NSMenuItem(title: "Tools", action: nil, keyEquivalent: "")
        holder.submenu = tools
        menu.addItem(holder)

        let model = PaletteModel(menu: menu) { q in
            ((try? store.search(query: q, limit: 10, includeTrash: false)) ?? []).map {
                PaletteModel.Note(id: $0.item, title: $0.snippet, detail: "", position: Int($0.position), length: Int($0.length))
            }
        }
        let palette = Palette(model: model)
        var opened: PaletteModel.Note?
        palette.onOpenNote = { opened = $0 }
        let window = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 700),
                              styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.makeKeyAndOrderFront(nil)
        defer { window.orderOut(nil) }

        palette.open(over: window)
        #expect(palette.isOpen)
        palette.type("gra")
        #expect(palette.rows.count == 1)
        palette.key(#selector(NSResponder.moveDown(_:)))
        palette.key(#selector(NSResponder.moveUp(_:)))
        #expect(palette.selectedRow == 0)
        palette.key(#selector(NSResponder.insertNewline(_:)))
        #expect(opened?.id == trip)
        #expect(opened?.position == 8)
        #expect(opened?.length == 4)
        #expect(!palette.isOpen)

        palette.open(over: window)
        palette.type(">ping")
        palette.key(#selector(NSResponder.insertNewline(_:)))
        #expect(target.ran == 1)

        palette.open(over: window)
        palette.key(#selector(NSResponder.cancelOperation(_:)))
        #expect(!palette.isOpen, "Escape closes the palette")
    }
}
