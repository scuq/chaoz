import AppKit

/// Starts the app.
public enum ChaozApplication {
    @MainActor private static var delegate: AppDelegate?

    public static func run() {
        MainActor.assumeIsolated {
            let app = NSApplication.shared
            let d = AppDelegate()
            delegate = d
            app.delegate = d
            app.setActivationPolicy(.regular)
            app.mainMenu = MainMenu.make()
            app.run()
        }
    }
}
