import XCTest

/// The two things every scene in this bundle needs from the app's own screens, written once.
extension XCTestCase {
    /// The chat list itself, told apart from the sign-in form. Both carry the navigation title "kokogram", so a bar alone
    /// is not evidence of the list - on 2026-12-31 a scene waited ninety seconds for a line on a screen it was never on,
    /// and the step that was supposed to prove it had reached the list passed on the sign-in form. The list's settings
    /// item exists on no other screen.
    @discardableResult
    func waitForChatList(_ app: XCUIApplication, timeout: TimeInterval = 60) -> Bool {
        app.navigationBars.buttons["settings"].waitForExistence(timeout: timeout)
    }

    /// Leaves the session an earlier test in the same simulator kept, so a test that wants the sign-in form gets it.
    ///
    /// The app resumes a session it already holds, which is what a person gets too. The way out is the app's own: the
    /// settings item, then the "sign out" row at the bottom of that table. No launch argument and nothing added to the app
    /// for the test's benefit.
    func signOutIfSignedIn(_ app: XCUIApplication) {
        guard app.navigationBars.buttons["settings"].waitForExistence(timeout: 10) else { return }
        app.navigationBars.buttons["settings"].tap()
        let row = app.staticTexts["sign out"]
        for _ in 0..<12 where !(row.exists && row.isHittable) {
            app.swipeUp()
        }
        XCTAssertTrue(row.exists, "the settings screen offered no 'sign out' row")
        row.tap()
        XCTAssertTrue(app.textFields.element(boundBy: 0).waitForExistence(timeout: 30),
                      "sign out did not return to the sign-in form")
    }
}
