import AuthenticationServices
import BackgroundTasks
import ChaozShared
import SwiftUI
import UIKit

// The sign-in and the sync of the iOS app (F113, ADR-048). SyncController of ChaozShared does
// the sync as on the Mac. iOS cannot listen on a loopback port, so the consent page opens in
// ASWebAuthenticationSession and comes back to chaoz://callback.

extension SyncPlatform {
    /// The redirect that the server accepts for the iOS app (server/src/oauth.rs, APP_CALLBACK).
    public static let appCallback = "chaoz://callback"

    @MainActor
    static var ios: SyncPlatform {
        let pad = UIDevice.current.userInterfaceIdiom == .pad
        return SyncPlatform(device: "chaoz on \(UIDevice.current.name)", here: pad ? "this iPad" : "this iPhone",
                            openURL: { UIApplication.shared.open($0) },
                            appRedirect: AppRedirect(redirect: appCallback) { url, done in WebAuth.shared.start(url, done: done) })
    }
}

/// The consent page of the server in ASWebAuthenticationSession. The session shares the
/// cookies of Safari, so a session at the server or a passkey works as in the browser.
@MainActor
final class WebAuth: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = WebAuth()
    private var session: ASWebAuthenticationSession?

    /// The text of an error of the sign-in.
    enum Failure: LocalizedError {
        case canceled, notStarted
        var errorDescription: String? {
            switch self {
            case .canceled: "The sign-in was canceled."
            case .notStarted: "The sign-in did not start."
            }
        }
    }

    func start(_ url: URL, done: @escaping (Result<URL, Error>) -> Void) {
        let scheme = URL(string: SyncPlatform.appCallback)?.scheme ?? "chaoz"
        let s = ASWebAuthenticationSession(url: url, callback: .customScheme(scheme)) { back, error in
            DispatchQueue.main.async {
                self.session = nil
                if let back {
                    done(.success(back))
                } else if let e = error as? ASWebAuthenticationSessionError, e.code == .canceledLogin {
                    done(.failure(Failure.canceled))
                } else {
                    done(.failure(error ?? Failure.canceled))
                }
            }
        }
        s.presentationContextProvider = self
        session = s
        if !s.start() {
            session = nil
            done(.failure(Failure.notStarted))
        }
    }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        MainActor.assumeIsolated {
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            let windows = scenes.flatMap(\.windows)
            if let w = windows.first(where: \.isKeyWindow) ?? windows.first { return w }
            // The sign-in starts from the account sheet, so a scene is there.
            guard let scene = scenes.first else { preconditionFailure("chaoz: no window scene for the sign-in") }
            return ASPresentationAnchor(windowScene: scene)
        }
    }
}

/// The sync in BGAppRefreshTask: iOS runs it from time to time while the app is in the
/// background. The identifier is in BGTaskSchedulerPermittedIdentifiers of App/Info.plist.
public enum BackgroundSync {
    public static let identifier = "at.73c.chaoz.sync"

    /// Asks iOS for the next refresh, at the earliest in 15 minutes.
    public static func schedule() {
        let r = BGAppRefreshTaskRequest(identifier: identifier)
        r.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        BGTaskScheduler.shared.submitTaskRequest(r) { _ in }
    }

    /// The work of one refresh: the next refresh, then one sync.
    @MainActor
    public static func run(_ model: NotesModel) async {
        schedule()
        await model.sync.refresh()
        model.flush()
    }
}

/// The account: the server and Sign In, or the account, the storage, and Sign Out (as the row
/// Account of the settings of the Mac app).
struct AccountView: View {
    @Bindable var model: NotesModel
    @Environment(\.dismiss) private var dismiss
    @State private var server = UserDefaults.standard.string(forKey: "syncServer") ?? ""
    @State private var info = ""
    @State private var working = false
    @State private var askSignOut = false

    var body: some View {
        NavigationStack {
            Form {
                if model.sync.signedIn {
                    Section {
                        LabeledContent("Account", value: model.sync.account)
                        if !model.sync.usageText.isEmpty { Text(model.sync.usageText).foregroundStyle(Noir.secondaryText) }
                        if !model.syncStatus.isEmpty { Text(model.syncStatus).foregroundStyle(Noir.bloodRed) }
                    }
                    Section {
                        Button("Sync Now") { model.sync.syncNow() }
                        Button("Sign Out", role: .destructive) { askSignOut = true }
                    }
                } else {
                    Section {
                        TextField("Server, for example https://notes.example.com", text: $server)
                            .keyboardType(.URL)
                            .textContentType(.URL)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .onSubmit(signIn)
                        Button(working ? "Signing In…" : "Sign In", action: signIn).disabled(working)
                    } footer: {
                        Text(info.isEmpty ? "Sign in to sync the notes with the server." : info)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(Noir.background)
            .navigationTitle("Sync")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .confirmationDialog("Sign out of \(model.sync.account)?", isPresented: $askSignOut, titleVisibility: .visible) {
                Button("Sign Out and Keep the Notes") { signOut(removeNotes: false) }
                Button("Sign Out and Remove the Notes", role: .destructive) { signOut(removeNotes: true) }
            } message: {
                Text("The notes stay on the server.")
            }
        }
    }

    private func signIn() {
        let address = server.trimmingCharacters(in: .whitespaces)
        guard !address.isEmpty else { info = "Type the address of the server."; return }
        UserDefaults.standard.set(address, forKey: "syncServer")
        working = true
        info = "Sign in and approve this device on the page of the server."
        model.sync.signIn(server: address) { error in
            working = false
            info = error ?? ""
            model.syncStatusChanged()
        }
    }

    private func signOut(removeNotes: Bool) {
        model.sync.signOut(removeNotes: removeNotes) { info = "" }
    }
}
