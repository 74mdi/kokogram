import Foundation
import UIKit
import UserNotifications

extension Notification.Name {
    static let kokogramEvent = Notification.Name("kokogram.event")
}

/// Events arrive on a core thread. Hand them to the main queue as notifications.
final class Listener: EventListener {
    func onEvent(event: FfiEvent) {
        DispatchQueue.main.async {
            NotificationCenter.default.post(name: .kokogramEvent, object: nil, userInfo: ["event": event])
            if case let .notify(chatId, _, author, content, _, _) = event { Alerts.show(chatId: chatId, author: author, content: content) }
        }
    }
}

/// Local alerts made on the device. There is no push on iOS (no APNs, no Google): while the app is in the background the
/// voip background mode wakes it about every 10 minutes (see AppDelegate), so alerts can be that late.
enum Alerts {
    static var enabled: Bool {
        get { UserDefaults.standard.object(forKey: "notify") as? Bool ?? true }
        set { UserDefaults.standard.set(newValue, forKey: "notify") }
    }
    static var hideText: Bool {
        get { UserDefaults.standard.bool(forKey: "hideText") }
        set { UserDefaults.standard.set(newValue, forKey: "hideText") }
    }
    static var looking: Int64?

    static func ask() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    static func show(chatId: Int64, author: String, content: String) {
        guard enabled, looking != chatId else { return }
        let c = UNMutableNotificationContent()
        c.title = hideText ? "kokogram" : author
        c.body = hideText ? "New message" : content
        c.sound = .default
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil))
    }
}

/// The binding is built with kokogram-ffi's `blocking` feature, so network calls are plain blocking functions and the app
/// uses no Swift concurrency, which is what lets it run on iOS 12. Every call goes through `run`: it runs the
/// call on a background queue and answers on the main queue.
final class Core {
    static let shared = Core()
    private let work = DispatchQueue(label: "kokogram.core", qos: .userInitiated)
    private let calls = DispatchQueue(label: "kokogram.calls", qos: .userInitiated, attributes: .concurrent)
    private let listener = Listener()
    private(set) var core: KokogramCore?

    func open(_ done: @escaping (Error?) -> Void) {
        if core != nil { return done(nil) }
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("kokogram").path
        work.async {
            do {
                try FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
                let c = try KokogramCore.open(dataDir: dir, persistToken: true)
                c.startEvents(listener: self.listener)
                self.core = c
                DispatchQueue.main.async { done(nil) }
            } catch {
                DispatchQueue.main.async { done(error) }
            }
        }
    }

    /// The same contract for a call that answers something: the value and the error come back on the main queue.
    func ask<T>(_ call: @escaping (KokogramCore) throws -> T, done: @escaping (T?, Error?) -> Void) {
        guard let core = core else { return done(nil, NSError(domain: "kokogram", code: 1)) }
        calls.async {
            var value: T?
            var failure: Error?
            do { value = try call(core) } catch { failure = error }
            DispatchQueue.main.async { done(value, failure) }
        }
    }

    func run(_ call: @escaping (KokogramCore) throws -> Void, done: @escaping (Error?) -> Void) {
        guard let core = core else { return done(NSError(domain: "kokogram", code: 1)) }
        calls.async {
            var failure: Error?
            do { try call(core) } catch { failure = error }
            DispatchQueue.main.async { done(failure) }
        }
    }

    func signIn(server: String, username: String, password: String, register: Bool, done: @escaping (Error?) -> Void) {
        run({ try $0.signIn(server: server, username: username, password: password, register: register, device: UIDevice.current.name) }, done: done)
    }
}
