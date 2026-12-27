import AppKit
import ChaozCore
import ChaozShared

/// Note › Share (F033): the owner adds a user by name with the role read or write, changes a
/// role, and removes a member. A member sees the owner and its role, and can leave the note.
@MainActor
final class ShareWindow: NSWindowController {
    /// Gets the owner and the members from the server.
    var reload: ((@escaping (Result<ShareInfo, Error>) -> Void) -> Void)?
    /// Adds a member or changes a role: the name and `read` or `write`.
    var share: ((String, String, @escaping (Error?) -> Void) -> Void)?
    var remove: ((String, @escaping (Error?) -> Void) -> Void)?
    var leave: ((@escaping (Error?) -> Void) -> Void)?

    private let stack = NSStackView()
    private let info = NSTextField(wrappingLabelWithString: "")
    private let name = NSTextField(string: "")
    private let role = NSPopUpButton()
    private(set) var current: ShareInfo?

    init(title: String) {
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 460, height: 320), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        w.title = "Share \(title)"
        w.isReleasedWhenClosed = false
        super.init(window: w)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 10
        stack.edgeInsets = NSEdgeInsets(top: 16, left: 16, bottom: 16, right: 16)
        stack.translatesAutoresizingMaskIntoConstraints = false
        info.textColor = Noir.secondaryText
        name.placeholderString = "Name of the account"
        name.widthAnchor.constraint(equalToConstant: 200).isActive = true
        role.addItems(withTitles: ["Can Read", "Can Edit"])
        guard let c = w.contentView else { return }
        c.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: c.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: c.trailingAnchor),
            stack.topAnchor.constraint(equalTo: c.topAnchor),
            stack.bottomAnchor.constraint(lessThanOrEqualTo: c.bottomAnchor),
        ])
        info.stringValue = "Getting the members from the server…"
        stack.addArrangedSubview(info)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// The role of a popup: index 0 is read, 1 is write.
    static func role(index: Int) -> String { index == 1 ? "write" : "read" }

    /// The line over the members, for the owner and for a member.
    static func summary(_ i: ShareInfo) -> String {
        switch i.role {
        case "owner": i.members.isEmpty ? "Only you have this note. Add a user of the server by name." : "You share this note."
        case "write": "\(i.owner) shares this note with you. You can edit it."
        default: "\(i.owner) shares this note with you. You can read it."
        }
    }

    func refresh() {
        reload? { [weak self] r in
            switch r {
            case .success(let i): self?.show(i)
            case .failure(let e): self?.info.stringValue = "The server did not answer: \(e.localizedDescription)"
            }
        }
    }

    func show(_ i: ShareInfo) {
        current = i
        for v in stack.arrangedSubviews where v !== info { stack.removeArrangedSubview(v); v.removeFromSuperview() }
        info.stringValue = Self.summary(i)
        if i.role != "owner" {
            stack.addArrangedSubview(button("Leave Note") { [weak self] in self?.askLeave() })
            return
        }
        for m in i.members {
            let label = NSTextField(labelWithString: m.name)
            label.widthAnchor.constraint(equalToConstant: 160).isActive = true
            let popup = NSPopUpButton()
            popup.addItems(withTitles: ["Can Read", "Can Edit"])
            popup.selectItem(at: m.role == "write" ? 1 : 0)
            let change = Action { [weak self, weak popup] in
                guard let popup else { return }
                self?.run { done in self?.share?(m.name, Self.role(index: popup.indexOfSelectedItem), done) }
            }
            popup.target = change
            popup.action = #selector(Action.fire)
            objc_setAssociatedObject(popup, &Action.key, change, .OBJC_ASSOCIATION_RETAIN)
            let row = NSStackView(views: [label, popup, button("Remove") { [weak self] in self?.run { done in self?.remove?(m.name, done) } }])
            stack.addArrangedSubview(row)
        }
        let add = NSStackView(views: [name, role, button("Share") { [weak self] in
            guard let self else { return }
            let n = self.name.stringValue.trimmingCharacters(in: .whitespaces)
            guard !n.isEmpty else { return }
            self.run { done in self.share?(n, Self.role(index: self.role.indexOfSelectedItem), done) }
            self.name.stringValue = ""
        }])
        stack.addArrangedSubview(add)
    }

    private func run(_ f: (@escaping (Error?) -> Void) -> Void) {
        f { [weak self] e in
            if let e { self?.info.stringValue = "The server refused: \(e.localizedDescription)" } else { self?.refresh() }
        }
    }

    private func askLeave() {
        let a = NSAlert()
        a.messageText = "Leave this note?"
        a.informativeText = "The note goes from this Mac. The owner keeps it."
        a.addButton(withTitle: "Leave")
        a.addButton(withTitle: "Cancel")
        guard a.runModal() == .alertFirstButtonReturn else { return }
        leave? { [weak self] e in
            if let e { self?.info.stringValue = "The server refused: \(e.localizedDescription)" } else { self?.close() }
        }
    }

    private func button(_ title: String, _ f: @escaping () -> Void) -> NSButton {
        let a = Action(f)
        let b = NSButton(title: title, target: a, action: #selector(Action.fire))
        objc_setAssociatedObject(b, &Action.key, a, .OBJC_ASSOCIATION_RETAIN)
        return b
    }
}

/// A target for a control that calls a closure.
@MainActor
final class Action: NSObject {
    nonisolated(unsafe) static var key = 0
    let f: () -> Void
    init(_ f: @escaping () -> Void) { self.f = f }
    @objc func fire() { f() }
}
