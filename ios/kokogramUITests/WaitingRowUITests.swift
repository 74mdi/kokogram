import XCTest

/// A message to someone who has not opened Kokogram on a device yet, driven through the real app on a simulator.
///
/// This is the only route to a picture of an iOS screen: the unit-test bundle can render a view, and a render is evidence
/// that the view compiles, not that the app draws it. Every step here goes through the app's own screens - the sign-in
/// form, the recovery gate, the chat list, the composer - and nothing is injected, so a test-only hook in the app is not
/// needed and the no-probe-code check on main stays satisfied.
///
/// Every control named here was read out of the app's own source rather than guessed: "create account" is the register
/// button in LoginViewController, the recovery gate is a switch beside "I saved my recovery phrase" and a "Continue"
/// button, the chat list's add item is the system .add bar button (label "Add"), a new chat is an alert with a username
/// field and an "open" action, and the composer sends on the keyboard's return key because its field is a UITextField
/// with returnKeyType .send. The first run of this scene failed on "register", which the app has never had.
///
/// The run names itself in the message text and in the picture's name with one clock stamp, so two runs cannot produce the
/// same frame and nobody has to say which run a picture came from.
final class WaitingRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    /// Every step says which one it could not take, so a failure here reads as "the app's screens do not offer this"
    /// rather than as a timeout somewhere in a forty-line test.
    private func step<T>(_ what: String, _ body: () throws -> T) rethrows -> T {
        do { return try body() } catch { XCTFail("could not \(what): \(error)"); throw error }
    }

    func testAMessageWaitingForSomeoneWithNoDeviceSaysWhoItWaitsFor() throws {
        let stamp = String(Int(Date().timeIntervalSince1970)).suffix(7)
        let me = "wr\(stamp)"
        let other = "nd\(stamp)"
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"

        // The other account exists on the server and has never signed in on a device, which is the state under test.
        try registerOnly(server: server, name: other)

        let app = XCUIApplication()
        app.launch()
        // A simulator that ran an earlier scene still holds that scene's session and the app resumes it, so this one
        // starts by leaving it through the app's own settings screen.
        signOutIfSignedIn(app)

        // The sign-in form: server, username, password, then the button that makes the account.
        step("find the sign-in form") {
            XCTAssertTrue(app.textFields.element(boundBy: 0).waitForExistence(timeout: 30), "no server field appeared")
        }
        let fields = app.textFields
        fields.element(boundBy: 0).tap()
        fields.element(boundBy: 0).typeText(server)
        fields.element(boundBy: 1).tap()
        fields.element(boundBy: 1).typeText(me)
        let secure = app.secureTextFields.element(boundBy: 0)
        secure.tap()
        secure.typeText("password123")
        step("tap create account") {
            let create = app.buttons["create account"]
            XCTAssertTrue(create.waitForExistence(timeout: 10), "no button reading 'create account'")
            create.tap()
        }

        // A new account is shown its recovery phrase and nothing opens until the switch beside "I saved my recovery
        // phrase" is on: the Continue button is disabled until then.
        step("pass the recovery gate") {
            let saved = app.switches.firstMatch
            XCTAssertTrue(saved.waitForExistence(timeout: 60), "the recovery phrase screen did not offer its switch")
            saved.tap()
            let cont = app.buttons["Continue"]
            XCTAssertTrue(cont.waitForExistence(timeout: 10), "the recovery gate offered no 'Continue'")
            XCTAssertTrue(cont.isEnabled, "'Continue' stayed disabled after the switch was turned on")
            cont.tap()
        }

        // Nothing from the system in front of the app before anything else is asked of it: while a permission alert is up
        // it covers the app's own alerts, and the add item cannot be tapped through it.
        clearSystemAlerts()

        // A new chat is the alert behind the add item: a username field and an "open" action. The app does not navigate
        // to the chat from there, so the list's own row is what opens it.
        step("start a chat with the person who has no device") {
            let add = app.navigationBars.buttons["Add"].exists ? app.navigationBars.buttons["Add"] : app.navigationBars.buttons.element(boundBy: 0)
            XCTAssertTrue(add.waitForExistence(timeout: 30), "the chat list offered no add item")
            add.tap()
            let alert = app.alerts.firstMatch
            XCTAssertTrue(alert.waitForExistence(timeout: 10), "the add item opened no alert")
            let name = alert.textFields.firstMatch
            XCTAssertTrue(name.waitForExistence(timeout: 10), "the new chat alert had no username field")
            name.tap()
            name.typeText(other)
            let open = alert.buttons["open"]
            XCTAssertTrue(open.waitForExistence(timeout: 10), "the new chat alert had no 'open'")
            open.tap()
        }

        step("open the chat from the list") {
            let row = app.cells.staticTexts[other].firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 30), "the chat list never showed a row for \(other)")
            row.tap()
        }

        let text = "waiting on \(stamp)"
        step("type and send") {
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            // The field is a UITextField with returnKeyType .send, so the keyboard's return key is the send.
            field.typeText(text + "\n")
        }

        // The row draws one line on iOS: "waiting · this will go when <name> opens Kokogram on a device".
        let reason = "this will go when \(other) opens Kokogram on a device"
        step("see the row say it is waiting") {
            let row = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", reason)).firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 60), "the row never said \(reason)")
            XCTAssertTrue(row.label.hasPrefix("waiting"), "the row said \"\(row.label)\" instead of starting with waiting")
            XCTAssertFalse(app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "not sent")).firstMatch.exists,
                           "a waiting message must not be drawn as a failure")
        }

        // The keyboard goes before the picture: it takes a third of the frame, and the row is what the frame is for. The
        // chat table dismisses it on a drag (`keyboardDismissMode` is `.interactive`), so this is the app's own gesture and
        // not a test-only way out. Three tries, then the frame is taken anyway - a photograph with the keyboard in it costs
        // nothing, and a gate here would cost a run.
        for _ in 0..<3 where app.keyboards.firstMatch.exists {
            app.tables.firstMatch.swipeDown()
        }

        // The picture, attached to the result and also written where the workflow can find it.
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        func frame(_ name: String) throws {
            let shot = XCUIScreen.main.screenshot()
            let attachment = XCTAttachment(screenshot: shot)
            attachment.name = name
            attachment.lifetime = .keepAlways
            add(attachment)
            let out = dir.appendingPathComponent("\(name).png")
            try shot.pngRepresentation.write(to: out)
            print("FRAME \(out.path)")
        }
        try frame("waiting-row-\(stamp)")

        // The other person opens Kokogram on a device of their own: a second core in this process signs in, which makes a
        // device and publishes its keys. Nobody touches the phone the row is on from here, and the row has to go by
        // itself - the same half the Android scene proves, and the reason the bindings are linked into this bundle.
        try step("sign the other person in on a device of their own") {
            let second = try KokogramCore.open(dataDir: nil, persistToken: false)
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
        }
        step("see the row go by itself") {
            let still = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", reason)).firstMatch
            let deadline = Date().addingTimeInterval(60)
            while Date() < deadline && still.exists { usleep(500_000) }
            XCTAssertFalse(still.exists, "the row still said it was waiting sixty seconds after the other person opened the app on a device")
            XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", text)).firstMatch.exists,
                          "the words are not in the chat after the row went")
        }
        try frame("waiting-done-\(stamp)")
    }

    /// Puts an account on the server without a device: registering over HTTP makes no device, which is the whole point.
    private func registerOnly(server: String, name: String) throws {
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
}
