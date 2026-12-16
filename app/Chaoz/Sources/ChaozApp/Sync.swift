import AppKit
import ChaozCore

/// What the sync needs from the app.
@MainActor
protocol SyncHost: AnyObject {
    var syncStore: ChaozStore? { get }
    /// Saves the open edits and waits for the saves, so that a merge sees each edit.
    func flushEdits()
    /// The notes that changed by the sync, or that the server refused.
    func syncApplied(changed: [String])
    /// The text of the sync in the status line changed.
    func syncStatusChanged()
    /// Attachments arrived from the server: the images can show now.
    func attachmentsArrived()
    /// An AI agent changed a note just now (F103): the status line can say so.
    func agentEditing(note: String)
}

/// The sync with the server in the background (F031, principle 8). The network work runs on a
/// queue of its own. Only the merge of the changes runs on the main thread, after the open edits
/// are saved, because the editor saves its edits as splices of the text that it shows.
@MainActor
final class SyncController {
    /// The status line shows a problem of the sync only after this time, so that a short loss
    /// of the network does not show.
    static let quietSeconds: TimeInterval = 30
    /// The time from the last edit to the sync.
    static let afterEdit: TimeInterval = 2

    weak var host: SyncHost?
    private(set) var client: SyncClient?
    private let work = DispatchQueue(label: "chaoz.sync")
    private var running = false
    private var again = false
    private var pending: DispatchWorkItem?
    private var problemSince: Date?
    private var problem: String?
    private var mustSignIn = false
    /// True if the storage of the account or of the server is full (F042): changes wait.
    private var full = false
    /// The storage of the account on the server, from the last sync.
    private(set) var usage: SyncUsage?
    private var generation = 0
    private var timer: Timer?
    private var wake: NSObjectProtocol?
    /// The calls of Sync Now that wait for the end of a sync (F103).
    private var waiting: [() -> Void] = []
    /// The time of the last sync with no error.
    private(set) var lastSync: Date?
    /// The AI agents that changed notes just now: the note, the name of the agent, the time.
    private var editing: [String: (by: String, at: Date)] = [:]
    /// The status line says "NAME is editing" this long after the last change of an agent.
    static let editingSeconds: TimeInterval = 10

    /// "Claude is editing…" while an agent changes the note, else nil.
    func editingText(note: String) -> String? {
        guard let e = editing[note], Date().timeIntervalSince(e.at) < Self.editingSeconds else { return nil }
        return "\(e.by) is editing…"
    }

    var signedIn: Bool { client != nil }
    /// The name of the account, or empty with no sign-in.
    var user: String { client?.user() ?? "" }
    var account: String { client.map { "\($0.user()) at \($0.server())" } ?? "" }

    /// The text for the status line: empty while the sync works or the problem is new. A full
    /// storage shows at once, and a storage that is nearly full shows as a warning.
    var statusText: String {
        if let problem, let since = problemSince, mustSignIn || full || Date().timeIntervalSince(since) >= Self.quietSeconds {
            return problem
        }
        if let usage, usage.near {
            return "Storage on the server nearly full: \(Self.size(usage.room)) free"
        }
        return ""
    }

    /// The storage of the account as text, for the settings.
    var usageText: String {
        guard let usage else { return "" }
        return "Storage on the server: \(Self.size(usage.used)) of \(Self.size(usage.limit))"
    }

    static func size(_ bytes: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(clamping: bytes), countStyle: .binary)
    }

    /// Opens the sign-in in the keychain, if there is one, and starts the sync.
    func start() {
        work.async {
            let c = (try? syncRestore()) ?? nil
            DispatchQueue.main.async { if let c { self.connected(c) } }
        }
    }

    private func connected(_ c: SyncClient) {
        client = c
        mustSignIn = false
        problem = nil
        problemSince = nil
        syncNow()
        listen()
        timer?.invalidate()
        // A change that the live channel did not tell comes at the latest after five minutes.
        timer = Timer.scheduledTimer(withTimeInterval: 300, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.syncNow() }
        }
        // After a sleep the connection of the live channel can be gone: sync at once.
        if wake == nil {
            wake = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.syncNow() }
            }
        }
        host?.syncStatusChanged()
    }

    /// A local edit: one sync after a pause of the edits.
    func changed() {
        guard client != nil else { return }
        pending?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.syncNow() }
        pending = w
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.afterEdit, execute: w)
    }

    /// Syncs now. `done` runs after the sync ends, also when it fails.
    func syncNow(done: (() -> Void)? = nil) {
        guard let client, let store = host?.syncStore else { done?(); return }
        if let done { waiting.append(done) }
        if running {
            again = true
            return
        }
        running = true
        host?.flushEdits()
        work.async {
            let result = Result { () -> (SyncReport, SyncFetched) in
                let report = try client.push(store: store)
                return (report, try client.fetch(store: store))
            }
            DispatchQueue.main.async { self.finish(client, store, result) }
        }
    }

    private func finish(_ client: SyncClient, _ store: ChaozStore, _ result: Result<(SyncReport, SyncFetched), Error>) {
        running = false
        guard client === self.client else { return }
        switch result {
        case .success(let (report, fetched)):
            host?.flushEdits()
            do {
                usage = fetched.usage() ?? report.usage ?? usage
                full = report.full
                let changed = try client.apply(store: store, fetched: fetched)
                if !changed.isEmpty || !report.refused.isEmpty { host?.syncApplied(changed: changed + report.refused) }
                if !changed.isEmpty {
                    work.async {
                        let got = (try? client.getAttachments(store: store, notes: changed)) ?? 0
                        if got > 0 { DispatchQueue.main.async { self.host?.attachmentsArrived() } }
                    }
                }
                if report.full {
                    fail("The storage on the server is full. The changes stay on this Mac.")
                } else if let w = report.waiting.first {
                    fail("Sync waits: \(w)")
                } else {
                    problem = nil
                    problemSince = nil
                }
                lastSync = Date()
            } catch {
                fail("Sync failed: \(error.localizedDescription)")
            }
        case .failure(ChaozError.SignIn):
            mustSignIn = true
            fail("Sync: sign in again in Settings")
        case .failure:
            fail("Sync waits for the server")
        }
        host?.syncStatusChanged()
        if again {
            again = false
            syncNow()
        } else {
            let w = waiting
            waiting = []
            w.forEach { $0() }
        }
    }

    private func fail(_ text: String) {
        if problemSince == nil { problemSince = Date() }
        problem = text
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.quietSeconds + 0.5) { [weak self] in self?.host?.syncStatusChanged() }
    }

    /// Gets the attachments of a note that this Mac does not have, of any size, when the user
    /// opens the note (F032).
    func fetchMissingAttachments(of note: String) {
        guard let client, let store = host?.syncStore else { return }
        let missing = ((try? store.attachmentsOf(note: note)) ?? []).filter { store.attachmentPath(hash: $0) == nil }
        guard !missing.isEmpty else { return }
        work.async {
            var got = false
            for hash in missing { got = ((try? client.fetchAttachment(store: store, note: note, hash: hash)) ?? false) || got }
            if got { DispatchQueue.main.async { self.host?.attachmentsArrived() } }
        }
    }

    // MARK: Shares (F033)

    /// Runs a call of the client off the main thread and gives its result on the main thread.
    func call<T>(_ f: @escaping (SyncClient) throws -> T, done: @escaping (Result<T, Error>) -> Void) {
        guard let client else { return done(.failure(ChaozError.SignIn(message: "not signed in"))) }
        work.async {
            let r = Result { try f(client) }
            DispatchQueue.main.async { done(r) }
        }
    }

    /// Sends the edits of this Mac, so that the server has the note, then gets its owner and members.
    func shareInfo(of note: String, done: @escaping (Result<ShareInfo, Error>) -> Void) {
        guard let store = host?.syncStore else { return }
        host?.flushEdits()
        call({ c in
            _ = try c.push(store: store)
            return try c.shareInfo(note: note)
        }, done: done)
    }

    func share(_ note: String, with user: String, role: String, done: @escaping (Error?) -> Void) {
        call({ try $0.share(note: note, user: user, role: role) }) { r in
            done(r.failure)
            self.syncNow()
        }
    }

    func unshare(_ note: String, user: String, done: @escaping (Error?) -> Void) {
        call({ try $0.unshare(note: note, user: user) }) { r in
            done(r.failure)
            self.syncNow()
        }
    }

    func leave(_ note: String, done: @escaping (Error?) -> Void) {
        guard let store = host?.syncStore else { return }
        call({ try $0.leave(store: store, note: note) }) { r in
            done(r.failure)
            self.host?.syncApplied(changed: [])
        }
    }

    // MARK: History (F034)

    /// The versions of a note on the server, the newest first.
    func versions(of note: String, done: @escaping (Result<[VersionEntry], Error>) -> Void) {
        guard let client else { return done(.failure(ChaozError.SignIn(message: "not signed in"))) }
        work.async {
            let r = Result { try client.versions(note: note) }
            DispatchQueue.main.async { done(r) }
        }
    }

    /// The content of one version, or nil if the server does not give it.
    func version(of note: String, seq: UInt64, done: @escaping (NoteVersion?) -> Void) {
        guard let client else { return done(nil) }
        work.async {
            let v = try? client.version(note: note, seq: seq)
            DispatchQueue.main.async { done(v) }
        }
    }

    /// Save Version: sends the edits of this Mac, then asks the server for a version. Gives the
    /// number of the new version, or nil if the note did not change after the last version.
    func saveVersion(of note: String, done: @escaping (Result<UInt64?, Error>) -> Void) {
        guard let client, let store = host?.syncStore else { return done(.failure(ChaozError.SignIn(message: "not signed in"))) }
        host?.flushEdits()
        work.async {
            let r = Result { () -> UInt64? in
                _ = try client.push(store: store)
                return try client.saveVersion(note: note)
            }
            DispatchQueue.main.async { done(r) }
        }
    }

    /// Waits on the live channel on a thread of its own, and syncs at each change.
    private func listen() {
        generation += 1
        let mine = generation
        guard let c = client else { return }
        Thread.detachNewThread { [weak self] in
            while DispatchQueue.main.sync(execute: { self?.generation == mine }) {
                do {
                    let news = try c.waitLive(timeoutSeconds: 600)
                    if news.changed || !news.editing.isEmpty {
                        DispatchQueue.main.async { self?.heard(news) }
                    }
                } catch ChaozError.SignIn {
                    return
                } catch {
                    // A broken connection: the next call connects again and syncs.
                    Thread.sleep(forTimeInterval: 3)
                }
            }
        }
    }

    /// A message of the live channel: the agents that edit, and a sync for the changes.
    private func heard(_ news: LiveNews) {
        for e in news.editing {
            editing[e.note] = (e.by, Date())
            host?.agentEditing(note: e.note)
        }
        if news.changed { syncNow() }
    }

    /// Opens the consent page of the server in the browser and waits for the sign-in.
    func signIn(server: String, done: @escaping (String?) -> Void) {
        let device = "chaoz on \(Host.current().localizedName ?? "a Mac")"
        work.async {
            do {
                let login = try syncBeginLogin(server: server, device: device)
                let url = login.url()
                DispatchQueue.main.async { if let u = URL(string: url) { NSWorkspace.shared.open(u) } }
                let c = try login.finish(timeoutSeconds: 600)
                DispatchQueue.main.async {
                    self.connected(c)
                    done(nil)
                }
            } catch {
                DispatchQueue.main.async { done(error.localizedDescription) }
            }
        }
    }

    /// Ends the connection. With `removeNotes`, the notes on this Mac go too.
    func signOut(removeNotes: Bool, done: @escaping () -> Void) {
        guard let c = client, let store = host?.syncStore else { return }
        client = nil
        generation += 1
        timer?.invalidate()
        problem = nil
        problemSince = nil
        full = false
        usage = nil
        host?.flushEdits()
        work.async {
            try? c.signOut(store: store, removeNotes: removeNotes)
            DispatchQueue.main.async {
                self.host?.syncApplied(changed: [])
                self.host?.syncStatusChanged()
                done()
            }
        }
    }
}

extension Result {
    /// The error of a failure, or nil.
    var failure: Failure? {
        if case .failure(let e) = self { return e }
        return nil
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
