package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The words under a held message, without a screen: the same order iOS uses, and the same sentences. */
class PendingRowTest {
    /**
     * The same sentences as iOS, character for character. A Kotlin file that agrees in structure and differs in a comma is
     * exactly the failure the rule exists to prevent, so the strings are pinned here rather than described.
     */
    @Test
    fun theWordsAreTheOnesTheOtherClientsUse() {
        assertEquals("sending", PendingRow.sending)
        assertEquals("not sent, tap to try again", PendingRow.refused)
        assertEquals("waiting", PendingRow.waiting)
        assertEquals("waiting for the connection", PendingRow.waitingForLink)
        assertEquals("could not confirm it was prepared", PendingRow.unprepared)
    }

    @Test
    fun aRefusalOutranksEverything() {
        assertEquals(PendingState.REFUSED, PendingRow.state(failed = true, reason = "waiting for a device", waitingForLink = true, prep = "unprepared"))
        assertTrue(PendingRow.canDiscard(failed = true, reason = null, prep = "unknown"))
    }

    @Test
    fun aReasonTheCoreRecordedOutranksThisFilesRecord() {
        // The core knows who the row waits for, so the promise is one it can keep; the file's record only speaks when
        // nothing else can.
        assertEquals(PendingState.WAITING, PendingRow.state(failed = false, reason = "this will go when alice opens Kokogram on a device", waitingForLink = false, prep = "unprepared"))
        assertTrue(PendingRow.canDiscard(failed = false, reason = "waiting", prep = "unknown"))
    }

    @Test
    fun aRowThisFileCouldNotConfirmSaysSoAndCanBeDiscarded() {
        assertEquals(PendingState.UNPREPARED, PendingRow.state(failed = false, reason = null, waitingForLink = false, prep = "unprepared"))
        assertEquals(PendingState.UNPREPARED, PendingRow.state(failed = false, reason = null, waitingForLink = true, prep = "unprepared"))
        assertTrue(PendingRow.canDiscard(failed = false, reason = null, prep = "unprepared"))
        assertEquals("could not confirm it was prepared", PendingRow.unprepared)
    }

    @Test
    fun theStatesThatClaimNothingDrawAsTheyAlwaysDid() {
        for (prep in listOf("prepared", "queued", "unknown")) {
            assertEquals(PendingState.SENDING, PendingRow.state(failed = false, reason = null, waitingForLink = false, prep = prep))
            assertFalse(PendingRow.canDiscard(failed = false, reason = null, prep = prep))
        }
        assertEquals(PendingState.WAITING_FOR_LINK, PendingRow.state(failed = false, reason = null, waitingForLink = true, prep = "unknown"))
    }
}
