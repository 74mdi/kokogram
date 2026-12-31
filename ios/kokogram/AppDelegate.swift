import UIKit

@UIApplicationMain
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        #if DEBUG
        // Debug builds only, and only when a run asks for it by name: see SeededQueue. Release builds do not contain it.
        // A launch that was not asked to seed clears whatever an earlier one left, so a fixture that outlived its run
        // cannot break the next test in the same simulator; one that was asked and failed leaves nothing behind either.
        SeededQueue.applyIfAsked()
        #endif
        let win = UIWindow(frame: UIScreen.main.bounds)
        win.rootViewController = UINavigationController(rootViewController: LoginViewController())
        win.makeKeyAndVisible()
        window = win
        return true
    }

    /// Off screen, the app has seen nothing: it must not report messages as read, so the core is told before anything
    /// else happens. `willResignActive` is the moment the app stops being on screen (backgrounding, the app switcher,
    /// the notification shade, an incoming call), which is the state that matters here.
    func applicationWillResignActive(_ application: UIApplication) {
        Core.shared.core?.setVisible(visible: false)
    }

    /// Back on screen: the core may report reads again, and the open conversation reloads and marks what arrived while
    /// the app was hidden (see ChatViewController).
    func applicationDidBecomeActive(_ application: UIApplication) {
        Core.shared.core?.setVisible(visible: true)
    }

    func applicationDidEnterBackground(_ application: UIApplication) {
        Core.shared.core?.setVisible(visible: false)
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
