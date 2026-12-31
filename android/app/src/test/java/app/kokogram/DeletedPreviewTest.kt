package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The chat list preview for a deleted message, asserted without a core or a screen.
 *
 * A guard, not a proof against the old build: the preview used to drop deleted messages entirely, so there was no rule
 * here to fail against. It pins the words so a later change cannot quietly make the list disagree with the row again -
 * and the same three strings are checked on the web, the desktop and iOS.
 */
class DeletedPreviewTest {
    @Test
    fun aDeleteThatHasGoneSaysTheMessageIsDeleted() {
        assertEquals("message deleted", deletedPreview(pending = false))
    }

    @Test
    fun aDeleteStillInTheOutboxSaysItIsStillGoingOut() {
        assertEquals("message deleted, still going out", deletedPreview(pending = true))
    }

    @Test
    fun thePendingPreviewStartsWithTheSettledOne() {
        // The list should read as the row does, just with the second half added: a preview that reworded the first half
        // would make the two surfaces look like two different states.
        assertTrue(deletedPreview(pending = true).startsWith(deletedPreview(pending = false)))
    }
}
