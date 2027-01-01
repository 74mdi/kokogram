import XCTest

/// Safety numbers on a simulator: the details screen shows the other person's device numbers, and what it shows is the
/// same number the other account computes for this device.
///
/// The cell said "compile" on iOS. A number drawn on one screen proves nothing about a comparison, so the assertion is
/// the pair: the digits on this screen, with the spaces taken out, equal one of the numbers the other core's
/// `safetyNumbers` gives for this account's devices.
final class SafetyRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testTheDetailsScreenShowsTheSameNumberTheOtherAccountComputes() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "sn\(stamp)"
        let other = "sm\(stamp)"

        try registerOnly(server: server, name: other)
        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
        }

        let app = XCUIApplication()
        try signUp(app, name: me)

        step("start a chat with the other person") {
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
        XCTAssertTrue(app.navigationBars.staticTexts[other].waitForExistence(timeout: 30), "the chat with \(other) never opened")
        // A message is what makes each side fetch and pin the other's device keys; without one neither core has a number
        // to show for the other (found by the first run: the other core knew no device of this one). The other account
        // writes first, and this side answers, so both have pinned the other before the details screen is read.
        try step("have the other account write") {
            let theirChat = try second.openChat(username: me)
            _ = try second.send(chatId: theirChat, content: "hello \(stamp)", replyTo: nil)
        }
        step("see it arrive and answer") {
            XCTAssertTrue(app.staticTexts["hello \(stamp)"].waitForExistence(timeout: 60), "the other account's message never arrived")
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            field.typeText("hi \(stamp)\n")
            XCTAssertTrue(app.staticTexts["hi \(stamp)"].waitForExistence(timeout: 30), "the message never appeared")
        }
        step("open the details screen") {
            let details = app.navigationBars.buttons["details"]
            XCTAssertTrue(details.waitForExistence(timeout: 20), "the chat offered no details button")
            details.tap()
        }

        // The screen groups the digits in fives with a space between, so that is the string to look for. Enumerating
        // every static text by index was the first try and failed with "No matches found for Element at index 11" when the
        // list changed under the query; a query for the exact grouped number does not.
        func grouped(_ number: String) -> String {
            var out: [String] = []
            var rest = Substring(number.filter { $0.isNumber })
            while !rest.isEmpty { out.append(String(rest.prefix(5))); rest = rest.dropFirst(5) }
            return out.joined(separator: " ")
        }
        let theirs = second.safetyNumbers(username: me).map { grouped($0.number) }
        print("SAFETY-OTHER \(theirs)")
        step("see a number this screen shares with the other account") {
            XCTAssertFalse(theirs.isEmpty, "the other account knows no device of this one, so there is no pair to compare")
            let deadline = Date().addingTimeInterval(40)
            var matched = false
            while Date() < deadline && !matched {
                matched = theirs.contains { app.staticTexts[$0].exists }
                if !matched { usleep(500_000) }
            }
            XCTAssertTrue(matched, "no number on the details screen matches the one the other account computes for this device")
        }
        try writeFrame("safety-\(stamp)")
        // The scenes that run after this one sign in themselves; this one leaves the simulator signed out like the rest.
        app.navigationBars.buttons.element(boundBy: 0).tap()
        app.navigationBars.buttons.element(boundBy: 0).tap()
        signOutIfSignedIn(app)
    }
}
