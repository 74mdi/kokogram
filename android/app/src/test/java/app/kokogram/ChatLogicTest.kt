package app.kokogram

import java.time.LocalDate
import java.time.ZoneOffset
import org.junit.Assert.*
import org.junit.Test
import uniffi.kokogram_ffi.FfiMessage

class ChatLogicTest {
    private fun msg(id: Long, who: String, at: Long, text: String = "x", reply: Long? = null) =
        FfiMessage(id, 1, who, "c$id", text, reply, at, null, false)

    @Test fun daysAndUnread() {
        val day = 86_400L
        val list = listOf(
            msg(1, "a", 10 * day), msg(2, "a", 10 * day + 1), msg(3, "b", 10 * day + 2),
            msg(4, "a", 10 * day + 400), msg(5, "a", 11 * day), msg(6, "a", 11 * day + 1, reply = 2),
        )
        val rows = buildRows(list, 2, ZoneOffset.UTC, LocalDate.ofEpochDay(12))
        assertEquals(listOf("1970-01-11", null, null, null, "yesterday", null), rows.map { it.day })
        assertEquals(listOf(false, false, false, false, true, false), rows.map { it.unreadHere })
    }

    @Test fun unsentMessagesStayInTheDay() {
        val rows = buildRows(listOf(msg(1, "a", 5 * 86_400L), msg(-1, "a", 0)), 0, ZoneOffset.UTC, LocalDate.ofEpochDay(5))
        assertNull(rows[1].day)
    }

    @Test fun gutterFallsBackWhenCrampedOrScaled() {
        assertTrue(useGutter(411f, 1f, 6))
        assertTrue(useGutter(360f, 1f, 5))
        assertFalse(useGutter(360f, 1f, 16))
        assertFalse(useGutter(411f, 1.31f, 4))
        assertTrue(useGutter(840f, 1.3f, 16))
    }

    /** The picker's rule: what counts as a half-typed mention, and what the field says once one is picked. */
    @Test fun mentionHitsOnlyWhileTheWordIsBeingTyped() {
        val members = listOf("ann", "bob", "bea", "me")
        assertEquals(listOf("bea", "bob"), mentionHits("@b", members, "me", editing = false, group = true))
        assertEquals(listOf("bob"), mentionHits("hi @bo", members, "me", editing = false, group = true))
        assertTrue(mentionHits("@bo ", members, "me", editing = false, group = true).isEmpty())
        assertTrue(mentionHits("no at here", members, "me", editing = false, group = true).isEmpty())
        assertTrue(mentionHits("@bo", members, "me", editing = false, group = false).isEmpty(), "a direct chat has nobody to mention")
        assertTrue(mentionHits("@bo", members, "me", editing = true, group = true).isEmpty(), "not while editing")
        assertTrue(mentionHits("@me", members, "me", editing = false, group = true).isEmpty(), "not yourself")
    }

    @Test fun pickingAMentionLeavesTheNameAndASpace() {
        assertEquals("@bob ", completeMention("@bo", "bob"))
        assertEquals("hi @bob ", completeMention("hi @bo", "bob"))
        assertEquals("@bob ", completeMention("@", "bob"))
        // The rest of the sentence stays where it was before the half-typed name.
        assertEquals("look @bob ", completeMention("look @bo", "bob"))
    }
}
