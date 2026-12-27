import AppKit
import Carbon.HIToolbox
import Foundation
import Testing
@testable import ChaozApp
import ChaozShared

@MainActor
@Suite(.serialized) struct GlobalKeyTests {
    @Test func theDefaultKeysAreControlOptionSpaceAndF4() {
        let keys = Shortcut.captureDefaults.compactMap { $0 }
        #expect(keys.map { $0.label } == ["⌃⌥Space", "F4"])
        #expect(keys.allSatisfy { $0.isValid })
        #expect(AppSettings().captureKeys == Shortcut.captureDefaults)
    }

    @Test func aKeyAloneCannotBeAGlobalKey() {
        #expect(!Shortcut(keyCode: UInt32(kVK_ANSI_A), modifiers: 0, key: "A").isValid, "it would stop typing")
        #expect(!Shortcut(keyCode: UInt32(kVK_ANSI_A), modifiers: UInt32(shiftKey), key: "A").isValid)
        #expect(Shortcut(keyCode: UInt32(kVK_ANSI_K), modifiers: UInt32(cmdKey | shiftKey), key: "K").label == "⇧⌘K")
        #expect(Shortcut(keyCode: UInt32(kVK_F13), modifiers: 0, key: "F13").isValid)
    }

    @Test func theSettingsKeepAChangedAndARemovedKey() throws {
        let name = "chaoz-test-\(UUID().uuidString)"
        let d = try #require(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        #expect(AppSettings.load(d).captureKeys == Shortcut.captureDefaults)
        var s = AppSettings()
        s.captureKeys = [Shortcut(keyCode: UInt32(kVK_ANSI_N), modifiers: UInt32(controlKey | optionKey), key: "N"), nil]
        s.save(d)
        #expect(AppSettings.load(d).captureKeys == s.captureKeys)
    }

    /// ADR-045: Lexend is the default; the old stored default Atkinson becomes Lexend once, and a
    /// later choice of Atkinson stays.
    @Test func theOldDefaultFontBecomesLexendOnce() throws {
        let name = "chaoz-test-\(UUID().uuidString)"
        let d = try #require(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        #expect(AppSettings.load(d).font == .lexend)
        d.set("atkinson", forKey: "noteFont")
        d.set(2, forKey: "settingsVersion")
        #expect(AppSettings.load(d).font == .lexend)
        d.set("plex", forKey: "noteFont")
        #expect(AppSettings.load(d).font == .plex)
        var s = AppSettings()
        s.font = .atkinson
        s.save(d)
        #expect(AppSettings.load(d).font == .atkinson)
    }

    /// macOS accepts the keys with no Accessibility permission, and gives them back.
    @Test func macOSAcceptsTheKeys() {
        let keys = GlobalKeys.shared
        let rare: [Shortcut?] = [Shortcut(keyCode: UInt32(kVK_F19), modifiers: UInt32(cmdKey | controlKey | optionKey | shiftKey), key: "F19"), nil]
        #expect(keys.register(rare))
        #expect(keys.refused.isEmpty)
        keys.suspend()
        #expect(keys.register(rare), "after suspend the key is free again")
        keys.register([])
    }

    @Test func quickCaptureIsInTheMenuAndThePalette() {
        _ = NSApplication.shared
        let menu = MainMenu.make()
        let model = PaletteModel(menu: menu) { _ in [] }
        #expect(model.commands.contains { $0.title == "Quick Capture" })
    }
}
