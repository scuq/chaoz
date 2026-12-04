import AppKit

/// The sidebar: a search field over the list of notes. An empty search shows the newest notes.
@MainActor
final class NoteList: NSViewController, NSTableViewDataSource, NSTableViewDelegate, NSSearchFieldDelegate {
    struct Row {
        let id: String
        let title: String
        let detail: String
        let changed: Date
    }

    var onSelect: ((String) -> Void)?
    var onSearch: ((String) -> Void)?
    private(set) var ids: [String] = []
    private var rows: [Row] = []
    private let table = NSTableView()
    private let searchField = NSSearchField()
    private var updating = false
    private let dates: RelativeDateTimeFormatter = {
        let f = RelativeDateTimeFormatter()
        f.unitsStyle = .short
        return f
    }()

    var query: String { searchField.stringValue }

    override func loadView() {
        searchField.placeholderString = "Search"
        searchField.delegate = self
        searchField.sendsSearchStringImmediately = true
        searchField.translatesAutoresizingMaskIntoConstraints = false

        let column = NSTableColumn(identifier: .init("note"))
        table.addTableColumn(column)
        table.headerView = nil
        table.style = .sourceList
        table.rowHeight = 52
        table.dataSource = self
        table.delegate = self
        table.target = self
        table.action = #selector(clicked)
        let scroll = NSScrollView()
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        scroll.translatesAutoresizingMaskIntoConstraints = false

        let v = NSView()
        v.addSubview(searchField)
        v.addSubview(scroll)
        NSLayoutConstraint.activate([
            searchField.topAnchor.constraint(equalTo: v.safeAreaLayoutGuide.topAnchor, constant: 8),
            searchField.leadingAnchor.constraint(equalTo: v.leadingAnchor, constant: 10),
            searchField.trailingAnchor.constraint(equalTo: v.trailingAnchor, constant: -10),
            scroll.topAnchor.constraint(equalTo: searchField.bottomAnchor, constant: 8),
            scroll.leadingAnchor.constraint(equalTo: v.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: v.trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: v.bottomAnchor),
        ])
        view = v
    }

    func show(_ rows: [Row], selected: String?) {
        self.rows = rows
        ids = rows.map(\.id)
        updating = true
        table.reloadData()
        if let s = selected { select(s) }
        updating = false
    }

    func select(_ id: String) {
        guard let i = ids.firstIndex(of: id) else { return }
        updating = true
        table.selectRowIndexes([i], byExtendingSelection: false)
        table.scrollRowToVisible(i)
        updating = false
    }

    func focus() { view.window?.makeFirstResponder(table) }
    func focusSearch() { view.window?.makeFirstResponder(searchField) }
    func clearSearch() { searchField.stringValue = "" }

    // MARK: Table

    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let r = rows[row]
        let cell = (tableView.makeView(withIdentifier: .init("cell"), owner: nil) as? NoteCell) ?? NoteCell()
        cell.identifier = .init("cell")
        cell.title.stringValue = r.title
        cell.detail.stringValue = r.detail.isEmpty ? dates.localizedString(for: r.changed, relativeTo: Date()) : r.detail
        return cell
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        guard !updating, table.selectedRow >= 0 else { return }
        onSelect?(ids[table.selectedRow])
    }

    @objc private func clicked() {
        if table.clickedRow >= 0 { onSelect?(ids[table.clickedRow]) }
    }

    override func keyDown(with event: NSEvent) {
        // Return in the list goes back to the text.
        if event.keyCode == 36, table.selectedRow >= 0 {
            onSelect?(ids[table.selectedRow])
            NSApp.sendAction(#selector(AppDelegate.focusEditor), to: nil, from: self)
        } else {
            super.keyDown(with: event)
        }
    }

    // MARK: Search

    func controlTextDidChange(_ obj: Notification) { onSearch?(searchField.stringValue) }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy sel: Selector) -> Bool {
        switch sel {
        case #selector(NSResponder.moveDown(_:)), #selector(NSResponder.insertNewline(_:)):
            // Down or Return in the search field opens the first result.
            if let first = ids.first {
                onSelect?(first)
                if sel == #selector(NSResponder.insertNewline(_:)) {
                    NSApp.sendAction(#selector(AppDelegate.focusEditor), to: nil, from: self)
                } else {
                    focus()
                }
            }
            return true
        case #selector(NSResponder.cancelOperation(_:)):
            searchField.stringValue = ""
            onSearch?("")
            return true
        default:
            return false
        }
    }
}

/// A row of the list: the title and one line below it.
final class NoteCell: NSTableCellView {
    let title = NSTextField(labelWithString: "")
    let detail = NSTextField(labelWithString: "")

    init() {
        super.init(frame: .zero)
        title.font = .systemFont(ofSize: 13, weight: .semibold)
        title.lineBreakMode = .byTruncatingTail
        detail.font = .systemFont(ofSize: 12)
        detail.textColor = .secondaryLabelColor
        detail.lineBreakMode = .byTruncatingTail
        let stack = NSStackView(views: [title, detail])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 2
        stack.translatesAutoresizingMaskIntoConstraints = false
        addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 6),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -6),
            stack.centerYAnchor.constraint(equalTo: centerYAnchor),
        ])
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// On a selected row of the key window, the text takes the color for the accent background.
    override var backgroundStyle: NSView.BackgroundStyle {
        didSet {
            let selected = backgroundStyle == .emphasized
            title.textColor = selected ? .alternateSelectedControlTextColor : .labelColor
            detail.textColor = selected ? .alternateSelectedControlTextColor.withAlphaComponent(0.75) : .secondaryLabelColor
        }
    }
}
