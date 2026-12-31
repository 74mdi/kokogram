import XCTest

/// The line a device shows when it cannot confirm its queue is sealed at rest, driven through the real app on a simulator.
///
/// The state is seeded by a debug-only launch argument (`SeededQueue`), and that is the one thing it does: a queued message
/// written the way a build before the seal wrote it, and a disk that refuses the rewrite. The app decides what to say about
/// it, and says it through the same path a device that came from an older build reaches - the core's own answer.
///
/// A picture from this run is a picture of a DEBUG build with a seeded fixture, and any note that carries it says so.
final class QueueNoticeUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    private func step<T>(_ what: String, _ body: () throws -> T) rethrows -> T {
        do { return try body() } catch { XCTFail("could not \(what): \(error)"); throw error }
    }

    func testADeviceThatCannotSealItsQueueSaysSo() throws {
        let stamp = String(Int(Date().timeIntervalSince1970)).suffix(7)
        let me = "qn\(stamp)"
        let server = ProcessInfo.processInfo.environment["KOKOGRAM_SERVER"] ?? "http://127.0.0.1:18090"

        let app = XCUIApplication()
        app.launchArguments = ["-seed-unsealed-queue"]
        app.launch()

        step("find the sign-in form") {
            XCTAssertTrue(app.textFields.element(boundBy: 0).waitForExistence(timeout: 30), "no server field appeared")
        }
        let fields = app.textFields
        fields.element(boundBy: 0).tap()
        fields.element(boundBy: 0).typeText(server)
        fields.element(boundBy: 1).tap()
        fields.element(boundBy: 1).typeText(me)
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

        // The line: the words every client says, in the same shape as the other-device notice.
        let wanted = "could not seal the messages this device has not sent yet"
        step("see the line") {
            let line = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", wanted)).firstMatch
            XCTAssertTrue(line.waitForExistence(timeout: 60), "the app never said it could not seal the queue")
        }

        let shot = XCUIScreen.main.screenshot()
        let attachment = XCTAttachment(screenshot: shot)
        // The caption names how the state was made, so nobody has to guess from the picture whether a real device could
        // be in it: this one came from a debug build with a seeded fixture.
        attachment.name = "queue-notice-\(stamp) (debug build, seeded unsealed queue)"
        attachment.lifetime = .keepAlways
        add(attachment)
        let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let out = dir.appendingPathComponent("queue-notice-\(stamp).png")
        try shot.pngRepresentation.write(to: out)
        print("FRAME \(out.path)")
    }
}
