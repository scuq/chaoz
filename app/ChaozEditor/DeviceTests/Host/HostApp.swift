import UIKit

// The empty app that hosts the tests of ChaozEditor on an iPhone or iPad (F110): a device runs
// the tests of a Swift package only in an app. scripts/test-ios-device.sh runs them.

@main
final class HostApp: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let c = UISceneConfiguration(name: nil, sessionRole: session.role)
        c.delegateClass = HostScene.self
        return c
    }
}

final class HostScene: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        let w = UIWindow(windowScene: scene)
        w.rootViewController = UIViewController()
        w.makeKeyAndVisible()
        window = w
    }
}
