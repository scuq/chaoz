import AppKit
import ChaozCore

/// The texts of the history window, apart from the views for the tests (F034).
@MainActor
enum HistoryText {
    /// The first line of a row: the time and the author, with a mark for an agent.
    static func title(_ v: VersionEntry, calendar: Calendar = .current, now: Date = Date()) -> String {
        let at = Date(timeIntervalSince1970: Double(v.atMs) / 1000)
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = calendar.timeZone
        f.dateFormat = calendar.isDate(at, inSameDayAs: now) ? "HH:mm" : "yyyy-MM-dd HH:mm"
        let who = v.author.isEmpty ? "before the history" : v.author
        return "\(f.string(from: at))  ·  \(who)\(v.agent ? " (agent)" : "")"
    }

    /// A version as Markdown, or compared with the current note: each added line with "+ ", each
    /// removed line with "− " and struck through. Gray marks the lines that stay, so that the
    /// change stands out with no new color (ADR-018).
    static func body(version: String, current: String?, font: NSFont) -> NSAttributedString {
        guard let current else {
            return NSAttributedString(string: version, attributes: [.font: font, .foregroundColor: Noir.text])
        }
        let out = NSMutableAttributedString()
        for line in diffLines(old: version, new: current) {
            var a: [NSAttributedString.Key: Any] = [.font: font]
            let prefix: String
            switch line.kind {
            case .same:
                prefix = "  "
                a[.foregroundColor] = Noir.secondaryText
            case .added:
                prefix = "+ "
                a[.foregroundColor] = Noir.text
                a[.backgroundColor] = Noir.selectedRow
            case .removed:
                prefix = "− "
                a[.foregroundColor] = Noir.bloodRed
                a[.strikethroughStyle] = NSUnderlineStyle.single.rawValue
            }
            out.append(NSAttributedString(string: prefix + line.text + "\n", attributes: a))
        }
        return out
    }
}

/// Note › History: the versions of the note on the server, with the author, the time, and a
/// summary. The user reads a version, compares it with the current note, and restores it.
@MainActor
final class HistoryWindow: NSWindowController, NSTableViewDelegate, NSTableViewDataSource {
    /// Gets the content of a version off the main thread, then calls back on it.
    var load: ((UInt64, @escaping (NoteVersion?) -> Void) -> Void)?
    /// Restores a version. Only for a note that the user can write.
    var restore: ((NoteVersion) -> Void)?
    /// The current note as Markdown, for the comparison.
    var current: (() -> String)?

    private(set) var entries: [VersionEntry] = []
    private let table = NSTableView()
    private let text = NSTextView()
    private let compare = NSButton(checkboxWithTitle: "Compare with the Current Note", target: nil, action: nil)
    private let restoreButton = NSButton(title: "Restore This Version", target: nil, action: nil)
    private let info = NSTextField(labelWithString: "")
    private var shown: NoteVersion?
    private let canRestore: Bool

    init(title: String, canRestore: Bool) {
        self.canRestore = canRestore
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 860, height: 540), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
        w.title = "History of \(title)"
        w.isReleasedWhenClosed = false
        w.minSize = NSSize(width: 600, height: 320)
        super.init(window: w)
        build(in: w)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    private func build(in w: NSWindow) {
        let column = NSTableColumn(identifier: .init("v"))
        table.addTableColumn(column)
        table.headerView = nil
        table.rowHeight = 40
        table.delegate = self
        table.dataSource = self
        let list = NSScrollView()
        list.documentView = table
        list.hasVerticalScroller = true
        text.isEditable = false
        text.textContainerInset = NSSize(width: 12, height: 12)
        text.backgroundColor = Noir.background
        let body = NSScrollView()
        body.documentView = text
        body.hasVerticalScroller = true
        text.autoresizingMask = [.width]
        text.isVerticallyResizable = true
        text.textContainer?.widthTracksTextView = true
        compare.target = self
        compare.action = #selector(showSelected)
        restoreButton.target = self
        restoreButton.action = #selector(restoreSelected)
        restoreButton.isEnabled = false
        info.textColor = Noir.secondaryText
        info.lineBreakMode = .byTruncatingTail
        let bar = NSStackView(views: [compare, info, restoreButton])
        bar.setHuggingPriority(.defaultLow, for: .horizontal)
        info.setContentHuggingPriority(.defaultLow, for: .horizontal)
        for v in [list, body, bar] {
            v.translatesAutoresizingMaskIntoConstraints = false
            w.contentView?.addSubview(v)
        }
        guard let c = w.contentView else { return }
        NSLayoutConstraint.activate([
            list.leadingAnchor.constraint(equalTo: c.leadingAnchor),
            list.topAnchor.constraint(equalTo: c.topAnchor),
            list.bottomAnchor.constraint(equalTo: bar.topAnchor, constant: -8),
            list.widthAnchor.constraint(equalToConstant: 300),
            body.leadingAnchor.constraint(equalTo: list.trailingAnchor),
            body.trailingAnchor.constraint(equalTo: c.trailingAnchor),
            body.topAnchor.constraint(equalTo: c.topAnchor),
            body.bottomAnchor.constraint(equalTo: list.bottomAnchor),
            bar.leadingAnchor.constraint(equalTo: c.leadingAnchor, constant: 12),
            bar.trailingAnchor.constraint(equalTo: c.trailingAnchor, constant: -12),
            bar.bottomAnchor.constraint(equalTo: c.bottomAnchor, constant: -10),
        ])
        info.stringValue = "Getting the versions from the server…"
    }

    /// The version to select when the list comes, for Show Changes of a help request (F036).
    var preselect: UInt64?

    /// Shows the versions, the newest first, and selects `preselect` or the newest.
    func show(_ list: [VersionEntry]) {
        entries = list
        table.reloadData()
        info.stringValue = list.isEmpty ? "The server has no version of this note yet." : ""
        guard !list.isEmpty else { return }
        let row = preselect.flatMap { seq in list.firstIndex { $0.seq == seq } } ?? 0
        table.selectRowIndexes([row], byExtendingSelection: false)
        table.scrollRowToVisible(row)
    }

    func fail(_ message: String) { info.stringValue = message }

    func numberOfRows(in tableView: NSTableView) -> Int { entries.count }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let v = entries[row]
        let top = NSTextField(labelWithString: HistoryText.title(v))
        top.font = .systemFont(ofSize: 12, weight: .semibold)
        let bottom = NSTextField(labelWithString: v.summary)
        bottom.font = .systemFont(ofSize: 11)
        bottom.textColor = Noir.secondaryText
        for f in [top, bottom] { f.lineBreakMode = .byTruncatingTail }
        let s = NSStackView(views: [top, bottom])
        s.orientation = .vertical
        s.alignment = .leading
        s.spacing = 2
        s.edgeInsets = NSEdgeInsets(top: 4, left: 8, bottom: 4, right: 8)
        return s
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        shown = nil
        restoreButton.isEnabled = false
        let row = table.selectedRow
        guard row >= 0, row < entries.count, let load else { return }
        let seq = entries[row].seq
        load(seq) { [weak self] version in
            guard let self, self.table.selectedRow == row else { return }
            self.shown = version
            if version == nil { self.info.stringValue = "The server did not give this version." }
            self.restoreButton.isEnabled = self.canRestore && version != nil
            self.showSelected()
        }
    }

    @objc private func showSelected() {
        guard let shown else { return }
        let font = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)
        let now = compare.state == .on ? current?() : nil
        text.textStorage?.setAttributedString(HistoryText.body(version: shown.markdown(), current: now, font: font))
        if !canRestore { info.stringValue = "Read-only: you cannot restore a version of this note." }
    }

    @objc private func restoreSelected() {
        guard let shown, canRestore else { return }
        restore?(shown)
        info.stringValue = "Restored. Edit › Undo takes it back."
        showSelected()
    }
}
