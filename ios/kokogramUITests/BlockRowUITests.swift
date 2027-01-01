import XCTest

/// Block a person on a simulator, asserted where it matters: the server refuses the blocked account's message.
///
/// The switch lives in the details screen and follows what the call did rather than the tap, so the first half is that it
/// stays on. The claim is the second half: a message the blocked account sends is refused - the other core's outbox row
/// ends failed, which is the server's answer and not a string on a screen.
final class BlockRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testBlockingFromDetailsStopsTheOtherPersonsMessage() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "bk\(stamp)"
        let other = "bl\(stamp)"
        let blocked = "blocked on purpose \(stamp)"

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

        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        var theirChat: Int64 = 0
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
            theirChat = try second.openChat(username: me)
        }

        step("open the details screen") {
            let details = app.navigationBars.buttons["details"]
            XCTAssertTrue(details.waitForExistence(timeout: 20), "the chat offered no details button")
            details.tap()
        }
        // The switches are pinned, muted, archived, blocked in that order; the blocked one is the fourth.
        let blockSwitch = app.switches.element(boundBy: 3)
        step("block the person from the switch") {
            XCTAssertTrue(blockSwitch.waitForExistence(timeout: 20), "the details screen offered no block switch")
            XCTAssertEqual(blockSwitch.value as? String, "0", "the block switch started on")
            blockSwitch.tap()
            // The switch follows what the server said, not the tap: a failed call puts it back.
            let deadline = Date().addingTimeInterval(30)
            while Date() < deadline && (blockSwitch.value as? String) != "1" { usleep(500_000) }
            XCTAssertEqual(blockSwitch.value as? String, "1", "the block switch did not stay on: the server did not take the block")
        }
        step("back to the chat") {
            app.navigationBars.buttons.element(boundBy: 0).tap()
        }
        step("see the composer closed to them") {
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the chat had no composer")
            XCTAssertFalse(field.isEnabled, "the composer is open to a person this account blocked")
            XCTAssertEqual(field.placeholderValue, "you blocked \(other)", "the closed composer does not say why")
        }
        try step("have them write into the blocked chat") {
            _ = try second.send(chatId: theirChat, content: blocked, replyTo: nil)
        }
        step("see the server refuse them") {
            let deadline = Date().addingTimeInterval(60)
            var refused = false
            while Date() < deadline && !refused {
                refused = second.outbox(chatId: theirChat).contains { $0.content == blocked && $0.failed }
                if !refused { usleep(500_000) }
            }
            XCTAssertTrue(refused, "the blocked account's message was not refused: the block did not reach the server")
        }
        try writeFrame("blocked-\(stamp)")
        // This scene runs before FirstRunNoticeUITests, which expects the sign-in form: a scene that leaves the app signed
        // in makes the next test fail at its first assertion for the state this one left.
        app.navigationBars.buttons.element(boundBy: 0).tap()
        signOutIfSignedIn(app)
    }
}
