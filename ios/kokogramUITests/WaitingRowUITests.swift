import XCTest

/// A message to someone who has not opened Kokogram on a device yet, driven through the real app on a simulator.
///
/// This is the only route to a picture of an iOS screen: the unit-test bundle can render a view, and a render is evidence
/// that the view compiles, not that the app draws it. Every step here goes through the app's own screens - the sign-in
/// form, the chat list, the composer - and nothing is injected, so a test-only hook in the app is not needed and the
/// no-probe-code check on main stays satisfied.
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

        // The sign-in form: the three fields in order, then the button that makes the account.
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
        step("tap register") {
            let register = app.buttons["register"]
            XCTAssertTrue(register.waitForExistence(timeout: 10), "no button reading 'register'")
            register.tap()
        }

        // A new account is shown its recovery phrase and nothing opens until it says it saved it.
        step("pass the recovery gate") {
            let saved = app.buttons["I saved my recovery phrase"]
            XCTAssertTrue(saved.waitForExistence(timeout: 30), "the recovery phrase screen did not offer 'I saved my recovery phrase'")
            saved.tap()
            let cont = app.buttons["continue"]
            if cont.waitForExistence(timeout: 10) { cont.tap() }
        }

        step("open a chat with the person who has no device") {
            let plus = app.buttons["+"].firstMatch
            XCTAssertTrue(plus.waitForExistence(timeout: 30), "the chat list offered no '+' to start a chat")
            plus.tap()
            let name = app.textFields.element(boundBy: 0)
            XCTAssertTrue(name.waitForExistence(timeout: 10), "the new chat card had no name field")
            name.tap()
            name.typeText(other)
            // The card looks the name up on the server; the row that comes back carries the name.
            let hit = app.staticTexts[other].firstMatch
            XCTAssertTrue(hit.waitForExistence(timeout: 30), "looking up \(other) offered no row to open")
            hit.tap()
        }

        let text = "waiting on \(stamp)"
        step("type and send") {
            let field = app.textViews.firstMatch.exists ? app.textViews.firstMatch : app.textFields.element(boundBy: 0)
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            field.typeText(text)
            let send = app.buttons["send"]
            XCTAssertTrue(send.waitForExistence(timeout: 10), "no send button")
            send.tap()
        }

        step("see the row say it is waiting") {
            let waiting = app.staticTexts["waiting"]
            XCTAssertTrue(waiting.waitForExistence(timeout: 60), "the row never said waiting")
            let reason = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "this will go when \(other) opens Kokogram on a device")).firstMatch
            XCTAssertTrue(reason.waitForExistence(timeout: 20), "the row did not say who it is waiting for")
            XCTAssertFalse(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'not sent'")).firstMatch.exists,
                           "a waiting message must not be drawn as a failure")
        }

        // The picture, attached to the result and also written where the workflow can find it.
        let shot = XCUIScreen.main.screenshot()
        let attachment = XCTAttachment(screenshot: shot)
        attachment.name = "waiting-row-\(stamp)"
        attachment.lifetime = .keepAlways
        add(attachment)
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let out = dir.appendingPathComponent("waiting-row-\(stamp).png")
        try shot.pngRepresentation.write(to: out)
        print("WAITING_ROW_FRAME \(out.path)")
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
