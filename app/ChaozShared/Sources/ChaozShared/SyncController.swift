import Foundation
import ChaozCore

/// What the sync needs from the platform (ADR-048): the Mac app and the iOS app give their own.
public struct SyncPlatform {
    /// The name of the device for the server, such as "chaoz on Studio".
    public var device: String
    /// The device in the texts of the status line, such as "this Mac".
    public var here: String
    /// Opens the consent page of the server in the browser.
    public var openURL: (URL) -> Void
    /// A notification after which the live channel can be gone, such as the wake of a Mac.
    public var wake: (center: NotificationCenter, name: Notification.Name)?
    /// The sign-in of an app that receives the redirect itself (iOS, ADR-048); nil for the
    /// browser with a loopback address, as on the Mac.
    public var appRedirect: AppRedirect?

    public init(device: String, here: String, openURL: @escaping (URL) -> Void,
                wake: (center: NotificationCenter, name: Notification.Name)? = nil, appRedirect: AppRedirect? = nil) {
        self.device = device
        self.here = here
        self.openURL = openURL
        self.wake = wake
        self.appRedirect = appRedirect
    }
}

/// A sign-in whose browser comes back to the app (ADR-048): iOS cannot listen on a loopback port.
/// SyncController calls `authenticate` only on the main thread.
public struct AppRedirect: @unchecked Sendable {
    /// The redirect that the server knows, such as chaoz://callback.
    public var redirect: String
    /// Shows the consent page and gives the address that the browser came back to, on the main thread.
    public var authenticate: (URL, @escaping (Result<URL, Error>) -> Void) -> Void

    public init(redirect: String, authenticate: @escaping (URL, @escaping (Result<URL, Error>) -> Void) -> Void) {
        self.redirect = redirect
        self.authenticate = authenticate
    }
}

/// What the sync needs from the app.
@MainActor
public protocol SyncHost: AnyObject {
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
public final class SyncController {
    /// The status line shows a problem of the sync only after this time, so that a short loss
    /// of the network does not show.
    public static let quietSeconds: TimeInterval = 30
    /// The time from the last edit to the sync.
    public static let afterEdit: TimeInterval = 2

    public weak var host: SyncHost?
    private let platform: SyncPlatform

    public init(platform: SyncPlatform) {
        self.platform = platform
    }

    public private(set) var client: SyncClient?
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
    public private(set) var usage: SyncUsage?
    private var generation = 0
    private var timer: Timer?
    private var wake: NSObjectProtocol?
    /// The calls of Sync Now that wait for the end of a sync (F103).
    private var waiting: [() -> Void] = []
    /// The time of the last sync with no error.
    public private(set) var lastSync: Date?
    /// The AI agents that changed notes just now: the note, the name of the agent, the time.
    private var editing: [String: (by: String, at: Date)] = [:]
    /// The status line says "NAME is editing" this long after the last change of an agent.
    public static let editingSeconds: TimeInterval = 10

    /// "Claude is editing…" while an agent changes the note, else nil.
    public func editingText(note: String) -> String? {
        guard let e = editing[note], Date().timeIntervalSince(e.at) < Self.editingSeconds else { return nil }
        return "\(e.by) is editing…"
    }

    public var signedIn: Bool { client != nil }
    /// The name of the account, or empty with no sign-in.
    public var user: String { client?.user() ?? "" }
    public var account: String { client.map { "\($0.user()) at \($0.server())" } ?? "" }

    /// The text for the status line: empty while the sync works or the problem is new. A full
    /// storage shows at once, and a storage that is nearly full shows as a warning.
    public var statusText: String {
        if let problem, let since = problemSince, mustSignIn || full || Date().timeIntervalSince(since) >= Self.quietSeconds {
            return problem
        }
        if let usage, usage.near {
            return "Storage on the server nearly full: \(Self.size(usage.room)) free"
        }
        return ""
    }

    /// The storage of the account as text, for the settings.
    public var usageText: String {
        guard let usage else { return "" }
        return "Storage on the server: \(Self.size(usage.used)) of \(Self.size(usage.limit))"
    }

    public static func size(_ bytes: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(clamping: bytes), countStyle: .binary)
    }

    /// 0 before `start`, 1 while it reads the keychain, 2 after.
    private var startState = 0
    /// The calls that wait for the end of `start`.
    private var afterStart: [() -> Void] = []

    /// Opens the sign-in in the keychain, if there is one, and starts the sync.
    public func start() {
        guard startState == 0 else { return }
        startState = 1
        work.async {
            let c = (try? syncRestore()) ?? nil
            DispatchQueue.main.async {
                if let c { self.connected(c) }
                self.startState = 2
                let w = self.afterStart
                self.afterStart = []
                w.forEach { $0() }
            }
        }
    }

    /// One sync, after `start` read the keychain: for a refresh in the background of iOS
    /// (BGAppRefreshTask, F113). It returns at once with no sign-in.
    public func refresh() async {
        await withCheckedContinuation { (c: CheckedContinuation<Void, Never>) in
            let sync = { self.syncNow { c.resume() } }
            if startState == 2 {
                sync()
            } else {
                afterStart.append(sync)
                start()
            }
        }
    }

    /// The app goes to the background: the live channel and the timer stop (iOS, F113).
    public func suspend() {
        generation += 1
        timer?.invalidate()
        timer = nil
    }

    /// The app comes back to the foreground: a sync at once, and the live channel and the timer again.
    public func resume() {
        guard client != nil else { return }
        syncNow()
        listen()
        startTimer()
    }

    private func startTimer() {
        timer?.invalidate()
        // A change that the live channel did not tell comes at the latest after five minutes.
        timer = Timer.scheduledTimer(withTimeInterval: 300, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.syncNow() }
        }
    }

    private func connected(_ c: SyncClient) {
        client = c
        mustSignIn = false
        problem = nil
        problemSince = nil
        syncNow()
        listen()
        startTimer()
        // After a sleep the connection of the live channel can be gone: sync at once.
        if wake == nil, let w = platform.wake {
            wake = w.center.addObserver(forName: w.name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.syncNow() }
            }
        }
        host?.syncStatusChanged()
    }

    /// A local edit: one sync after a pause of the edits.
    public func changed() {
        guard client != nil else { return }
        pending?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.syncNow() }
        pending = w
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.afterEdit, execute: w)
    }

    /// Syncs now. `done` runs after the sync ends, also when it fails.
    public func syncNow(done: (() -> Void)? = nil) {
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
                    fail("The storage on the server is full. The changes stay on \(platform.here).")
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
    public func fetchMissingAttachments(of note: String) {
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
    public func call<T>(_ f: @escaping (SyncClient) throws -> T, done: @escaping (Result<T, Error>) -> Void) {
        guard let client else { return done(.failure(ChaozError.SignIn(message: "not signed in"))) }
        work.async {
            let r = Result { try f(client) }
            DispatchQueue.main.async { done(r) }
        }
    }

    /// Sends the edits of this Mac, so that the server has the note, then gets its owner and members.
    public func shareInfo(of note: String, done: @escaping (Result<ShareInfo, Error>) -> Void) {
        guard let store = host?.syncStore else { return }
        host?.flushEdits()
        call({ c in
            _ = try c.push(store: store)
            return try c.shareInfo(note: note)
        }, done: done)
    }

    public func share(_ note: String, with user: String, role: String, done: @escaping (Error?) -> Void) {
        call({ try $0.share(note: note, user: user, role: role) }) { r in
            done(r.failure)
            self.syncNow()
        }
    }

    public func unshare(_ note: String, user: String, done: @escaping (Error?) -> Void) {
        call({ try $0.unshare(note: note, user: user) }) { r in
            done(r.failure)
            self.syncNow()
        }
    }

    public func leave(_ note: String, done: @escaping (Error?) -> Void) {
        guard let store = host?.syncStore else { return }
        call({ try $0.leave(store: store, note: note) }) { r in
            done(r.failure)
            self.host?.syncApplied(changed: [])
        }
    }

    // MARK: History (F034)

    /// The versions of a note on the server, the newest first.
    public func versions(of note: String, done: @escaping (Result<[VersionEntry], Error>) -> Void) {
        guard let client else { return done(.failure(ChaozError.SignIn(message: "not signed in"))) }
        work.async {
            let r = Result { try client.versions(note: note) }
            DispatchQueue.main.async { done(r) }
        }
    }

    /// The content of one version, or nil if the server does not give it.
    public func version(of note: String, seq: UInt64, done: @escaping (NoteVersion?) -> Void) {
        guard let client else { return done(nil) }
        work.async {
            let v = try? client.version(note: note, seq: seq)
            DispatchQueue.main.async { done(v) }
        }
    }

    /// Save Version: sends the edits of this Mac, then asks the server for a version. Gives the
    /// number of the new version, or nil if the note did not change after the last version.
    public func saveVersion(of note: String, done: @escaping (Result<UInt64?, Error>) -> Void) {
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
    public func signIn(server: String, done: @escaping (String?) -> Void) {
        let device = platform.device
        let open = platform.openURL
        if let app = platform.appRedirect {
            return signIn(server: server, device: device, app: app, done: done)
        }
        work.async {
            do {
                let login = try syncBeginLogin(server: server, device: device)
                let url = login.url()
                DispatchQueue.main.async { if let u = URL(string: url) { open(u) } }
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

    /// The sign-in of an app that receives the redirect itself (ADR-048).
    private func signIn(server: String, device: String, app: AppRedirect, done: @escaping (String?) -> Void) {
        let fail = { (e: Error) in DispatchQueue.main.async { done(e.localizedDescription) } }
        work.async {
            do {
                let login = try syncBeginAppLogin(server: server, device: device, redirect: app.redirect)
                guard let url = URL(string: login.url()) else { return fail(ChaozError.SignIn(message: "the server gave no valid address")) }
                DispatchQueue.main.async {
                    app.authenticate(url) { result in
                        switch result {
                        case .failure(let e):
                            done(e.localizedDescription)
                        case .success(let back):
                            self.work.async {
                                do {
                                    let c = try login.finishCallback(url: back.absoluteString)
                                    DispatchQueue.main.async {
                                        self.connected(c)
                                        done(nil)
                                    }
                                } catch {
                                    fail(error)
                                }
                            }
                        }
                    }
                }
            } catch {
                fail(error)
            }
        }
    }

    /// Ends the connection. With `removeNotes`, the notes on this Mac go too.
    public func signOut(removeNotes: Bool, done: @escaping () -> Void) {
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

public extension Result {
    /// The error of a failure, or nil.
    public var failure: Failure? {
        if case .failure(let e) = self { return e }
        return nil
    }
}
