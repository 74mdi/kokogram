import XCTest

/// The row for a message this file could not record a preparation for, and the row from a file that predates the fact.
///
/// Two states, two sentences, and neither of them is a guess. A row the flush tried to prepare and could not record says
/// "could not be prepared" and can be taken away; a row written before the app knew the difference says "sending" and
/// offers nothing, exactly as it did before. The frames are the evidence: the state on the screen, the row gone once the
/// swipe takes it, and the older row still saying what it always said.
///
/// The state is built by the fixture (`-seed-prep-fixture`), not by breaking a write: a fixture that had to damage the disk to make
/// the state would be photographing its own damage rather than the row a person meets.
final class UnpreparedRowUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    private let seeded = "the words that never got sealed"
    private let unprepared = "could not confirm it was prepared"

    /// A chat with someone who has no device, one message that will wait, then the launch under test with the fixture
    /// seeded into that chat in the state this run is about.
    private func chatWithTheSeededState(_ prep: String) throws -> (app: XCUIApplication, other: String, stamp: String) {
        // A String, not the Substring `suffix` returns: it is handed back out of this helper and interpolated into frame
        // names, and the compiler is the only thing that would notice the difference.
        let stamp = String(String(Int(Date().timeIntervalSince1970)).suffix(7))
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let other = "up\(stamp)"
        // Someone who has never opened Kokogram on a device: the queue cannot reach them, so the chat stays and nothing
        // the fixture seeds into it can be sent away before it is photographed.
        try registerOnly(server: server, name: other)

        let app = XCUIApplication()
        try signUp(app, name: "ur\(stamp)")

        step("start a chat with the person who has no device") {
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
        step("send a message that will wait") {
            let field = app.textFields.firstMatch
            XCTAssertTrue(field.waitForExistence(timeout: 20), "the composer was not there to type in")
            field.tap()
            field.typeText("queued before the seal \(stamp)\n")
        }
        XCTAssertTrue(app.navigationBars.staticTexts[other].waitForExistence(timeout: 30),
                      "the chat with \(other) never opened, so there was no chat to seed into")

        // The launch under test: the same account, the fixture in this chat, in the state this run is about.
        app.terminate()
        app.launchArguments = ["-seed-unsealed-queue-in", other, "-seed-prep-fixture", prep]
        app.launch()
        clearSystemAlerts()

        // The seeded row leaves the queue unsealed, so the queue-seal notice is on screen first. It is answered here
        // rather than waited out: this run is about the row, and an alert in front of the chat would hide it.
        let alert = notice(app, timeout: 90)
        if alert.exists { alert.buttons["later"].tap() }

        step("reach the chat list again") {
            XCTAssertTrue(waitForChatList(app), "the chat list never came back after the seeded launch")
        }
        step("open the chat again") {
            let row = app.cells.staticTexts[other].firstMatch
            XCTAssertTrue(row.waitForExistence(timeout: 30), "the chat list never showed a row for \(other) after the relaunch")
            row.tap()
        }
        return (app, other, stamp)
    }

    /// The row this release adds, and the swipe that takes it away.
    func testARowThisFileCouldNotPrepareSaysSoAndTheSwipeTakesItAway() throws {
        let (app, _, stamp) = try chatWithTheSeededState("unprepared")

        let row = app.staticTexts[seeded]
        step("see the seeded row") {
            XCTAssertTrue(row.waitForExistence(timeout: 60), "the seeded row never appeared in the chat")
        }
        // The words the other two clients carry, and not the promise a waiting row makes.
        XCTAssertTrue(app.staticTexts[unprepared].waitForExistence(timeout: 30),
                      "the row did not say \(unprepared); the screen said \(app.staticTexts.allElementsBoundByIndex.map { $0.label }.filter { !$0.isEmpty })")
        // The seeded row's own cell, not the whole chat: the message typed before the relaunch is genuinely waiting for
        // that peer, so its sentence is the right one there and a chat-wide check would be asking the wrong question.
        let seededCell = app.cells.containing(.staticText, identifier: seeded).firstMatch
        XCTAssertTrue(seededCell.exists, "the seeded row was not in a cell")
        XCTAssertFalse(seededCell.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "this will go when")).firstMatch.exists,
                       "an unprepared row must not promise anything about the other person's device")
        try writeFrame("unprepared-row-shown-\(stamp)")

        step("swipe the row") {
            let cell = app.cells.containing(.staticText, identifier: seeded).firstMatch
            XCTAssertTrue(cell.exists, "the seeded row was not in a cell")
            cell.swipeLeft()
        }
        step("take it away") {
            let discard = app.buttons["discard"]
            XCTAssertTrue(discard.waitForExistence(timeout: 10), "the swipe offered no discard, so the row cannot be removed")
            discard.tap()
        }
        step("see the row gone") {
            let gone = app.staticTexts[seeded]
            let deadline = Date().addingTimeInterval(30)
            while Date() < deadline && gone.exists { usleep(300_000) }
            XCTAssertFalse(gone.exists, "the row was still there after discard")
        }
        try writeFrame("unprepared-row-discarded-\(stamp)")
    }

    /// The row a file wrote before the app could tell the difference: it still says what it always said, and offers nothing.
    func testARowFromAnOlderFileStillSaysSendingAndOffersNothing() throws {
        let (app, _, stamp) = try chatWithTheSeededState("unknown")

        let row = app.staticTexts[seeded]
        step("see the seeded row") {
            XCTAssertTrue(row.waitForExistence(timeout: 60), "the seeded row never appeared in the chat")
        }
        XCTAssertTrue(app.staticTexts["sending"].waitForExistence(timeout: 30),
                      "a row from an older file did not say sending; the screen said \(app.staticTexts.allElementsBoundByIndex.map { $0.label }.filter { !$0.isEmpty })")
        XCTAssertFalse(app.staticTexts[unprepared].exists, "a row from an older file must not be given a state it never had")
        try writeFrame("unknown-row-shown-\(stamp)")

        // And it offers nothing: the swipe is the app's own gesture, and it must not reveal a discard for a row that has
        // not been shown to be stuck.
        let cell = app.cells.containing(.staticText, identifier: seeded).firstMatch
        XCTAssertTrue(cell.exists, "the seeded row was not in a cell")
        cell.swipeLeft()
        XCTAssertFalse(app.buttons["discard"].waitForExistence(timeout: 3), "a row that only says sending offered a discard")
        try writeFrame("unknown-row-swiped-\(stamp)")
    }
}
