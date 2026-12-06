import AppKit

/// The mode of the keys, as the status line shows it (F026).
enum KeyMode: Equatable {
    /// Typing in the text of a note.
    case note
    /// The command mode of the outline (ADR-020): keys are commands.
    case outlineCommand
    /// Typing in the text of an outline item.
    case outlineEdit

    var label: String {
        switch self {
        case .note: "NOTE"
        case .outlineCommand: "OUTLINE · COMMAND"
        case .outlineEdit: "OUTLINE · EDIT"
        }
    }
}

/// One row under the editor: the mode on the left, the view settings on the right, as the mode
/// line of vi. The mode is dim while the keys are in the sidebar, the note list, or the search.
final class StatusLine: NSView {
    static let height: CGFloat = 22
    let mode = NSTextField(labelWithString: "")
    let settings = NSTextField(labelWithString: "")

    init() {
        super.init(frame: .zero)
        for f in [mode, settings] {
            f.font = .monospacedSystemFont(ofSize: 10.5, weight: .semibold)
            f.textColor = Noir.secondaryText
            f.translatesAutoresizingMaskIntoConstraints = false
            f.lineBreakMode = .byTruncatingTail
            addSubview(f)
        }
        settings.font = .monospacedSystemFont(ofSize: 10.5, weight: .regular)
        settings.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        NSLayoutConstraint.activate([
            heightAnchor.constraint(equalToConstant: Self.height),
            mode.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
            mode.centerYAnchor.constraint(equalTo: centerYAnchor),
            settings.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -12),
            settings.centerYAnchor.constraint(equalTo: centerYAnchor),
            settings.leadingAnchor.constraint(greaterThanOrEqualTo: mode.trailingAnchor, constant: 16),
        ])
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// The texts of the line, separate from the view for the tests.
    /// `pending` is the first letter of a command of two letters (F013), as vi shows it.
    /// `note` is a state that the user must see: a read-only note, or a sync that fails (F031).
    static func texts(mode: KeyMode, active: Bool, hidesMarkdown: Bool, hidesDone: Bool, outline: Bool, pending: String = "", note: String = "") -> (String, String) {
        var right = [hidesMarkdown ? "Markdown hidden" : "Markdown shown"]
        if !note.isEmpty { right.insert(note, at: 0) }
        if outline && hidesDone { right.append("Done hidden") }
        return ("-- \(mode.label) --" + (pending.isEmpty ? "" : "  " + pending), right.joined(separator: "  ·  "))
    }

    func show(mode m: KeyMode, active: Bool, hidesMarkdown: Bool, hidesDone: Bool, outline: Bool, pending: String = "", note: String = "") {
        let (l, r) = Self.texts(mode: m, active: active, hidesMarkdown: hidesMarkdown, hidesDone: hidesDone, outline: outline, pending: pending, note: note)
        if mode.stringValue != l { mode.stringValue = l }
        if settings.stringValue != r { settings.stringValue = r }
        mode.textColor = active ? Noir.text : Noir.secondaryText
    }

    override func draw(_ dirtyRect: NSRect) {
        Noir.panel.setFill()
        bounds.fill()
        // A line over the status line, in the gray of a selected row: no new color (ADR-018).
        Noir.selectedRow.setFill()
        NSRect(x: 0, y: bounds.maxY - 1, width: bounds.width, height: 1).fill()
    }
}
