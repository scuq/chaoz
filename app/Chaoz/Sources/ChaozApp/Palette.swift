import AppKit
import ChaozShared

/// The palette (Command-K): one field over the commands and the notes. Up and Down choose a
/// row, Return runs it, Escape closes the palette. The mouse is not necessary.
@MainActor
final class Palette: NSObject, NSTextFieldDelegate, NSTableViewDataSource, NSTableViewDelegate, NSWindowDelegate {
    let model: PaletteModel
    /// Opens a note at its match.
    var onOpenNote: ((PaletteModel.Note) -> Void)?
    private(set) var rows: [PaletteModel.Row] = []
    private let panel: NSPanel
    private let field = NSTextField()
    private let table = NSTableView()
    private weak var parent: NSWindow?

    init(model: PaletteModel) {
        self.model = model
        panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 620, height: 420),
                        styleMask: [.titled, .fullSizeContentView], backing: .buffered, defer: true)
        super.init()
        panel.titleVisibility = .hidden
        panel.titlebarAppearsTransparent = true
        panel.isMovable = false
        panel.isReleasedWhenClosed = false
        panel.hidesOnDeactivate = true
        panel.delegate = self

        field.placeholderString = "Find notes or commands (> for commands)"
        field.font = .systemFont(ofSize: 15)
        field.isBordered = false
        field.drawsBackground = false
        field.focusRingType = .none
        field.delegate = self
        field.translatesAutoresizingMaskIntoConstraints = false

        table.addTableColumn(NSTableColumn(identifier: .init("row")))
        table.headerView = nil
        table.rowHeight = 34
        table.style = .plain
        table.backgroundColor = .clear
        table.dataSource = self
        table.delegate = self
        table.target = self
        table.doubleAction = #selector(clicked)
        let scroll = NSScrollView()
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = false
        scroll.translatesAutoresizingMaskIntoConstraints = false

        field.textColor = Noir.text
        let effect = FillView(Noir.panel)
        effect.addSubview(field)
        effect.addSubview(scroll)
        NSLayoutConstraint.activate([
            field.topAnchor.constraint(equalTo: effect.topAnchor, constant: 8),
            field.leadingAnchor.constraint(equalTo: effect.leadingAnchor, constant: 10),
            field.trailingAnchor.constraint(equalTo: effect.trailingAnchor, constant: -10),
            scroll.topAnchor.constraint(equalTo: field.bottomAnchor, constant: 4),
            scroll.leadingAnchor.constraint(equalTo: effect.leadingAnchor, constant: 6),
            scroll.trailingAnchor.constraint(equalTo: effect.trailingAnchor, constant: -6),
            scroll.bottomAnchor.constraint(equalTo: effect.bottomAnchor, constant: -6),
        ])
        panel.contentView = effect
    }

    var isOpen: Bool { panel.isVisible }
    var window: NSWindow { panel }
    var query: String { field.stringValue }
    var selectedRow: Int { table.selectedRow }

    /// Opens the palette over the window, with an empty query.
    func open(over window: NSWindow) {
        parent = window
        let f = window.frame
        let width = min(620, f.width - 16)
        let height = min(360, f.height - 40)
        panel.setFrame(NSRect(x: f.midX - width / 2, y: f.maxY - height - 32,
                              width: width, height: height), display: false)
        field.stringValue = ""
        update()
        window.addChildWindow(panel, ordered: .above)
        panel.makeKeyAndOrderFront(nil)
        panel.makeFirstResponder(field)
    }

    func close() {
        guard panel.isVisible else { return }
        parent?.removeChildWindow(panel)
        panel.orderOut(nil)
        parent?.makeKeyAndOrderFront(nil)
    }

    /// Sets the query as if the user typed it.
    func type(_ query: String) {
        field.stringValue = query
        update()
    }

    /// The keys of the palette. True if the palette used the key.
    @discardableResult
    func key(_ sel: Selector) -> Bool {
        switch sel {
        case #selector(NSResponder.moveDown(_:)): select(table.selectedRow + 1)
        case #selector(NSResponder.moveUp(_:)): select(table.selectedRow - 1)
        case #selector(NSResponder.insertNewline(_:)): choose(table.selectedRow)
        case #selector(NSResponder.cancelOperation(_:)): close()
        default: return false
        }
        return true
    }

    private func update() {
        rows = model.rows(for: field.stringValue)
        table.reloadData()
        select(0)
    }

    private func select(_ i: Int) {
        guard !rows.isEmpty else { return }
        let r = max(0, min(i, rows.count - 1))
        table.selectRowIndexes([r], byExtendingSelection: false)
        table.scrollRowToVisible(r)
    }

    private func choose(_ i: Int) {
        guard rows.indices.contains(i) else { return }
        let row = rows[i]
        close()
        switch row {
        case .command(let c): c.run()
        case .note(let n): onOpenNote?(n)
        }
    }

    @objc private func clicked() { choose(table.clickedRow) }

    // MARK: Field, table, panel

    func controlTextDidChange(_ obj: Notification) { update() }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy sel: Selector) -> Bool { key(sel) }

    func windowDidResignKey(_ notification: Notification) { close() }

    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }

    func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? { NoirRowView() }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let cell = (tableView.makeView(withIdentifier: .init("palette"), owner: nil) as? PaletteCell) ?? PaletteCell()
        cell.identifier = .init("palette")
        switch rows[row] {
        case .command(let c):
            cell.show(title: c.title, detail: c.menu, key: c.key, symbol: "command")
        case .note(let n):
            cell.show(title: n.title, detail: n.detail, key: "", symbol: "doc.text")
        }
        return cell
    }
}

/// A row of the palette: a symbol, the title, a line below it, and the key on the right.
final class PaletteCell: NSTableCellView {
    private let symbol = NSImageView()
    private let title = NSTextField(labelWithString: "")
    private let detail = NSTextField(labelWithString: "")
    private let key = NSTextField(labelWithString: "")

    init() {
        super.init(frame: .zero)
        title.font = .systemFont(ofSize: 13, weight: .medium)
        title.lineBreakMode = .byTruncatingTail
        title.textColor = Noir.text
        detail.font = .systemFont(ofSize: 11)
        detail.textColor = Noir.secondaryText
        detail.lineBreakMode = .byTruncatingTail
        key.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        key.textColor = Noir.secondaryText
        key.setContentCompressionResistancePriority(.required, for: .horizontal)
        symbol.contentTintColor = Noir.secondaryText
        let text = NSStackView(views: [title, detail])
        text.orientation = .vertical
        text.alignment = .leading
        text.spacing = 1
        let row = NSStackView(views: [symbol, text, key])
        row.orientation = .horizontal
        row.spacing = 6
        // Fill, not the gravity areas: the text takes the free width, so the key is at the right edge.
        row.distribution = .fill
        row.translatesAutoresizingMaskIntoConstraints = false
        text.setContentHuggingPriority(.defaultLow, for: .horizontal)
        addSubview(row)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
            row.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -12),
            row.centerYAnchor.constraint(equalTo: centerYAnchor),
            symbol.widthAnchor.constraint(equalToConstant: 16),
        ])
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func show(title t: String, detail d: String, key k: String, symbol s: String) {
        title.stringValue = t
        detail.stringValue = d
        detail.isHidden = d.isEmpty
        key.stringValue = k
        symbol.image = NSImage(systemSymbolName: s, accessibilityDescription: nil)
    }
}
