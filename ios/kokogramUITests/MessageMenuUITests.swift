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
            // A tap that did not take focus makes typeText fail with "Neither element nor any descendant has keyboard
            // focus" - one run died there. The keyboard being up is what says the field has the focus; ask again if not.
            if !app.keyboards.firstMatch.waitForExistence(timeout: 3) { field.tap() }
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
        //
        // The hold lives in the view, and a view's timer dies with the view: a cell recycled by a scroll is the way a
        // person would find that out. So the thread is made long enough to scroll, the row is scrolled out of sight
        // while the five seconds run, and it has to be deleted all the same.
        try step("fill the thread so the held row can be scrolled out of sight") {
            for i in 0..<12 { _ = try second.send(chatId: theirChat, content: "filler \(i) \(stamp)", replyTo: nil) }
            XCTAssertTrue(app.staticTexts["filler 11 \(stamp)"].waitForExistence(timeout: 60),
                          "the filler never reached this screen, so the thread is too short to scroll")
        }
        step("delete the edited message, its row scrolled out of sight during the hold") {
            // Back to the top of the thread, where the edited row is once the filler is below it. count and a
            // coordinate drag, never exists or isHittable on a row that is moving: either asks XCUITest for the
            // element's hit point, and a half-visible row has none ("Failed to determine hittability").
            let table = app.tables.firstMatch
            let up = (table.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.15)),
                      table.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.75)))
            let top = app.staticTexts.matching(NSPredicate(format: "label == %@", original))
            for _ in 0..<10 where top.count == 0 { up.0.press(forDuration: 0.05, thenDragTo: up.1) }
            XCTAssertGreaterThan(top.count, 0, "the thread never scrolled back to its first message")
            let row = app.staticTexts[edited].firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 10), "the edited message was not on the screen to delete")
            row.tap()
            menuItem(app, "delete").tap()
            // Out of sight while the hold runs. A drag by coordinates, not swipeUp(): the swipe did not move this table
            // on one run (four of them, and the row was still on screen), and a gesture that may do nothing cannot be
            // the thing that puts the row out of sight.
            let down = (up.1, up.0)
            let here = app.staticTexts.matching(NSPredicate(format: "label == %@", edited))
            for _ in 0..<8 where here.count > 0 { down.0.press(forDuration: 0.05, thenDragTo: down.1) }
            XCTAssertEqual(here.count, 0, "the row never left the screen, so the scroll proved nothing about the hold")
            // The five seconds pass here, with the row out of sight.
            Thread.sleep(forTimeInterval: 8)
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
        // The model assertion above comes first: it is the claim. The screen is checked after it, so a failure here
        // names the app rather than the query.
        step("see the tombstone here after the hold") {
            let table = app.tables.firstMatch
            let up = (table.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.15)),
                      table.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.75)))
            let here = app.staticTexts.matching(NSPredicate(format: "label == %@", edited))
            for _ in 0..<8 where here.count == 0 { up.0.press(forDuration: 0.05, thenDragTo: up.1) }
            XCTAssertEqual(here.count, 0,
                           "the message is still on this screen after the hold: the delete did not happen here")
            XCTAssertTrue(app.staticTexts["message deleted"].waitForExistence(timeout: 5),
                          "the row is gone but nothing says it was deleted: a message that vanished is not a tombstone")
        }
        try writeFrame("menu-deleted-\(stamp)")
    }
}
