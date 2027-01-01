import XCTest

/// Read receipts, sending: opening a chat that has a new message in it tells the other account that it was read.
///
/// The cell said "compile" on iOS. The receipt is the half a picture cannot show - a missing one looks the same as one
/// that was never asked for - so the assertion is on the other account's core: its `peerRead` for the chat has to move
/// to the id of the message it sent, and the frame shows the chat that was read.
final class ReceiptRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    func testReadingAChatSendsTheReceipt() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "rr\(stamp)"
        let other = "rx\(stamp)"
        let ping = "receipt ping \(stamp)"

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

        // The other account on a device of its own, and the message whose reading is the thing under test.
        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        var theirChat: Int64 = 0
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
            theirChat = try second.openChat(username: me)
        }
        try step("have them write") {
            _ = try second.send(chatId: theirChat, content: ping, replyTo: nil)
        }
        step("see it arrive here") {
            XCTAssertTrue(app.staticTexts[ping].waitForExistence(timeout: 90), "the message never arrived in the open chat")
        }
        step("see the receipt reach the other account") {
            let sentThere = second.cached(chatId: theirChat, before: nil, limit: 50).first { $0.content == ping }?.id ?? 0
            XCTAssertNotEqual(sentThere, 0, "the other account does not hold the message it just sent")
            let deadline = Date().addingTimeInterval(60)
            var receipt: Int64? = nil
            while Date() < deadline && receipt == nil {
                receipt = second.peerRead(chatId: theirChat)
                if receipt == nil { usleep(500_000) }
            }
            XCTAssertNotNil(receipt, "the other account was never told its message was read")
            XCTAssertEqual(receipt, sentThere, "the receipt names \(String(describing: receipt)) and the message they sent is \(sentThere)")
        }
        try writeFrame("receipt-sent-\(stamp)")
    }
}
