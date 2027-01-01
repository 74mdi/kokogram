import XCTest

/// A message out and a message in, on a simulator, with a second account on a device of its own.
///
/// `docs/features.md` called text messages "compile" on iOS - the app has the composer, the row and the core, and nothing had
/// ever driven them together. This is the first thing a person does with the app, so it is the first cell taken.
///
/// Two frames, and the assertion that makes them worth something: the words this app sends have to be in the other account's
/// core, and the words it sends have to appear here without this phone being touched.
final class TextRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testAMessageGoesOutAndOneArrives() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "ms\(stamp)"
        let other = "mx\(stamp)"
        let out = "sent from ios \(stamp)"
        let back = "sent from the other device \(stamp)"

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

        step("type and send") {
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            field.typeText("\(out)\n")
        }
        step("see it in the thread") {
            XCTAssertTrue(app.staticTexts[out].waitForExistence(timeout: 30), "the message this app just sent is not on its own screen")
        }
        try writeFrame("text-sent-\(stamp)")

        // The other account on a device of its own: it has to hold the words, and it is the one that answers.
        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        var theirChat: Int64 = 0
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
            theirChat = try second.openChat(username: me)
        }
        step("see the words arrive in the other account") {
            let deadline = Date().addingTimeInterval(60)
            var arrived = false
            while Date() < deadline && !arrived {
                arrived = second.cached(chatId: theirChat, before: nil, limit: 50).contains { $0.content == out }
                if !arrived { usleep(500_000) }
            }
            XCTAssertTrue(arrived, "the other account's core never held the message this app sent")
        }

        try step("have them answer") {
            _ = try second.send(chatId: theirChat, content: back, replyTo: nil)
        }
        step("see the answer arrive without touching this phone") {
            XCTAssertTrue(app.staticTexts[back].waitForExistence(timeout: 90), "the answer never appeared in this chat")
        }
        try writeFrame("text-received-\(stamp)")
    }
}
