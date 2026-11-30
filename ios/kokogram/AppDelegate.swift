import UIKit

@UIApplicationMain
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        let win = UIWindow(frame: UIScreen.main.bounds)
        win.rootViewController = UINavigationController(rootViewController: LoginViewController())
        win.makeKeyAndVisible()
        window = win
        return true
    }

    func applicationDidEnterBackground(_ application: UIApplication) {
        guard Core.shared.core != nil else { return }
        var task = UIBackgroundTaskIdentifier.invalid
        task = application.beginBackgroundTask { application.endBackgroundTask(task) }
        scheduleKeepAlive(application)
    }

    func applicationWillEnterForeground(_ application: UIApplication) {
        Core.shared.core?.networkChanged()
    }

    /// iOS 12 runs apps with the voip background mode every `keepAliveTimeout` seconds (600 is the shortest it allows).
    /// Each run reconnects, fetches what the server holds and shows alerts, then asks for the next run. The API is
    /// deprecated from iOS 13 on, which this app does not target.
    @available(iOS, deprecated: 13.0)
    private func scheduleKeepAlive(_ application: UIApplication) {
        _ = application.setKeepAliveTimeout(600) { [weak self] in
            Core.shared.core?.networkChanged()
            self?.scheduleKeepAlive(application)
        }
    }
}
