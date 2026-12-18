import XCTest
@testable import kokogram

/// The picture rules that need no camera roll, asserted by shape: what is offered, which picker, what caption.
final class PictureSendTests: XCTestCase {
    func testTheButtonIsOfferedOnlyWithAChatAndNobodyBlocked() {
        XCTAssertTrue(PictureSend.canOffer(hasChat: true, blocked: false))
        XCTAssertFalse(PictureSend.canOffer(hasChat: false, blocked: false))
        XCTAssertFalse(PictureSend.canOffer(hasChat: true, blocked: true))
    }

    func testTheModernPickerIsUsedFromIOS14() {
        XCTAssertFalse(PictureSend.usesPhotoPicker(majorVersion: 12))
        XCTAssertFalse(PictureSend.usesPhotoPicker(majorVersion: 13))
        XCTAssertTrue(PictureSend.usesPhotoPicker(majorVersion: 14))
        XCTAssertTrue(PictureSend.usesPhotoPicker(majorVersion: 18))
    }

    func testACaptionIsTrimmedAndMayBeEmpty() {
        XCTAssertEqual(PictureSend.caption("  look at this \n"), "look at this")
        XCTAssertEqual(PictureSend.caption("   "), "")
        XCTAssertEqual(PictureSend.caption(""), "")
    }
}
