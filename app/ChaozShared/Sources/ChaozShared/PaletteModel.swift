import Foundation

/// One command of the palette, with its key. Each app makes the commands from its own menus or
/// key commands: the Mac app from the items of its menus (PaletteMenu.swift of ChaozApp).
@MainActor
public final class PaletteCommand {
    public let title: String
    /// The menu of the command, such as "Format".
    public let menu: String
    /// The key, such as "⇧⌘T", or "" for no key.
    public let key: String
    /// The object that the command comes from, such as a menu item.
    public let source: AnyObject?
    private let action: () -> Void

    public init(title: String, menu: String, key: String = "", source: AnyObject? = nil, run: @escaping () -> Void) {
        self.title = title
        self.menu = menu
        self.key = key
        self.source = source
        action = run
    }

    /// Runs the command.
    public func run() { action() }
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
    public static let commandsWithNotes = 5

    public let commands: [PaletteCommand]
    private let searchNotes: (String) -> [Note]

    /// - Parameter searchNotes: the notes for a query; an empty query gives the newest notes.
    public init(commands: [PaletteCommand], searchNotes: @escaping (String) -> [Note]) {
        self.commands = commands
        self.searchNotes = searchNotes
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
    public func matching(_ query: String) -> [PaletteCommand] {
        let words = query.lowercased().split(separator: " ").map(String.init)
        let found = commands.filter { c in
            let text = (c.title + " " + c.menu).lowercased()
            return words.allSatisfy { text.contains($0) }
        }
        let q = query.lowercased().trimmingCharacters(in: .whitespaces)
        return found.filter { $0.title.lowercased().hasPrefix(q) } + found.filter { !$0.title.lowercased().hasPrefix(q) }
    }
}
