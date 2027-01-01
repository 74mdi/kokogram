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
        XCTAssertEqual(PendingRow.state(failed: false, waiting: nil), "sending")
        XCTAssertFalse(PendingRow.isRetry(failed: false, waiting: nil), "a message still going out has nothing to retry")
    }

    /// The same sentence the web and Android rows carry, and only while there is no link: a row that says "sending" with
    /// no connection is a claim the phone cannot back.
    func testAMessageWithNoLinkSaysWhatItWaitsForInsteadOfSending() {
        XCTAssertEqual(PendingRow.state(failed: false, waiting: nil, online: false), "waiting for the connection")
        XCTAssertFalse(PendingRow.isRetry(failed: false, waiting: nil), "there is nothing to retry")
        XCTAssertFalse(PendingRow.canDiscard(failed: false, waiting: nil), "the queue drains by itself, so the row is not a control")
        // A reason outranks the link: the message cannot go even once the link is back.
        XCTAssertEqual(PendingRow.state(failed: false, waiting: "waiting for a device", online: false), "waiting · waiting for a device")
        // And with a link, the old words are untouched.
        XCTAssertEqual(PendingRow.state(failed: false, waiting: nil, online: true), "sending")
    }

    func testARefusedMessageSaysSoAndCanBeTriedAgain() {
        XCTAssertEqual(PendingRow.state(failed: true, waiting: nil), "not sent, tap to try again")
        XCTAssertTrue(PendingRow.isRetry(failed: true, waiting: nil))
    }

    func testTheRefusedWordsAreTheOnesAndroidUses() {
        // Character for character, not just in spirit: Android carried "not sent - tap to try again" while this said
        // "not sent, tap to try again", and a test that only checked the prefix and the verb passed on both.
        XCTAssertEqual(PendingRow.refused, "not sent, tap to try again")
        // The same state on two clients should read the same way; a person who uses both should not have to learn two
        // sentences for one thing.
        XCTAssertTrue(PendingRow.refused.hasPrefix("not sent"))
        XCTAssertTrue(PendingRow.refused.contains("try again"))
    }

    func testAMessageWaitingForSomeoneSDeviceSaysWhoItWaitsFor() {
        let why = "this will go when alice opens Kokogram on a device"
        XCTAssertEqual(PendingRow.state(failed: false, waiting: why), "waiting · \(why)")
        XCTAssertFalse(PendingRow.isRetry(failed: false, waiting: why), "pressing cannot help until the reason stops being true")
        XCTAssertTrue(PendingRow.canDiscard(failed: false, waiting: why), "a message that can neither go nor be retried has to be removable")
        XCTAssertFalse(PendingRow.state(failed: false, waiting: why).hasPrefix("sending"), "a waiting message is not on its way anywhere yet")
    }

    func testARefusedMessageCanAlsoBeDiscarded() {
        XCTAssertTrue(PendingRow.canDiscard(failed: true, waiting: nil), "a message that cannot be sent should not be stuck in the chat for ever")
        XCTAssertFalse(PendingRow.canDiscard(failed: false, waiting: nil), "one that is on its way has nothing to discard")
    }

    /// The state this release adds: a row this file has no record of preparing.
    ///
    /// It is not a wait and it is not a failure. The sentence says what the file can say - not what happened, because a
    /// message can go out whose record write failed - and it offers the one thing a person can do about it.
    func testARowThisFileCouldNotPrepareSaysSoAndCanBeDiscarded() {
        XCTAssertEqual(PendingRow.state(failed: false, waiting: nil, prep: "unprepared"), "could not confirm it was prepared")
        XCTAssertTrue(PendingRow.canDiscard(failed: false, waiting: nil, prep: "unprepared"), "nothing will send it, so it has to be removable")
        XCTAssertFalse(PendingRow.isRetry(failed: false, waiting: nil), "there is nothing to retry: nothing was sent")
        // A reason the core recorded outranks this file's record: a reason means the core knows who the row waits for, so
        // the promise is one it can keep, and unprepared only speaks when there is nothing else to say.
        XCTAssertEqual(
            PendingRow.state(failed: false, waiting: "this will go when alice opens Kokogram on a device", prep: "unprepared"),
            "waiting · this will go when alice opens Kokogram on a device",
        )
        XCTAssertEqual(PendingRow.unprepared, "could not confirm it was prepared", "the words the other two clients carry")
    }

    /// And the states that claim nothing keep the words they had before this fact existed.
    func testTheStatesThatClaimNothingDrawAsTheyAlwaysDid() {
        for prep in ["prepared", "queued", "unknown"] {
            XCTAssertEqual(PendingRow.state(failed: false, waiting: nil, prep: prep), "sending", "\(prep) must draw as it always did")
            XCTAssertFalse(PendingRow.canDiscard(failed: false, waiting: nil, prep: prep), "\(prep) must offer nothing")
        }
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
