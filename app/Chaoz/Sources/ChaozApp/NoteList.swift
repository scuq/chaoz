import AppKit
import ChaozCore

/// The sidebar: a search field over the list of notes. An empty search shows the newest notes.
@MainActor
final class NoteList: NSViewController, NSTableViewDataSource, NSTableViewDelegate, NSSearchFieldDelegate, NSMenuDelegate {
    struct Row {
        let id: String
        let title: String
        /// The text after the title without Markdown marks, or the snippet of a search match.
        let detail: String
        let changed: Date
        /// The hashes of up to three images of the note (F032).
        var images: [String] = []
        /// The owner and the role of a shared note, for example "alice · read-only" (F033).
        var shared: String = ""
        /// The state of a help request, for example "Ask AI" (F036).
        var request: String = ""
    }

    /// The text of a shared note in the list and in the status line (F033).
    static func sharedText(_ m: ShareMark?) -> String {
        guard let m else { return "" }
        switch m.role {
        case .owner: return m.members == 1 ? "Shared with 1 user" : "Shared with \(m.members) users"
        case .read: return "\(m.owner) · read-only"
        case .write: return "\(m.owner) · can edit"
        }
    }

    /// The small image of an attachment, by its hash.
    var thumbnail: ((String) -> NSImage?)?
    var onSelect: ((String) -> Void)?
    var onSearch: ((String) -> Void)?
    private(set) var ids: [String] = []
    private var rows: [Row] = []
    private let table = NSTableView()
    private let searchField = NSSearchField()
    private var updating = false
    private let time = NoteList.formatter("jmm")
    private let day = NoteList.formatter("dMMM")
    private let dayAndYear = NoteList.formatter("dMMMyyyy")

    private static func formatter(_ template: String) -> DateFormatter {
        let f = DateFormatter()
        f.setLocalizedDateFormatFromTemplate(template)
        return f
    }

    /// The time for a change of today, the day for this year, else the day and the year.
    func dateText(_ d: Date, now: Date = Date()) -> String {
        let cal = Calendar.current
        if cal.isDate(d, inSameDayAs: now) { return time.string(from: d) }
        if cal.isDate(d, equalTo: now, toGranularity: .year) { return day.string(from: d) }
        return dayAndYear.string(from: d)
    }

    var query: String { searchField.stringValue }

    override func loadView() {
        searchField.placeholderString = "Search notes"
        searchField.delegate = self
        searchField.sendsSearchStringImmediately = true
        searchField.translatesAutoresizingMaskIntoConstraints = false

        let column = NSTableColumn(identifier: .init("note"))
        table.addTableColumn(column)
        table.headerView = nil
        table.style = .plain
        table.backgroundColor = .clear
        table.intercellSpacing = .zero
        table.rowHeight = NoteCell.height
        table.dataSource = self
        table.delegate = self
        table.target = self
        table.action = #selector(clicked)
        table.menu = contextMenu()
        let scroll = NSScrollView()
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.drawsBackground = false
        scroll.translatesAutoresizingMaskIntoConstraints = false

        // The sidebar color over the vibrancy of the sidebar (ADR-018).
        let v = FillView(Noir.sidebar)
        v.addSubview(searchField)
        v.addSubview(scroll)
        NSLayoutConstraint.activate([
            searchField.topAnchor.constraint(equalTo: v.safeAreaLayoutGuide.topAnchor, constant: 4),
            searchField.leadingAnchor.constraint(equalTo: v.leadingAnchor, constant: 6),
            searchField.trailingAnchor.constraint(equalTo: v.trailingAnchor, constant: -6),
            scroll.topAnchor.constraint(equalTo: searchField.bottomAnchor, constant: 6),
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

    func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
        let v = NoirRowView()
        v.separator = true
        return v
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let r = rows[row]
        let cell = (tableView.makeView(withIdentifier: .init("cell"), owner: nil) as? NoteCell) ?? NoteCell()
        cell.identifier = .init("cell")
        cell.title.stringValue = r.title
        cell.detail.stringValue = r.detail
        cell.detail.isHidden = r.detail.isEmpty
        cell.date.stringValue = ([dateText(r.changed), r.shared, r.request].filter { !$0.isEmpty }).joined(separator: "  ·  ")
        cell.show(images: r.images.compactMap { thumbnail?($0) })
        return cell
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        guard !updating, table.selectedRow >= 0 else { return }
        onSelect?(ids[table.selectedRow])
    }

    /// The menu of a right click on a note (F080). The click opens the note first, so that the
    /// commands of the app, which act on the open note, act on it.
    private func contextMenu() -> NSMenu {
        let m = NSMenu()
        m.delegate = self
        let items: [(String, Selector)] = [
            ("Pin Note", #selector(AppDelegate.togglePinned(_:))),
            ("Archive Note", #selector(AppDelegate.toggleArchived(_:))),
            ("-", #selector(AppDelegate.togglePinned(_:))),
            ("Share…", #selector(AppDelegate.shareNote(_:))),
            ("Export as Markdown…", #selector(AppDelegate.exportMarkdown(_:))),
            ("Export as OPML…", #selector(AppDelegate.exportOPML(_:))),
            ("Export as PDF…", #selector(AppDelegate.exportPDF(_:))),
            ("-", #selector(AppDelegate.togglePinned(_:))),
            ("Move Note to Trash", #selector(AppDelegate.deleteNote(_:))),
            ("Put Back", #selector(AppDelegate.putBack(_:))),
        ]
        for (title, action) in items {
            m.addItem(title == "-" ? .separator() : NSMenuItem(title: title, action: action, keyEquivalent: ""))
        }
        return m
    }

    /// The titles of the menu of a note, "-" for a line.
    var contextMenuTitles: [String] { table.menu?.items.map { $0.isSeparatorItem ? "-" : $0.title } ?? [] }

    func menuNeedsUpdate(_ menu: NSMenu) {
        let row = table.clickedRow
        guard row >= 0, row < ids.count else { return }
        if table.selectedRow != row {
            updating = true
            table.selectRowIndexes([row], byExtendingSelection: false)
            updating = false
            onSelect?(ids[row])
        }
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

/// A row of the list: the title in bold, two lines of the text, and the date of the change.
final class NoteCell: NSTableCellView {
    static let height: CGFloat = 92
    let title = NSTextField(labelWithString: "")
    let detail = NSTextField(wrappingLabelWithString: "")
    let date = NSTextField(labelWithString: "")
    /// Up to three images of the note, at the bottom right.
    let images = NSStackView()

    func show(images list: [NSImage]) {
        images.arrangedSubviews.forEach { $0.removeFromSuperview() }
        for image in list.prefix(3) {
            let v = NSImageView(image: image)
            v.imageScaling = .scaleProportionallyUpOrDown
            v.wantsLayer = true
            v.layer?.cornerRadius = 3
            v.layer?.masksToBounds = true
            v.widthAnchor.constraint(equalToConstant: 26).isActive = true
            v.heightAnchor.constraint(equalToConstant: 26).isActive = true
            images.addArrangedSubview(v)
        }
        images.isHidden = list.isEmpty
    }

    init() {
        super.init(frame: .zero)
        title.font = .systemFont(ofSize: 13, weight: .semibold)
        title.textColor = Noir.text
        title.lineBreakMode = .byTruncatingTail
        detail.font = .systemFont(ofSize: 12)
        detail.textColor = Noir.secondaryText
        detail.maximumNumberOfLines = 2
        // Word wrap, not tail truncation: truncation makes the label one line.
        detail.lineBreakMode = .byWordWrapping
        detail.cell?.truncatesLastVisibleLine = true
        detail.isSelectable = false
        date.font = .systemFont(ofSize: 11)
        date.textColor = Noir.secondaryText
        for v in [title, detail, date] {
            v.translatesAutoresizingMaskIntoConstraints = false
            v.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
            addSubview(v)
        }
        images.spacing = 4
        images.translatesAutoresizingMaskIntoConstraints = false
        addSubview(images)
        NSLayoutConstraint.activate([
            images.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -12),
            images.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -5),
            title.topAnchor.constraint(equalTo: topAnchor, constant: 10),
            detail.topAnchor.constraint(equalTo: title.bottomAnchor, constant: 2),
            date.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -9),
        ] + [title, detail, date].flatMap { v in [
            v.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 18),
            v.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -12),
        ] })
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// A wrapping label needs its width to give two lines.
    override func layout() {
        let w = max(0, bounds.width - 30)
        if detail.preferredMaxLayoutWidth != w { detail.preferredMaxLayoutWidth = w }
        super.layout()
    }
}
