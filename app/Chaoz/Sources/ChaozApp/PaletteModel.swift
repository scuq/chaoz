import AppKit

/// One command of the palette: a menu item of the app, with its key.
@MainActor
public final class PaletteCommand {
    public let title: String
    /// The menu of the command, such as "Format".
    public let menu: String
    /// The key, such as "⇧⌘T", or "" for no key.
    public let key: String
    let item: NSMenuItem

    init(item: NSMenuItem, menu: String) {
        self.item = item
        self.menu = menu
        title = item.title
        key = PaletteModel.keyLabel(item)
    }

    /// Runs the command as the menu does: to the target of the item, or else through the
    /// responder chain from the key window, for example to the editor.
    func run() {
        guard let action = item.action else { return }
        NSApp.sendAction(action, to: item.target, from: item)
    }
}

/// What the palette shows for a query: commands and notes (principles 3 and 5).
@MainActor
public final class PaletteModel {
    /// A note in the results, with its first match.
    public struct Note: Equatable {
        public var id: String
        public var title: String
        public var detail: String
        /// The first match in UTF-16 units, for the editor (ADR-006).
        public var position: Int
        public var length: Int

        public init(id: String, title: String, detail: String, position: Int = 0, length: Int = 0) {
            self.id = id
            self.title = title
            self.detail = detail
            self.position = position
            self.length = length
        }
    }

    public enum Row {
        case command(PaletteCommand)
        case note(Note)
    }

    /// The number of commands above the notes, unless the query starts with ">".
    static let commandsWithNotes = 5

    public let commands: [PaletteCommand]
    private let searchNotes: (String) -> [Note]

    /// - Parameter searchNotes: the notes for a query; an empty query gives the newest notes.
    public init(menu: NSMenu, searchNotes: @escaping (String) -> [Note]) {
        commands = Self.commands(in: menu)
        self.searchNotes = searchNotes
    }

    /// Each item of the menus that does something, except the item that opens the palette.
    public static func commands(in menu: NSMenu, path: String = "") -> [PaletteCommand] {
        var out: [PaletteCommand] = []
        for item in menu.items where !item.isSeparatorItem && !item.isHidden {
            if let sub = item.submenu {
                out += commands(in: sub, path: path.isEmpty && menu.supermenu == nil ? item.title : path)
            } else if item.action != nil && item.action != #selector(AppDelegate.openPalette(_:)) {
                out.append(PaletteCommand(item: item, menu: path))
            }
        }
        return out
    }

    /// The rows for the query. ">" at the start shows only commands, and ">" alone shows each
    /// command. Otherwise the best commands come first, then the notes from the core search.
    public func rows(for query: String) -> [Row] {
        let trimmed = query.trimmingCharacters(in: .whitespaces)
        if trimmed.hasPrefix(">") {
            return matching(String(trimmed.dropFirst())).map { .command($0) }
        }
        let cmds = trimmed.isEmpty ? [] : matching(trimmed).prefix(Self.commandsWithNotes).map { Row.command($0) }
        return cmds + searchNotes(query).map { .note($0) }
    }

    /// The commands whose title and menu contain each word of the query, titles that start with
    /// the query first.
    func matching(_ query: String) -> [PaletteCommand] {
        let words = query.lowercased().split(separator: " ").map(String.init)
        let found = commands.filter { c in
            let text = (c.title + " " + c.menu).lowercased()
            return words.allSatisfy { text.contains($0) }
        }
        let q = query.lowercased().trimmingCharacters(in: .whitespaces)
        return found.filter { $0.title.lowercased().hasPrefix(q) } + found.filter { !$0.title.lowercased().hasPrefix(q) }
    }

    /// The key of a menu item as the menus show it, such as "⇧⌘T".
    public static func keyLabel(_ item: NSMenuItem) -> String {
        let key = item.keyEquivalent
        if key.isEmpty { return "" }
        var mods = item.keyEquivalentModifierMask
        if key.count == 1, let c = key.first, c.isUppercase { mods.insert(.shift) }
        var s = ""
        if mods.contains(.control) { s += "⌃" }
        if mods.contains(.option) { s += "⌥" }
        if mods.contains(.shift) { s += "⇧" }
        if mods.contains(.command) { s += "⌘" }
        switch key {
        case "\u{8}", "\u{7f}": s += "⌫"
        case "\r": s += "↩"
        case " ": s += "Space"
        case "\u{1b}": s += "⎋"
        case "\t": s += "⇥"
        case String(UnicodeScalar(NSUpArrowFunctionKey)!): s += "↑"
        case String(UnicodeScalar(NSDownArrowFunctionKey)!): s += "↓"
        case String(UnicodeScalar(NSLeftArrowFunctionKey)!): s += "←"
        case String(UnicodeScalar(NSRightArrowFunctionKey)!): s += "→"
        default: s += key.uppercased()
        }
        return s
    }
}
