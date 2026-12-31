import XCTest
@testable import kokogram

/// The two rules behind tonight's iOS fixes, asserted without a screen, a core or a server.
///
/// These are guards, not proofs against the old build: the old code had no rule to fail against - the outbox rows did not
/// exist, and the composer's rule was written inline in the middle of the send path. The behaviour they describe is
/// proved where it can go red, in the core's own tests (`a_delete_that_cannot_be_queued_leaves_the_message_and_says_so`,
/// `a_queued_delete_known_to_be_pending_until_it_goes_out`, `a_queued_delete_survives_a_restart`).
final class OutboxRowTests: XCTestCase {
    func testAMessageOnItsWaySaysSendingAndIsNotAControl() {
        XCTAssertEqual(PendingRow.state(failed: false), "sending")
        XCTAssertFalse(PendingRow.isRetry(failed: false), "a message still going out has nothing to retry")
    }

    func testARefusedMessageSaysSoAndCanBeTriedAgain() {
        XCTAssertEqual(PendingRow.state(failed: true), "not sent, tap to try again")
        XCTAssertTrue(PendingRow.isRetry(failed: true))
    }

    func testTheRefusedWordsAreTheOnesAndroidUses() {
        // The same state on two clients should read the same way; a person who uses both should not have to learn two
        // sentences for one thing.
        XCTAssertTrue(PendingRow.refused.hasPrefix("not sent"))
        XCTAssertTrue(PendingRow.refused.contains("try again"))
    }

    func testTheDraftIsClearedOnlyWhenTheCoreTookIt() {
        XCTAssertTrue(Composer.tookDraft({}), "a send the core accepted clears the field")
        XCTAssertFalse(
            Composer.tookDraft({ throw NSError(domain: "kokogram", code: 1, userInfo: [NSLocalizedDescriptionKey: "refused"]) }),
            "a send the core refused leaves the words where the person can try again",
        )
    }

    func testTheDraftStaysWhenTheEditFailsToo() {
        var words = "the paragraph I wrote"
        let took = Composer.tookDraft { throw NSError(domain: "kokogram", code: 2) }
        if took { words = "" }
        XCTAssertEqual(words, "the paragraph I wrote", "a refused edit must not eat the words either")
    }
}
