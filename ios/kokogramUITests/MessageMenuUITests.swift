import XCTest

/// Reply, edit and delete on a simulator, each asserted for what it means on the receiving side.
///
/// The three share one menu and three different meanings, and the meanings are where the bugs are: a reply that arrives as
/// an ordinary message, an edit that arrives as a second message, a delete that only marks the row on the phone that did it.
/// So each step checks the other account's core for the *meaning*, not for the arrival:
///
/// - the reply's `replyTo` is the id of the message it answers;
/// - the edit leaves one message holding the new text, with the old text gone rather than beside it;
/// - the delete leaves the message marked deleted in the other core, not merely missing from this screen.
final class MessageMenuUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    private func tapMessage(_ app: XCUIApplication, _ text: String) {
        let row = app.staticTexts[text].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 30), "the message \(text) is not on the screen to be tapped")
        row.tap()
    }

    private func menuItem(_ app: XCUIApplication, _ title: String) -> XCUIElement {
        // UIMenuController items surface as menu items on the simulator; the fallback is the same title as a button, because
        // iOS has moved this menu around across versions and a scene that only knows one shape fails on the other.
        let asMenu = app.menuItems[title]
        if asMenu.waitForExistence(timeout: 5) { return asMenu }
        return app.buttons[title]
    }

    func testReplyEditAndDeleteMeanTheRightThingOnTheOtherSide() throws {
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let me = "mm\(stamp)"
        let other = "nn\(stamp)"
        let original = "original \(stamp)"
        let reply = "a reply \(stamp)"
        let edited = "edited text \(stamp)"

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

        step("send the message the others act on") {
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            field.typeText("\(original)\n")
            XCTAssertTrue(app.staticTexts[original].waitForExistence(timeout: 30), "the message never appeared")
        }

        // The other account on a device of its own, and the id this app's message got there.
        let second = try KokogramCore.open(dataDir: nil, persistToken: false)
        var theirChat: Int64 = 0
        try step("sign the other person in on a device of their own") {
            try second.signIn(server: server, username: other, password: "password123", register: false, device: "second")
            theirChat = try second.openChat(username: me)
        }
        var originalThere: Int64 = 0
        var replyThere: Int64 = 0
        step("see it arrive there") {
            let deadline = Date().addingTimeInterval(60)
            while Date() < deadline && originalThere == 0 {
                originalThere = second.cached(chatId: theirChat, before: nil, limit: 50)
                    .first { $0.content == original && !$0.deleted }?.id ?? 0
                if originalThere == 0 { usleep(500_000) }
            }
            XCTAssertNotEqual(originalThere, 0, "the original never reached the other account")
        }

        // Reply. What matters is the parent it carries.
        step("reply to it") {
            tapMessage(app, original)
            menuItem(app, "reply").tap()
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 10), "the composer was gone after choosing reply")
            field.typeText("\(reply)\n")
            XCTAssertTrue(app.staticTexts[reply].waitForExistence(timeout: 30), "the reply never appeared here")
        }
        step("see the reply arrive as a reply") {
            let deadline = Date().addingTimeInterval(60)
            var answered: FfiMessage? = nil
            while Date() < deadline && answered == nil {
                answered = second.cached(chatId: theirChat, before: nil, limit: 50).first { $0.content == reply && !$0.deleted }
                if answered == nil { usleep(500_000) }
            }
            XCTAssertNotNil(answered, "the reply never reached the other account")
            XCTAssertEqual(answered?.replyTo, originalThere,
                           "the reply arrived as an ordinary message: its replyTo is \(String(describing: answered?.replyTo)) and the message it answers is \(originalThere)")
            replyThere = answered?.id ?? 0
        }
        try writeFrame("menu-reply-\(stamp)")

        // Edit. What matters is that there is still one message, holding the new text.
        step("edit the reply") {
            tapMessage(app, reply)
            menuItem(app, "edit").tap()
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 10), "the composer was gone after choosing edit")
            field.tap()
            // Clear whatever the editor was seeded with, then write the new words.
            let seeded = (field.value as? String) ?? ""
            field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: seeded.count + 2))
            field.typeText("\(edited)\n")
            XCTAssertTrue(app.staticTexts[edited].waitForExistence(timeout: 30), "the edited text never appeared here")
        }
        step("see one message holding the new text there") {
            let deadline = Date().addingTimeInterval(60)
            var nowEdited = false
            var stale = true
            while Date() < deadline && !(nowEdited && !stale) {
                let rows = second.cached(chatId: theirChat, before: nil, limit: 50)
                nowEdited = rows.contains { $0.content == edited && !$0.deleted }
                stale = rows.contains { $0.content == reply && !$0.deleted }
                if !(nowEdited && !stale) { usleep(500_000) }
            }
            XCTAssertTrue(nowEdited, "the new text never reached the other account")
            XCTAssertFalse(stale, "the old text is still there as its own message: the edit arrived as a second message rather than as a change")
        }
        try writeFrame("menu-edited-\(stamp)")

        // Delete. What matters is that the other side sees it deleted, not that it vanished from this screen.
        step("delete the edited message") {
            tapMessage(app, edited)
            menuItem(app, "delete").tap()
            // The delete is held for five seconds so a mistap can be taken back, and the core sends nothing until it lands.
            // The first run of this scene slept six seconds and then failed on the *other* side, which left two possible
            // causes that look identical from there: the delete never happened here, or it happened here and did not travel.
            // So this asserts the local half first - the row is gone from this screen - and only then looks across.
            let deadline = Date().addingTimeInterval(30)
            while Date() < deadline && app.staticTexts[edited].exists { usleep(500_000) }
            XCTAssertFalse(app.staticTexts[edited].exists,
                           "the message is still on this screen after the hold: the delete did not happen here, so nothing was sent")
        }
        step("see it deleted there") {
            // The row there is the one that held the edited words: its id is the one the reply arrived as. Its words are
            // cleared when it is deleted, so the assertion is the id and the mark, not the text - a row whose text is
            // simply missing is also what a message that never arrived looks like.
            let deadline = Date().addingTimeInterval(60)
            var gone = false
            while Date() < deadline && !gone {
                let rows = second.cached(chatId: theirChat, before: nil, limit: 50)
                gone = rows.contains { $0.id == replyThere && $0.deleted }
                    && !rows.contains { $0.content == edited && !$0.deleted }
                if !gone { usleep(500_000) }
            }
            XCTAssertTrue(gone, "the other account still holds the message as live: a delete that only marks it here is not a delete")
        }
        try writeFrame("menu-deleted-\(stamp)")
    }
}
