import XCTest

/// The line a device shows when it cannot confirm its queue is sealed at rest, driven through the real app on a simulator.
///
/// The state is seeded by a debug-only launch argument (`SeededQueue`), and that is the one thing it does: a queued message
/// written the way a build before the seal wrote it, and a disk that refuses the rewrite. The app decides what to say about
/// it, and says it through the same path a device that came from an older build reaches - the core's own answer.
///
/// Two tests, because a notice that can only be seen is not a test: one proves the line appears in the state, the other
/// proves the same app says nothing when the queue is sealed. Without the second, a line that was always on would pass.
///
/// The fixture is seeded on a *second* launch, after the account exists. Seeding before sign-up proved nothing: signing up
/// for a new account wipes the previous account's data, so the seeded row was deleted before the chat list ever asked the
/// core whether its queue was sealed - which is how the first version of this test failed. The second version failed too,
/// and for a plainer reason: the fixture's insert named two columns the outbox does not have and threw away the error, so
/// it seeded nothing and the app was right to stay silent. The app now prints its own answer beside the number of rows it
/// was computed from, and a launch that is not asked to seed clears whatever a previous one left - the refusing trigger
/// used to outlive the test and break the next one.
///
/// A picture from this run is a picture of a DEBUG build with a seeded fixture, and any note that carries it says so.
///
/// The notice is an alert, and XCTest dismisses an app's own alert as an interruption the moment any other query runs
/// against the app: three runs of this scene asked for a label, got an empty screen, and had the app's own queue-check
/// saying `shown=true`. It is waited for as an alert now, read, photographed and dismissed by the test.
final class QueueNoticeUITests: XCTestCase {
    private let wanted = "could not seal the messages this device has not sent yet"

    override func setUp() {
        continueAfterFailure = false
    }

    /// Relaunches the app on the account it already has, so a fixture written at launch survives to be read.
    ///
    /// The relaunch opens on the chat list because the app resumes the session the core restored - the same path a person
    /// takes when they open the app again. Until 2026-12-31 it opened on the sign-in form instead, holding a session it
    /// never looked at, and this test's "reach the chat list" step passed there anyway.
    private func relaunch(_ app: XCUIApplication, seeded: Bool) {
        app.terminate()
        app.launchArguments = seeded ? ["-seed-unsealed-queue"] : []
        app.launch()
    }

    func testADeviceThatCannotSealItsQueueSaysSo() throws {
        let stamp = String(Int(Date().timeIntervalSince1970)).suffix(7)
        let app = XCUIApplication()
        try signUp(app, name: "qn\(stamp)")

        // The seeded row and the refusing trigger go in on this launch, on the account that already exists.
        relaunch(app, seeded: true)
        clearSystemAlerts()

        // The notice is asked for first, before any other query runs against the app. XCTest dismisses an alert presented
        // by the app under test as an interruption on the next query it makes - a chat-list check here would spend the
        // notice before this line could read it, which is exactly what the fourth run did. The alert is also the proof
        // that the relaunch resumed, because only the chat list presents it.
        let alert = notice(app, timeout: 90)
        step("see the line") {
            XCTAssertTrue(alert.exists, "the app never said it could not seal the queue: either the relaunch did not reach the chat list, or the notice was not presented")
            XCTAssertTrue(noticeText(alert).contains { $0.contains(wanted) },
                          "the notice did not carry the words every client says; it said \(noticeText(alert))")
        }

        // The name carries how the state was made, so nobody has to guess from the picture whether a real device could be
        // in it: this one came from a debug build with a seeded fixture.
        try writeFrame("queue-notice-\(stamp)-debug-build-seeded-unsealed-queue")

        // Dismissed by the test, not by an interruption handler that happens to fire first: the alert is the thing this
        // test is about, and it goes away when this test says so.
        alert.buttons["later"].tap()

        // Now that the notice is in hand, the relaunch is checked for what it was meant to do: a list, not the form.
        step("reach the chat list again") {
            XCTAssertTrue(waitForChatList(app), "the chat list never came back")
        }
    }

    /// The notice offers the way to the chat it is about, and takes it.
    ///
    /// The notice names the cure - send or discard the messages - and the row that lets a person do that is inside a chat.
    /// A warning that gives no way to take it gets dismissed, so the notice offers the chat when every unsent message is in
    /// one, and this is the picture of that offer being taken. The chat has to be one the account has, and the row has to
    /// stay queued, which is only true of a chat whose peer has no device: the fixture is seeded into that chat by name, and
    /// refuses to seed at all when the account has no chat with it.
    ///
    /// The frames are named for this test, and separately for offered and opened, so neither can stand in for the other.
    func testCTheNoticeOffersTheChatItIsAbout() throws {
        let stamp = String(Int(Date().timeIntervalSince1970)).suffix(7)
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let other = "no\(stamp)"
        // Someone who has never opened Kokogram on a device: the queue cannot reach them, so a message to them stays queued
        // and the chat stays in this account's list.
        try registerOnly(server: server, name: other)

        let app = XCUIApplication()
        try signUp(app, name: "qo\(stamp)")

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
        // The chat is the one the row goes into, so this is the precondition the fixture needs as well as the state the
        // picture is about.
        XCTAssertTrue(app.navigationBars.staticTexts[other].waitForExistence(timeout: 30),
                      "the chat with \(other) never opened, so there was no chat to seed into")

        // The launch under test: the same account, the fixture seeded into that chat.
        app.terminate()
        // The app's own argument name, typed here because the UI test bundle is a separate module from the app: the
        // fixture it names is compiled out of every release build, and the packaged app's job checks the binary for it.
        app.launchArguments = ["-seed-unsealed-queue-in", other]
        app.launch()
        clearSystemAlerts()

        // Asked for first, before any other query: XCTest dismisses an app's own alert as an interruption on the next
        // query it makes, and the alert is the thing this test reads.
        let alert = notice(app, timeout: 90)
        step("see the notice") {
            XCTAssertTrue(alert.exists, "the app never said it could not seal the queue: either the relaunch did not reach the chat list, or the notice was not presented")
            XCTAssertTrue(noticeText(alert).contains { $0.contains(wanted) },
                          "the notice did not carry the words every client says; it said \(noticeText(alert))")
        }

        let open = alert.buttons["open chat"]
        XCTAssertTrue(open.exists, "the notice offered no way to the chat holding the unsent messages; it offered \(alert.buttons.allElementsBoundByIndex.map { $0.label })")
        try writeFrame("queue-notice-open-chat-offered-\(stamp)")

        step("take the offer") { open.tap() }
        step("see the chat it opened") {
            XCTAssertTrue(app.navigationBars.staticTexts[other].waitForExistence(timeout: 30),
                          "the notice's 'open chat' did not open the chat with \(other)")
        }
        try writeFrame("queue-notice-open-chat-opened-\(stamp)")

        // The fixture goes with this test: a launch that is not asked to seed clears the row and the refusing trigger.
        app.terminate()
        app.launchArguments = []
        app.launch()
        _ = waitForChatList(app, timeout: 30)
    }

    /// The same app, the same flow, no fixture: the queue is sealed, so there is nothing to say and it must say nothing.
    /// This is the test that fails if the line is ever shown by a build whose queue is sealed.
    func testBSealedQueueSaysNothing() throws {
        let stamp = String(Int(Date().timeIntervalSince1970)).suffix(7)
        let app = XCUIApplication()
        try signUp(app, name: "qs\(stamp)")
        relaunch(app, seeded: false)
        step("reach the chat list again") {
            XCTAssertTrue(waitForChatList(app), "the chat list never came back")
        }
        // The list is up, so the notice had its chance to be shown. Twenty seconds is far longer than the same code takes
        // to draw it in the other test, and an alert is what would appear: a label query here would also pass on a notice
        // that had already been dismissed by an interruption handler.
        let alert = notice(app, timeout: 20)
        XCTAssertFalse(alert.exists, "a sealed queue said something, so the line means nothing: \(noticeText(alert))")
    }
}
