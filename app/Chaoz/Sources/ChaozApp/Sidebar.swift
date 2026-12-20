import AppKit
import ChaozCore

/// An entry of the sidebar: a fixed filter or a tag (F024).
enum SidebarEntry: Hashable {
    case all, untagged, todo, aiTodo, today, pinned, shared, archive, aiMemory, trash
    case tag(String)

    static let fixed: [SidebarEntry] = [.all, .untagged, .todo, .aiTodo, .today, .pinned, .shared, .archive, .aiMemory, .trash]

    var title: String {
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
        case .trash: "Trash"
        case .tag(let t): String(t.split(separator: "/").last ?? Substring(t))
        }
    }

    var symbol: String {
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
        case .trash: "trash"
        case .tag: "number"
        }
    }

    /// The filter of the core; Today starts at the last midnight.
    func filter(now: Date = Date()) -> NoteFilter {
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
        case .trash: .trash
        case .tag(let t): .tag(tag: t)
        }
    }

    /// True if a new note shows in this filter.
    var showsNewNotes: Bool { self == .all || self == .today || self == .untagged }
}

/// A row of the sidebar. A tag row has the tags below it as children.
final class SidebarNode {
    let entry: SidebarEntry?
    let title: String
    var children: [SidebarNode] = []

    init(entry: SidebarEntry?, title: String) {
        self.entry = entry
        self.title = title
    }

    /// The tag tree: "area/project" is a child of "area", also if "area" is no tag of its own.
    static func tree(_ tags: [String]) -> [SidebarNode] {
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

/// The sidebar: the fixed filters, then the tags of the notes as a tree. A click filters the
/// note list (F024).
@MainActor
final class Sidebar: NSViewController, NSOutlineViewDataSource, NSOutlineViewDelegate {
    var onSelect: ((SidebarEntry) -> Void)?
    private(set) var selected: SidebarEntry = .all
    private let outline = NSOutlineView()
    private let fixed = SidebarEntry.fixed.map { SidebarNode(entry: $0, title: $0.title) }
    private let tagsHeader = SidebarNode(entry: nil, title: "Tags")
    private var tags: [String] = []
    private var updating = false

    override func loadView() {
        let column = NSTableColumn(identifier: .init("entry"))
        outline.addTableColumn(column)
        outline.outlineTableColumn = column
        outline.headerView = nil
        outline.style = .sourceList
        outline.backgroundColor = .clear
        outline.rowHeight = 28
        outline.indentationPerLevel = 14
        outline.floatsGroupRows = false
        outline.dataSource = self
        outline.delegate = self
        let scroll = NSScrollView()
        scroll.documentView = outline
        scroll.hasVerticalScroller = true
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.drawsBackground = false
        scroll.translatesAutoresizingMaskIntoConstraints = false
        let v = FillView(Noir.sidebar)
        v.addSubview(scroll)
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: v.safeAreaLayoutGuide.topAnchor, constant: 6),
            scroll.leadingAnchor.constraint(equalTo: v.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: v.trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: v.bottomAnchor),
        ])
        view = v
        outline.reloadData()
        outline.expandItem(tagsHeader)
        select(.all)
    }

    /// Shows the tags; the selection and the open branches stay.
    func showTags(_ tags: [String]) {
        guard tags != self.tags else { return }
        self.tags = tags
        let open = expandedTags()
        tagsHeader.children = SidebarNode.tree(tags)
        updating = true
        outline.reloadItem(tagsHeader, reloadChildren: true)
        outline.expandItem(tagsHeader)
        expand(tagsHeader.children, open)
        updating = false
        if case .tag(let t) = selected, !tags.contains(where: { $0.caseInsensitiveCompare(t) == .orderedSame || $0.lowercased().hasPrefix(t.lowercased() + "/") }) {
            select(.all)
            onSelect?(.all)
        } else {
            select(selected)
        }
    }

    func select(_ entry: SidebarEntry) {
        selected = entry
        guard let node = find(entry, in: fixed + [tagsHeader]) else { return }
        let row = outline.row(forItem: node)
        guard row >= 0 else { return }
        updating = true
        outline.selectRowIndexes([row], byExtendingSelection: false)
        updating = false
    }

    private func find(_ entry: SidebarEntry, in nodes: [SidebarNode]) -> SidebarNode? {
        for n in nodes {
            if n.entry == entry { return n }
            if let c = find(entry, in: n.children) { return c }
        }
        return nil
    }

    private func expandedTags() -> Set<SidebarEntry> {
        var out = Set<SidebarEntry>()
        func walk(_ nodes: [SidebarNode]) {
            for n in nodes where outline.isItemExpanded(n) {
                if let e = n.entry { out.insert(e) }
                walk(n.children)
            }
        }
        walk(tagsHeader.children)
        return out
    }

    private func expand(_ nodes: [SidebarNode], _ open: Set<SidebarEntry>) {
        for n in nodes where n.entry.map(open.contains) == true {
            outline.expandItem(n)
            expand(n.children, open)
        }
    }

    // MARK: Outline

    func outlineView(_ outlineView: NSOutlineView, numberOfChildrenOfItem item: Any?) -> Int {
        guard let n = item as? SidebarNode else { return fixed.count + 1 }
        return n.children.count
    }

    func outlineView(_ outlineView: NSOutlineView, child index: Int, ofItem item: Any?) -> Any {
        guard let n = item as? SidebarNode else { return index < fixed.count ? fixed[index] : tagsHeader }
        return n.children[index]
    }

    func outlineView(_ outlineView: NSOutlineView, isItemExpandable item: Any) -> Bool {
        !((item as? SidebarNode)?.children.isEmpty ?? true)
    }

    func outlineView(_ outlineView: NSOutlineView, isGroupItem item: Any) -> Bool {
        (item as? SidebarNode) === tagsHeader
    }

    func outlineView(_ outlineView: NSOutlineView, shouldSelectItem item: Any) -> Bool {
        (item as? SidebarNode)?.entry != nil
    }

    func outlineView(_ outlineView: NSOutlineView, rowViewForItem item: Any) -> NSTableRowView? { NoirRowView() }

    func outlineView(_ outlineView: NSOutlineView, viewFor tableColumn: NSTableColumn?, item: Any) -> NSView? {
        guard let n = item as? SidebarNode else { return nil }
        let cell = NSTableCellView()
        let text = NSTextField(labelWithString: n.title)
        text.lineBreakMode = .byTruncatingTail
        text.translatesAutoresizingMaskIntoConstraints = false
        cell.addSubview(text)
        cell.textField = text
        if let e = n.entry {
            text.font = .systemFont(ofSize: 13)
            text.textColor = Noir.text
            let image = NSImageView(image: NSImage(systemSymbolName: e.symbol, accessibilityDescription: nil) ?? NSImage())
            image.contentTintColor = Noir.secondaryText
            image.translatesAutoresizingMaskIntoConstraints = false
            cell.addSubview(image)
            cell.imageView = image
            NSLayoutConstraint.activate([
                image.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 4),
                image.centerYAnchor.constraint(equalTo: cell.centerYAnchor),
                image.widthAnchor.constraint(equalToConstant: 16),
                text.leadingAnchor.constraint(equalTo: image.trailingAnchor, constant: 8),
            ])
        } else {
            text.font = .systemFont(ofSize: 11, weight: .semibold)
            text.textColor = Noir.secondaryText
            text.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 4).isActive = true
        }
        NSLayoutConstraint.activate([
            text.trailingAnchor.constraint(lessThanOrEqualTo: cell.trailingAnchor, constant: -4),
            text.centerYAnchor.constraint(equalTo: cell.centerYAnchor),
        ])
        return cell
    }

    func outlineViewSelectionDidChange(_ notification: Notification) {
        guard !updating, let n = outline.item(atRow: outline.selectedRow) as? SidebarNode, let e = n.entry else { return }
        selected = e
        onSelect?(e)
    }
}
