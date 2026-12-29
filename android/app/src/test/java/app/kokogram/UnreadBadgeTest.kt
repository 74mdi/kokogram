package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The unread count in a chat row, and the defect this covers: a muted chat drew no count at all, so a chat with
 * messages waiting looked empty.
 *
 * Muting is about sound. The design says so ("A muted chat keeps its count and makes no sound"), the web already drew
 * the count dimmed, and the three other clients hid it - the same shape as the rest of this batch: a screen asserting
 * something it does not know, here that nothing is waiting.
 */
class UnreadBadgeTest {
    @Test
    fun aMutedChatStillSaysHowManyAreWaiting() {
        val b = unreadBadge(unread = 3, muted = true)
        assertEquals("a muted chat with three waiting messages says three", "3", b?.count)
        assertEquals("and says it quietly, which is what muting asks for", true, b?.quiet)
    }

    @Test
    fun anUnmutedChatSaysItLoudly() {
        assertEquals(false, unreadBadge(unread = 3, muted = false)?.quiet)
    }

    @Test
    fun aChatWithNothingWaitingDrawsNothing() {
        assertNull(unreadBadge(unread = 0, muted = false))
        assertNull("muting is not a reason to draw a zero", unreadBadge(unread = 0, muted = true))
    }

    @Test
    fun theCountIsTheSameOneTheBadgeHasAlwaysShown() {
        assertEquals("99+", unreadBadge(unread = 120, muted = true)?.count)
    }
}
