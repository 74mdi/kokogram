import XCTest

/// Search in a chat on a simulator: the search button asks for words, and the thread then shows only the messages that
/// hold them - the other message in the chat is gone from the screen until the search is cleared.
///
/// The two messages are written by the other account's own core, not typed into this phone's composer. A message typed
/// here lives in the outbox until the server has taken it, and the search reads the history: the first version of this
/// scene typed both messages and searched in the same second, so it was testing which side of that line the phone
/// happened to be on. Run 53184724130 searched while both were still queued, found nothing, and failed at "the matching
/// message is not in the results" - true of the history, untrue of the app. A message that has arrived from the other
/// account is in the history by definition, so the scene no longer depends on that timing.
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

        // The other account on a device of its own. What it sends is in this phone's history when it is on screen, which
        // is the state a search is asked in.
        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        var theirChat: Int64 = 0
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
            theirChat = try second.openChat(username: me)
        }
        try step("have them say two things, one holding the word") {
            _ = try second.send(chatId: theirChat, content: hit, replyTo: nil)
            _ = try second.send(chatId: theirChat, content: miss, replyTo: nil)
        }
        step("see both arrive without touching this phone") {
            XCTAssertTrue(app.staticTexts[hit].waitForExistence(timeout: 90), "the message holding the word never arrived")
            XCTAssertTrue(app.staticTexts[miss].waitForExistence(timeout: 90), "the second message never arrived")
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
        // The frame before either assertion: a red has to show the screen it is talking about, and the first version of
        // this scene failed with no picture at all because the frame came after the assertion that failed. The alert has
        // to be gone first - a frame of the search sheet is not a frame of the results.
        let gone = Date().addingTimeInterval(15)
        while Date() < gone && app.alerts.firstMatch.exists { usleep(200_000) }
        XCTAssertFalse(app.alerts.firstMatch.exists, "the search sheet never closed, so there were no results to photograph")
        try writeFrame("search-asked-\(stamp)")
        step("see only the matching message") {
            XCTAssertTrue(app.staticTexts[hit].waitForExistence(timeout: 30), "the matching message is not in the results")
        }
        try writeFrame("search-\(stamp)")
        step("and not the other one") {
            XCTAssertFalse(app.staticTexts[miss].exists, "a message that does not hold the word is still in the results")
        }
        signOutIfSignedIn(app)
    }
}
