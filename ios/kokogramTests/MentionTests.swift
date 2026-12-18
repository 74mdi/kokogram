import XCTest
@testable import kokogram

/// The mention rules, asserted without a screen: the same cases the web and desktop tests use.
final class MentionTests: XCTestCase {
    private let members = ["ann", "bob", "bea", "me"]

    func testOnlyTheWordBeingTypedCounts() {
        XCTAssertEqual(Mention.candidates(in: "@b", members: members, me: "me", group: true), ["bea", "bob"])
        XCTAssertEqual(Mention.candidates(in: "hi @bo", members: members, me: "me", group: true), ["bob"])
        XCTAssertTrue(Mention.candidates(in: "@bo ", members: members, me: "me", group: true).isEmpty)
        XCTAssertTrue(Mention.candidates(in: "no at here", members: members, me: "me", group: true).isEmpty)
        XCTAssertTrue(Mention.candidates(in: "@bo", members: members, me: "me", group: false).isEmpty, "a direct chat has nobody to mention")
        XCTAssertTrue(Mention.candidates(in: "@me", members: members, me: "me", group: true).isEmpty, "not yourself")
    }

    func testPickingLeavesTheNameAndASpace() {
        XCTAssertEqual(Mention.completed("@bo", with: "bob"), "@bob ")
        XCTAssertEqual(Mention.completed("hi @bo", with: "bob"), "hi @bob ")
        XCTAssertEqual(Mention.completed("@", with: "bob"), "@bob ")
        XCTAssertEqual(Mention.completed("look @bo", with: "bob"), "look @bob ")
    }
}
