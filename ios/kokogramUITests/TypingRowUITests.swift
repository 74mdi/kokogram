import XCTest

/// The typing line, driven by the other account rather than seeded.
///
/// `docs/features.md` called this "compile" on iOS because nothing had ever driven it: `ChatViewController` shows
/// "<name> is typing" on the core's typing event and clears it with a five second timer, because the server never says
/// "stopped". This is the missing half - a second core signs in on a device of its own and says it is typing in this chat,
/// and the screen has to show the line and then lose it by itself.
///
/// Two frames, because the claim has two halves: the line is there, and the line goes.
final class TypingRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testTheOtherPersonsTypingShowsAndThenClearsItself() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "ty\(stamp)"
        let other = "tx\(stamp)"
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
        XCTAssertTrue(app.navigationBars.staticTexts[other].waitForExistence(timeout: 30),
                      "the chat with \(other) never opened")

        // The other person on a device of their own, in a chat with this account.
        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        var theirChat: Int64 = 0
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
            theirChat = try second.openChat(username: me)
        }
        // They type. Nothing on this phone is touched from here, and the signal is repeated rather than sent once: a single
        // frame that went out while the second core's connection was still settling is a frame that went nowhere, and the
        // line clears five seconds after the last one, so one signal would leave this scene waiting on nothing. The core
        // keeps one frame per chat every three seconds, so repeating it costs nothing.
        let line = app.staticTexts["\(other) is typing"]
        try step("have them type") {
            let deadline = Date().addingTimeInterval(40)
            while Date() < deadline && !line.exists {
                second.typing(chatId: theirChat)
                usleep(1_000_000)
            }
        }
        step("see the line") {
            XCTAssertTrue(line.waitForExistence(timeout: 10), "the other person typed and this screen said nothing")
        }
        try writeFrame("typing-shown-\(stamp)")

        // And it goes by itself: the app owns the window, five seconds after the last signal.
        step("see the line go by itself") {
            let deadline = Date().addingTimeInterval(25)
            while Date() < deadline && line.exists { usleep(200_000) }
            XCTAssertFalse(line.exists, "the typing line was still there twenty-five seconds after the last signal")
        }
        try writeFrame("typing-cleared-\(stamp)")
    }
}
