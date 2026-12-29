import XCTest
@testable import kokogram

/// The new-device notice rule, asserted without a screen: the same cases the web and Android tests use.
final class OtherDeviceNoticeTests: XCTestCase {
    func testANewDeviceOnAnAccountWithAnotherOneIsToldOnce() {
        XCTAssertEqual(OtherDevice.notice(others: 1, alreadyTold: false), OtherDevice.text)
        XCTAssertEqual(OtherDevice.notice(others: 3, alreadyTold: false), OtherDevice.text)
        XCTAssertNil(OtherDevice.notice(others: 1, alreadyTold: true), "told once is told once")
    }

    func testADeviceThatIsAloneIsToldNothing() {
        XCTAssertNil(OtherDevice.notice(others: 0, alreadyTold: false))
    }

    func testTheNoticeSaysWhatActuallyHappensToTheMessages() {
        XCTAssertTrue(OtherDevice.text.contains("not copied here"))
        XCTAssertFalse(OtherDevice.text.contains("lost"))
    }
}
