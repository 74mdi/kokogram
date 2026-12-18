import XCTest
@testable import kokogram

/// The same cases as the Android SearchLogicTest, so a difference between the clients shows up here as a failing
/// test rather than as a screenshot someone has to notice. Asserted by shape, not by pinned numbers.
final class SearchTextTests: XCTestCase {
    func testThePartsRebuildTheWholeMessage() {
        let text = "did the notification ask? Notification again"
        XCTAssertEqual(SearchText.parts(text, "notification").map(\.text).joined(), text)
    }

    func testEveryOccurrenceIsMarkedWhateverTheCase() {
        let marks = SearchText.parts("Notification, notification and NOTIFICATION", "notification").filter(\.hit)
        XCTAssertEqual(marks.count, 3)
        XCTAssertTrue(marks.allSatisfy { $0.text.lowercased() == "notification" })
    }

    func testAnEmptyQueryMarksNothing() {
        let parts = SearchText.parts("hello", "   ")
        XCTAssertEqual(parts.count, 1)
        XCTAssertFalse(parts[0].hit)
    }

    func testALongMessageIsWindowedAroundTheMatch() {
        let long = String(repeating: "x", count: 400) + " needle " + String(repeating: "y", count: 400)
        let cut = SearchText.window(long, "needle", width: 60)
        XCTAssertTrue(cut.contains("needle"))
        XCTAssertLessThan(cut.count, long.count)
        XCTAssertTrue(cut.hasPrefix("..."))
    }

    func testAShortMessageIsLeftWhole() {
        XCTAssertEqual(SearchText.window("a needle here", "needle", width: 60), "a needle here")
    }

    func testTheMarkedWordCarriesTheHighlight() {
        let body = NSAttributedString(string: "did the notification ask?")
        let marked = SearchText.mark(body, query: "notification", highlight: .systemGreen)
        var found = false
        marked.enumerateAttribute(.backgroundColor, in: NSRange(location: 0, length: marked.length)) { value, range, _ in
            if value != nil { found = true; XCTAssertEqual((marked.string as NSString).substring(with: range).lowercased(), "notification") }
        }
        XCTAssertTrue(found, "the matched word is marked")
    }
}
