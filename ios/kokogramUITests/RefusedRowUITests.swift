import XCTest

/// A refusal the server actually made, rather than one a fixture wrote.
///
/// Every other scene in this bundle builds the state it photographs. This one does not: the other account blocks this one, this
/// one sends a message, and the server answers "forbidden". That is a path a person can hit - block someone, or be blocked by
/// them, and the composer stays open - and the sentence on the screen is the core's mapping of the server's code, not a string
/// a test put there.
///
/// Two frames: the refusal as the app shows it, and the row afterwards. The app records the refusal it received in the file the
/// workflow reads beside the frames, so the run can say the sentence came from the core rather than from the test.
final class RefusedRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testAServerRefusalReachesTheScreenInTheCoresWords() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "rf\(stamp)"
        let other = "rb\(stamp)"

        // The other account exists and has a device, so this device can encrypt to it and the server is the thing that
        // refuses. A peer with no device would be refused by the queue before anything was sent, which is a different state.
        try registerOnly(server: server, name: other)
        // Held for the whole test: the core it stands for has to stay alive while this account sends.
        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
        }

        let app = XCUIApplication()
        try signUp(app, name: me)

        step("start a chat with the person who blocked us") {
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
        // The block happens here, with the chat already open, because that is the path a person takes: the conversation
        // exists, the other person blocks them, and they send into it. Blocking first and then opening the chat is a
        // different sequence, and one the server refuses at the door.
        try step("have them block this account") {
            try second.block(username: me)
        }
        step("send the message the server will refuse") {
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            field.typeText("refused on purpose \(stamp)\n")
        }

        // The app's own alert, carrying the core's sentence. XCTest dismisses an app's alert as an interruption on the next
        // query, so it is waited for as an alert and read before anything else is asked of the app.
        // The queue-seal notice can be in front of the chat at this point; it is answered so the alert read below is the
        // one the refusal put there.
        let early = notice(app, timeout: 3)
        // The refusal alert can be the one on screen by now, and it has no "later": tapping a button that is not there fails
        // the test with a message about the tap rather than about the scene.
        if early.exists && early.buttons["later"].exists { early.buttons["later"].tap() }

        let refusal = app.alerts.firstMatch
        step("see the refusal") {
            XCTAssertTrue(refusal.waitForExistence(timeout: 90), "the server refused and the app said nothing about it")
        }
        let said = noticeText(refusal).joined(separator: " | ")
        // The sentence the core delivered, whole, and the same one Android's scene asserts. It is the server's own: the
        // refusal lands while the queue fetches the peer's devices, before an envelope is sent, so what reaches the screen is
        // the server's sentence for a block. The core passes it through because it is written for a person - a database
        // string on the same path does not get through (`prep_sentence`).
        XCTAssertTrue(said.contains("you cannot message this person"), "the refusal read \"\(said)\"")
        try writeFrame("refused-server-\(stamp)")

        refusal.buttons["ok"].tap()

        // And the row itself, which can only say that it was not sent.
        step("see the row say it was not sent") {
            XCTAssertTrue(app.staticTexts["not sent, tap to try again"].waitForExistence(timeout: 30),
                          "the row did not say it was not sent; the screen said \(app.staticTexts.allElementsBoundByIndex.map { $0.label }.filter { !$0.isEmpty })")
        }
        try writeFrame("refused-row-\(stamp)")
    }
}
