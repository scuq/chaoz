import Foundation
import ChaozCore

/// An entry of the sidebar: a fixed filter or a tag (F024).
public enum SidebarEntry: Hashable {
    case all, untagged, todo, aiTodo, today, pinned, shared, archive, aiMemory, gameBuilds, trash
    case tag(String)

    public static let fixed: [SidebarEntry] = [.all, .untagged, .todo, .aiTodo, .today, .pinned, .shared, .archive, .aiMemory, .gameBuilds, .trash]

    public var title: String {
        switch self {
        case .all: "All Notes"
        case .untagged: "Untagged"
        case .todo: "Todo"
        case .aiTodo: "AI Todo"
        case .today: "Today"
        case .pinned: "Pinned"
        case .shared: "Shared"
        case .archive: "Archive"
        case .aiMemory: "AI Memory"
        case .gameBuilds: "Game Builds"
        case .trash: "Trash"
        case .tag(let t): String(t.split(separator: "/").last ?? Substring(t))
        }
    }

    public var symbol: String {
        switch self {
        case .all: "note.text"
        case .untagged: "tag.slash"
        case .todo: "checkmark.square"
        case .aiTodo: "sparkles.rectangle.stack"
        case .today: "calendar"
        case .pinned: "pin"
        case .shared: "person.2"
        case .archive: "archivebox"
        case .aiMemory: "brain"
        case .gameBuilds: "gamecontroller"
        case .trash: "trash"
        case .tag: "number"
        }
    }

    /// The filter of the core; Today starts at the last midnight.
    public func filter(now: Date = Date()) -> NoteFilter {
        switch self {
        case .all: .all
        case .untagged: .untagged
        case .todo: .todo
        case .aiTodo: .aiTodo
        case .today: .changedSince(ms: UInt64(Calendar.current.startOfDay(for: now).timeIntervalSince1970 * 1000))
        case .pinned: .pinned
        case .shared: .shared
        case .archive: .archived
        case .aiMemory: .memory
        case .gameBuilds: .gameData
        case .trash: .trash
        case .tag(let t): .tag(tag: t)
        }
    }

    /// True if a new note shows in this filter.
    public var showsNewNotes: Bool { self == .all || self == .today || self == .untagged }
}

/// A row of the sidebar. A tag row has the tags below it as children.
public final class SidebarNode {
    public let entry: SidebarEntry?
    public let title: String
    public var children: [SidebarNode] = []

    public init(entry: SidebarEntry?, title: String) {
        self.entry = entry
        self.title = title
    }

    /// The tag tree: "area/project" is a child of "area", also if "area" is no tag of its own.
    public static func tree(_ tags: [String]) -> [SidebarNode] {
        var roots: [SidebarNode] = []
        for tag in tags {
            var level = roots
            var path = ""
            var parent: SidebarNode?
            for part in tag.split(separator: "/") {
                path = path.isEmpty ? String(part) : path + "/" + part
                let node: SidebarNode
                if let n = level.first(where: { $0.title.caseInsensitiveCompare(String(part)) == .orderedSame }) {
                    node = n
                } else {
                    node = SidebarNode(entry: .tag(path), title: String(part))
                    if let parent { parent.children.append(node) } else { roots.append(node) }
                }
                parent = node
                level = node.children
            }
        }
        return roots
    }
}
