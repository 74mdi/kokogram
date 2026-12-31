import XCTest

/// The two frames the fifth run could not take: the queue-seal notice behind the notification permission dialog, and the
/// same notice alone once the dialog is answered.
///
/// It exists because the notice and the permission dialog want the screen at the same moment. The app asks for permission
/// when the chat list first loads, which is exactly when a device coming from an older build would also be told about its
/// queue. The fifth run wrote `QUEUE-SHOWN shown=true` and found nothing for ninety seconds because the dialog was still
/// up, unanswered, from the launch before; the code says the notice waits behind it, and this is the picture that shows it
/// rather than an argument from source.
///
/// A frame's name has no colon in it: the first version was named "(dialog up: true)" and the workflow's artifact upload
/// rejected the whole upload, so the run's other frames went with it.
///
/// It runs first, on a simulator where nothing is installed and the permission has not been decided, and it ends by
/// answering the dialog and dismissing the notice - the scenes after it start in the environment they expect. A test that
/// ended with the dialog up would rebuild the fifth run on purpose.
///
/// Its frames are named for this class, not for the notice: two tests sharing a pattern is a check that can be satisfied by
/// the wrong test's work, which the workflow's frame check was one rename away from.
///
/// Its assertions are only the ones it needs to walk. The frames are its evidence: a photograph that is slightly wrong
/// costs nothing, and a gate that fails costs a run.
final class FirstRunNoticeUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    private func step<T>(_ what: String, _ body: () throws -> T) rethrows -> T {
        do { return try body() } catch { XCTFail("could not \(what): \(error)"); throw error }
    }

    private func frame(_ app: XCUIApplication, _ name: String) throws {
        let shot = XCUIScreen.main.screenshot()
        let attachment = XCTAttachment(screenshot: shot)
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let out = dir.appendingPathComponent("\(name).png")
        try shot.pngRepresentation.write(to: out)
        print("FRAME \(out.path)")
    }

    func testANoticeBehindThePermissionDialogSurvivesIt() throws {
        let stamp = String(Int(Date().timeIntervalSince1970)).suffix(7)
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"
        let app = XCUIApplication()
        app.launchArguments = []
        app.launch()

        // An account, so the second launch has a session to resume and a queue to seed. The permission dialog appears when
        // this first chat list loads and is deliberately left up.
        step("find the sign-in form") {
            XCTAssertTrue(app.textFields.element(boundBy: 0).waitForExistence(timeout: 30), "no server field appeared")
        }
        let fields = app.textFields
        fields.element(boundBy: 0).tap()
        fields.element(boundBy: 0).typeText(server)
        fields.element(boundBy: 1).tap()
        fields.element(boundBy: 1).typeText("fn\(stamp)")
        let secure = app.secureTextFields.element(boundBy: 0)
        secure.tap()
        secure.typeText("password123")
        step("tap create account") {
            let create = app.buttons["create account"]
            XCTAssertTrue(create.waitForExistence(timeout: 10), "no button reading 'create account'")
            create.tap()
        }
        step("pass the recovery gate") {
            let saved = app.switches.firstMatch
            XCTAssertTrue(saved.waitForExistence(timeout: 60), "the recovery phrase screen did not offer its switch")
            saved.tap()
            let cont = app.buttons["Continue"]
            XCTAssertTrue(cont.waitForExistence(timeout: 10), "the recovery gate offered no 'Continue'")
            cont.tap()
        }
        // No query against the app here. A query while the permission dialog is up makes XCTest dismiss it as an
        // interruption, and the dialog being up is the state under test. The dialog belongs to springboard, so asking
        // springboard about it leaves the app alone.
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        if !springboard.buttons["Allow"].waitForExistence(timeout: 30) {
            // Nothing to leave up on this simulator: the app still has to have reached its list for the second launch to
            // resume, so that is checked instead.
            _ = waitForChatList(app)
        }

        // The launch under test: the queue seeded the way an older build left it, and the permission dialog still up from
        // the launch before, which is the state the fifth run was in by accident.
        app.terminate()
        app.launchArguments = ["-seed-unsealed-queue"]
        app.launch()

        let allow = springboard.buttons["Allow"]
        let dialogUp = allow.waitForExistence(timeout: 30)
        // Whatever is in front is what this frame is for: the dialog over the notice, or the notice alone if the dialog
        // had already been answered.
        try frame(app, "first-run-behind-dialog-\(stamp)-dialog-up-\(dialogUp)")

        if dialogUp { allow.tap() }
        let deadline = Date().addingTimeInterval(10)
        while springboard.alerts.firstMatch.exists && Date() < deadline {
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }

        // The notice, once nothing is in front of it. The only gate in this test: without it the second frame is a picture
        // of an empty screen.
        let notice = app.alerts.firstMatch
        step("see the notice once the dialog is answered") {
            XCTAssertTrue(notice.waitForExistence(timeout: 60), "no notice was on screen after the permission dialog was answered")
        }
        try frame(app, "first-run-alone-\(stamp)")

        // The environment handed to the next scene: permission answered, notice dismissed and marked told.
        notice.buttons["later"].tap()

        // And the fixture goes with this test. A launch that was not asked to seed clears what the seeded one left, so the
        // scene after this starts from a sealed queue; leaving the row and the refusing trigger behind is exactly what made
        // the queue-notice test's own account get told before it could photograph anything.
        app.terminate()
        app.launchArguments = []
        app.launch()
        _ = waitForChatList(app, timeout: 30)
    }
}
