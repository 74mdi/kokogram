import Foundation
import XCTest

/// The two things every scene in this bundle needs from the app's own screens, written once.
extension XCTestCase {
    /// The chat list itself, told apart from the sign-in form. Both carry the navigation title "kokogram", so a bar alone
    /// is not evidence of the list - on 2026-12-31 a scene waited ninety seconds for a line on a screen it was never on,
    /// and the step that was supposed to prove it had reached the list passed on the sign-in form. The list's settings
    /// item exists on no other screen.
    /// Present is not enough on its own: a screen that carried the list's settings item and a sign-in field at once would
    /// pass that half. The list has no server, username or password field, so their absence is the other half of the same
    /// claim - and a check that can only see the thing it looks for is the check that failed here in the first place.
    @discardableResult
    func waitForChatList(_ app: XCUIApplication, timeout: TimeInterval = 60) -> Bool {
        guard app.navigationBars.buttons["settings"].waitForExistence(timeout: timeout) else { return false }
        return app.textFields.count == 0 && app.secureTextFields.count == 0
    }

    /// A frame's name, built from a fixed character set.
    ///
    /// The workflow uploads `ios/renders/*.png` as one artifact, and upload-artifact rejects the whole upload when any name
    /// holds a character it does not allow: a colon in "(dialog up: true)" cost a run every frame it had, including the ones
    /// that were fine. So the name is built here rather than typed at each call site.
    func frameName(_ raw: String) -> String {
        let allowed = Set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._")
        return String(raw.map { allowed.contains($0) ? $0 : "-" })
    }

    /// Takes a frame, names it safely, attaches it to the result and writes it where the workflow can find it.
    @discardableResult
    func writeFrame(_ raw: String) throws -> String {
        let name = frameName(raw)
        // The check that the name can be uploaded, made where the name is made: a frame that exists on disk and cannot be
        // uploaded is the same as no frame, and the artifact step is the last place anyone would look.
        XCTAssertFalse(name.contains(":"), "a frame name the workflow's upload rejects: \(name)")
        XCTAssertEqual(name, raw, "the frame's name had to be changed to be uploadable: \(raw) -> \(name)")
        let shot = XCUIScreen.main.screenshot()
        let attachment = XCTAttachment(screenshot: shot)
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let out = dir.appendingPathComponent("\(name).png")
        try shot.pngRepresentation.write(to: out)
        print("FRAME \(out.path)")
        return name
    }

    /// One precondition for every scene: nothing from the system is in front of the app, and notifications are allowed.
    ///
    /// The answer is always Allow. A scene that allows notifications and a scene that denies them are two different
    /// environments, and a failure in one could not be attributed afterwards; this is the rig's answer for every scene and
    /// the rig notes say so.
    ///
    /// The app asks for permission when the chat list first loads, which is the same moment the queue-seal notice wants the
    /// screen. The notice is presented behind the system alert, and XCTest cannot see an app window that a springboard
    /// alert covers: the fifth run of the scene wrote `QUEUE-SHOWN shown=true` and found nothing for ninety seconds because
    /// the permission alert was still up, unanswered, from the launch before. So a wait never starts with a system alert in
    /// front of the thing it is waiting for, and the last line here is what enforces that rather than assuming it.
    func clearSystemAlerts() {
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        let allow = springboard.buttons["Allow"]
        if allow.waitForExistence(timeout: 8) { allow.tap() }
        // The alert can take a moment to go, and the check has to be about the moment the wait begins.
        let deadline = Date().addingTimeInterval(5)
        while springboard.alerts.firstMatch.exists && Date() < deadline {
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
        XCTAssertFalse(springboard.alerts.firstMatch.exists,
                       "a system alert was still in front of the app when the scene was about to wait")
    }

    /// Waits for something to exist and says, in one line, how long the wait took and how long the runner spent before the
    /// first query could be asked at all.
    ///
    /// A fixed sixty second wait cannot tell a slow app from a slow machine: the run that failed here had every interaction
    /// taking three to five seconds, with twenty-four of them spent setting the automation session up before the app was
    /// touched. Two numbers on one line make that visible without a second run to compare against.
    func waitSayingHowLong(_ what: String, _ element: XCUIElement, timeout: TimeInterval, since launch: Date) -> Bool {
        let began = Date()
        let found = element.waitForExistence(timeout: timeout)
        let waited = String(format: "%.1f", Date().timeIntervalSince(began))
        let before = String(format: "%.1f", began.timeIntervalSince(launch))
        print("WAIT \(what) found=\(found ? "yes" : "no") waited=\(waited)s runner-before-first-query=\(before)s")
        return found
    }

    /// Every step says which one it could not take, so a failure reads as "the app's screens do not offer this" rather
    /// than as a timeout somewhere in a forty-line test.
    func step<T>(_ what: String, _ body: () throws -> T) rethrows -> T {
        do { return try body() } catch { XCTFail("could not \(what): \(error)"); throw error }
    }

    /// Signs a new account up on the test server and leaves the app on its chat list.
    ///
    /// The environment it asserts is part of the fixture, not decoration: a notice already on screen during the sign-up
    /// launch means an earlier test left its fixture behind, and the account has already been told - which a relaunch would
    /// then report as "the app never said it could not seal the queue", reading like an app defect instead of a teardown
    /// that failed.
    func signUp(_ app: XCUIApplication, name: String) throws {
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        app.launchArguments = []
        app.launch()
        // The simulator keeps the previous test's session and the app resumes it, so a sign-up starts by leaving it: the
        // settings item, the "sign out" row, and the form behind them.
        signOutIfSignedIn(app)

        step("find the sign-in form") {
            XCTAssertTrue(app.textFields.element(boundBy: 0).waitForExistence(timeout: 30), "no server field appeared")
        }
        let fields = app.textFields
        fields.element(boundBy: 0).tap()
        fields.element(boundBy: 0).typeText(server)
        fields.element(boundBy: 1).tap()
        fields.element(boundBy: 1).typeText(name)
        let secure = app.secureTextFields.element(boundBy: 0)
        secure.tap()
        secure.typeText("password123")
        step("tap create account") {
            let create = app.buttons["create account"]
            XCTAssertTrue(create.waitForExistence(timeout: 10), "no button reading 'create account'")
            create.tap()
        }
        step("pass the recovery gate") {
            let saved = app.switches.firstMatch
            XCTAssertTrue(saved.waitForExistence(timeout: 60), "the recovery phrase screen did not offer its switch")
            saved.tap()
            let cont = app.buttons["Continue"]
            XCTAssertTrue(cont.waitForExistence(timeout: 10), "the recovery gate offered no 'Continue'")
            cont.tap()
        }
        step("reach the chat list") {
            XCTAssertTrue(waitForChatList(app), "the chat list never appeared")
        }
        // Answered here, once, so the launch under test is not covered by a permission alert the app asked for.
        clearSystemAlerts()
        // A fresh account's queue is sealed, so nothing has been said about it yet.
        let stale = app.alerts.firstMatch
        if stale.exists {
            let said = noticeText(stale)
            stale.buttons["later"].tap()
            XCTFail("a notice was already up on the sign-up launch, so an earlier test's fixture was still there: \(said)")
        }
    }

    /// The app's own alert, waited for as an alert.
    ///
    /// XCTest's default interruption handling treats an alert presented by the app under test as an interruption: the
    /// moment any other query runs, it taps the alert's cancel button and the alert is gone. Three runs of the scene found
    /// nothing that way while the app had already shown the line - the queue-check file said `shown=true` and the screen
    /// was empty by the time it was asked.
    func notice(_ app: XCUIApplication, timeout: TimeInterval) -> XCUIElement {
        let alert = app.alerts.firstMatch
        guard alert.waitForExistence(timeout: timeout) else { return alert }
        return alert
    }

    /// What an alert says, in its own words.
    func noticeText(_ alert: XCUIElement) -> [String] {
        alert.staticTexts.allElementsBoundByIndex.map { $0.label }
    }

    /// Puts an account on the server without a device: registering over HTTP makes no device, which is the whole point of
    /// every scene that needs someone the queue cannot reach.
    func registerOnly(server: String, name: String) throws {
        var req = URLRequest(url: URL(string: "\(server)/api/register")!)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = "{\"username\":\"\(name)\",\"password\":\"password123\"}".data(using: .utf8)
        let done = expectation(description: "register")
        var code = 0
        URLSession.shared.dataTask(with: req) { _, response, _ in
            code = (response as? HTTPURLResponse)?.statusCode ?? 0
            done.fulfill()
        }.resume()
        wait(for: [done], timeout: 20)
        XCTAssertEqual(code, 200, "registering \(name) returned \(code), so this run would prove nothing")
    }

    /// Leaves the session an earlier test in the same simulator kept, so a test that wants the sign-in form gets it.
    ///
    /// The app resumes a session it already holds, which is what a person gets too. The way out is the app's own: the
    /// settings item, then the "sign out" row at the bottom of that table. No launch argument and nothing added to the app
    /// for the test's benefit.
    func signOutIfSignedIn(_ app: XCUIApplication) {
        guard app.navigationBars.buttons["settings"].waitForExistence(timeout: 10) else { return }
        app.navigationBars.buttons["settings"].tap()
        let row = app.staticTexts["sign out"]
        for _ in 0..<12 where !(row.exists && row.isHittable) {
            app.swipeUp()
        }
        XCTAssertTrue(row.exists, "the settings screen offered no 'sign out' row")
        row.tap()
        XCTAssertTrue(app.textFields.element(boundBy: 0).waitForExistence(timeout: 30),
                      "sign out did not return to the sign-in form")
    }
}
