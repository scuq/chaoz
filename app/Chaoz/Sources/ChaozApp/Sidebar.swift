import AppKit
import ChaozCore
import ChaozShared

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
