import AppKit
import ChaozCore

/// The texts of a help request (F036), apart from the views so that a test reads them.
enum HelpText {
    /// The line of the bar over the note. Empty for no request or a canceled request: the bar hides.
    static func bar(_ r: HelpRequest?) -> String {
        guard let r else { return "" }
        let asked = "“\(r.text)”"
        let agent = r.agent.isEmpty ? "An agent" : r.agent
        switch r.state {
        case .open: return "Ask AI: \(asked). No agent took the request yet."
        case .taken: return "\(agent) works on the request \(asked)."
        case .done: return r.answer.isEmpty ? "\(agent) finished the request \(asked)." : "\(agent): \(r.answer)"
        case .canceled: return ""
        }
    }

    /// The mark in the note list. Empty if the note has no request that the user must see.
    static func mark(_ s: RequestState?) -> String {
        switch s {
        case .open: "Ask AI"
        case .taken: "AI works"
        case .done: "AI answered"
        default: ""
        }
    }

    /// The title of Edit › Undo AI Change, with the name of the agent if there is a change.
    static func undoTitle(_ agent: String?) -> String {
        guard let agent, !agent.isEmpty else { return "Undo AI Change" }
        return "Undo Change of \(agent)"
    }

    /// The title of the button that ends the request.
    static func endTitle(_ s: RequestState) -> String { s == .done ? "Dismiss" : "Cancel Request" }

    /// The versions that Show Changes opens: the versions of the agent, the newest first.
    static func changes(_ r: HelpRequest?) -> [UInt64] {
        guard let r, r.state == .done else { return [] }
        return r.versions.reversed()
    }
}

/// The bar over the text or the outline of a note with a help request: the request, its state,
/// and the answer, with Cancel Request or Dismiss, and Show Changes after an answer.
@MainActor
final class HelpBar: NSView {
    var onEnd: (() -> Void)?
    var onShowChanges: (([UInt64]) -> Void)?

    private let label = NSTextField(wrappingLabelWithString: "")
    private let end = NSButton(title: "Cancel Request", target: nil, action: nil)
    private let changes = NSButton(title: "Show Changes", target: nil, action: nil)
    private var versions: [UInt64] = []
    private var collapsed: NSLayoutConstraint!

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        layer?.backgroundColor = Noir.panel.cgColor
        label.textColor = Noir.text
        label.maximumNumberOfLines = 4
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        for b in [end, changes] {
            b.bezelStyle = .rounded
            b.controlSize = .small
            b.target = self
        }
        end.action = #selector(endRequest)
        changes.action = #selector(showChanges)
        let row = NSStackView(views: [label, changes, end])
        row.orientation = .horizontal
        row.alignment = .centerY
        row.spacing = 8
        row.edgeInsets = NSEdgeInsets(top: 8, left: 16, bottom: 8, right: 16)
        row.translatesAutoresizingMaskIntoConstraints = false
        addSubview(row)
        collapsed = heightAnchor.constraint(equalToConstant: 0)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: leadingAnchor),
            row.trailingAnchor.constraint(equalTo: trailingAnchor),
            row.topAnchor.constraint(equalTo: topAnchor),
            row.bottomAnchor.constraint(equalTo: bottomAnchor).priority(.defaultHigh),
        ])
        show(nil)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func updateLayer() {
        layer?.backgroundColor = Noir.panel.cgColor
    }

    /// Shows the request of the open note, or hides the bar.
    func show(_ r: HelpRequest?) {
        let text = HelpText.bar(r)
        isHidden = text.isEmpty
        collapsed.isActive = text.isEmpty
        guard let r, !text.isEmpty else { return }
        label.stringValue = text
        end.title = HelpText.endTitle(r.state)
        versions = HelpText.changes(r)
        changes.isHidden = versions.isEmpty
    }

    @objc private func endRequest() { onEnd?() }
    @objc private func showChanges() { onShowChanges?(versions) }
}

private extension NSLayoutConstraint {
    func priority(_ p: NSLayoutConstraint.Priority) -> NSLayoutConstraint {
        priority = p
        return self
    }
}
