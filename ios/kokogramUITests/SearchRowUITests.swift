import XCTest

/// Search in a chat on a simulator: the search button asks for words, and the thread then shows only the messages that
/// hold them - the other message in the chat is gone from the screen until the search is cleared.
final class SearchRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testSearchingAChatShowsOnlyWhatMatches() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "sr\(stamp)"
        let other = "ss\(stamp)"
        let hit = "alpha needle \(stamp)"
        let miss = "beta other \(stamp)"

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

        step("write two messages") {
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            if !app.keyboards.firstMatch.waitForExistence(timeout: 3) { field.tap() }
            field.typeText("\(hit)\n")
            XCTAssertTrue(app.staticTexts[hit].waitForExistence(timeout: 30), "the first message never appeared")
            field.typeText("\(miss)\n")
            XCTAssertTrue(app.staticTexts[miss].waitForExistence(timeout: 30), "the second message never appeared")
        }
        step("search for the word in one of them") {
            let search = app.navigationBars.buttons["search"]
            XCTAssertTrue(search.waitForExistence(timeout: 20), "the chat offered no search button")
            search.tap()
            let alert = app.alerts.firstMatch
            XCTAssertTrue(alert.waitForExistence(timeout: 10), "the search button opened no alert")
            let words = alert.textFields.firstMatch
            XCTAssertTrue(words.waitForExistence(timeout: 10), "the search alert had no field")
            words.tap()
            words.typeText("needle")
            alert.buttons["search"].tap()
        }
        step("see only the matching message") {
            XCTAssertTrue(app.staticTexts[hit].waitForExistence(timeout: 30), "the matching message is not in the results")
        }
        // The frame before the negative assertion: a red says what was on screen, not only that something was.
        try writeFrame("search-\(stamp)")
        step("and not the other one") {
            XCTAssertFalse(app.staticTexts[miss].exists, "a message that does not hold the word is still in the results")
        }
        signOutIfSignedIn(app)
    }
}
