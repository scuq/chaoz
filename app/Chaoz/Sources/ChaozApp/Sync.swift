import AppKit
import ChaozCore
import ChaozShared

/// The Mac for the sync: its name, the browser, and the wake from sleep.
extension SyncPlatform {
    static var mac: SyncPlatform {
        SyncPlatform(device: "chaoz on \(Host.current().localizedName ?? "a Mac")", here: "this Mac",
                     openURL: { NSWorkspace.shared.open($0) },
                     wake: (NSWorkspace.shared.notificationCenter, NSWorkspace.didWakeNotification))
    }
}

/// The row Account of the settings: the server address and Sign In, or the account and Sign Out.
@MainActor
final class AccountRow: NSStackView {
    private let sync: SyncController
    private let server = NSTextField(string: "")
    private let button = NSButton(title: "Sign In", target: nil, action: nil)
    private let info = NSTextField(labelWithString: "")

    init(sync: SyncController) {
        self.sync = sync
        super.init(frame: .zero)
        orientation = .vertical
        alignment = .leading
        spacing = 4
        server.placeholderString = "notes.cyberdyne.example"
        server.stringValue = UserDefaults.standard.string(forKey: "syncServer") ?? ""
        server.widthAnchor.constraint(equalToConstant: 300).isActive = true
        info.textColor = .secondaryLabelColor
        info.font = .systemFont(ofSize: 11)
        info.lineBreakMode = .byTruncatingMiddle
        button.target = self
        button.action = #selector(press)
        addArrangedSubview(server)
        addArrangedSubview(info)
        addArrangedSubview(button)
        refresh()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func refresh() {
        server.isHidden = sync.signedIn
        info.stringValue = sync.signedIn ? ["Signed in as \(sync.account)", sync.usageText].filter { !$0.isEmpty }.joined(separator: " · ") : info.stringValue
        button.title = sync.signedIn ? "Sign Out…" : "Sign In"
        button.isEnabled = true
    }

    @objc private func press() {
        if sync.signedIn { askSignOut() } else { signIn() }
    }

    private func signIn() {
        let address = server.stringValue.trimmingCharacters(in: .whitespaces)
        guard !address.isEmpty else { info.stringValue = "Type the address of the server."; return }
        UserDefaults.standard.set(address, forKey: "syncServer")
        button.isEnabled = false
        info.stringValue = "Sign in and approve this Mac in the browser."
        sync.signIn(server: address) { [weak self] error in
            guard let self else { return }
            if let error { self.info.stringValue = error }
            self.refresh()
        }
    }

    private func askSignOut() {
        let a = NSAlert()
        a.messageText = "Sign out from the server?"
        a.informativeText = "The notes on this Mac can stay, or go. The notes on the server stay."
        a.addButton(withTitle: "Keep Notes")
        a.addButton(withTitle: "Remove Notes")
        a.addButton(withTitle: "Cancel")
        let answer = a.runModal()
        guard answer != .alertThirdButtonReturn else { return }
        button.isEnabled = false
        sync.signOut(removeNotes: answer == .alertSecondButtonReturn) { [weak self] in
            self?.info.stringValue = "Signed out."
            self?.refresh()
        }
    }
}
