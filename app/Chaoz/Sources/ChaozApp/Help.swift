import AppKit
import ChaozCore
import ChaozShared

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
