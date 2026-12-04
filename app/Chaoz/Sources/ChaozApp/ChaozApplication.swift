import AppKit

/// Starts the app.
public enum ChaozApplication {
    @MainActor private static var delegate: AppDelegate?

    public static func run() {
        MainActor.assumeIsolated {
            Measure.lap("main")
            let app = NSApplication.shared
            Measure.lap("appkit")
            let d = AppDelegate()
            Measure.lap("delegate")
            delegate = d
            app.delegate = d
            app.setActivationPolicy(.regular)
            app.mainMenu = MainMenu.make()
            app.run()
        }
    }
}
