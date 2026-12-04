import AppKit

// The first build of the app (F009): one window with the list of notes and the editor.
// Not yet: the bundle, the sandbox, the signature, the fonts in the bundle, and the settings.

MainActor.assumeIsolated {
    let app = NSApplication.shared
    let delegate = AppDelegate()
    app.delegate = delegate
    app.setActivationPolicy(.regular)
    app.mainMenu = MainMenu.make()
    app.run()
}
