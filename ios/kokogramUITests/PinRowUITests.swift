import XCTest

/// Pin, mute and archive a chat on a simulator: the three switches in the details screen and what the chat list does
/// with each. Pinned puts the row at the top with the word "pinned", muted writes "muted" beside the preview, and
/// archived takes the chat out of the list into the "Archived (1)" row.
final class PinRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testPinningMutingAndArchivingFromTheDetailsScreen() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "pn\(stamp)"
        let other = "pm\(stamp)"

        try registerOnly(server: server, name: other)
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

        func openDetails() {
            let details = app.navigationBars.buttons["details"]
            XCTAssertTrue(details.waitForExistence(timeout: 20), "the chat offered no details button")
            details.tap()
        }
        func flip(_ which: Int, to on: String, named name: String) {
            let sw = app.switches.element(boundBy: which)
            XCTAssertTrue(sw.waitForExistence(timeout: 20), "the details screen offered no \(name) switch")
            sw.tap()
            let deadline = Date().addingTimeInterval(30)
            while Date() < deadline && (sw.value as? String) != on { usleep(500_000) }
            XCTAssertEqual(sw.value as? String, on, "the \(name) switch did not take")
        }

        step("pin and mute it") {
            openDetails()
            flip(0, to: "1", named: "pinned")
            flip(1, to: "1", named: "muted")
        }
        step("back to the chat list") {
            app.navigationBars.buttons.element(boundBy: 0).tap()
            app.navigationBars.buttons.element(boundBy: 0).tap()
        }
        step("see it pinned and muted in the list") {
            XCTAssertTrue(app.staticTexts["pinned"].waitForExistence(timeout: 30), "the chat list does not say the chat is pinned")
            XCTAssertTrue(app.staticTexts["muted"].waitForExistence(timeout: 10), "the chat list does not say the chat is muted")
        }
        step("archive it from the details screen") {
            let row = app.cells.staticTexts[other].firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 20), "the chat row was gone before archiving")
            row.tap()
            openDetails()
            flip(2, to: "1", named: "archived")
            app.navigationBars.buttons.element(boundBy: 0).tap()
            app.navigationBars.buttons.element(boundBy: 0).tap()
        }
        step("see it out of the list and counted") {
            XCTAssertTrue(app.staticTexts["Archived (1)"].waitForExistence(timeout: 30),
                          "the archived chat is not under an Archived (1) row")
            XCTAssertFalse(app.cells.staticTexts[other].exists, "the archived chat is still in the main list")
        }
        try writeFrame("pinned-\(stamp)")
        signOutIfSignedIn(app)
    }
}
