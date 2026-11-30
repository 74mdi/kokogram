package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.kokogram_ffi.FfiChat

class NavLogicTest {
    private fun chat(id: Long, peer: String, pinned: Boolean = false, archived: Boolean = false, kind: String = "dm") =
        FfiChat(id, kind, peer, pinned, false, archived, "", emptyList())

    @Test fun twoPanesStartAt600dp() {
        assertEquals(false, twoPanes(599f))
        assertEquals(true, twoPanes(600f))
    }

    @Test fun selfChatIsNamedNotesToSelf() {
        assertEquals("notes to self", chatTitle(chat(1, "me", kind = "self")))
        assertEquals("amy", chatTitle(chat(2, "amy")))
    }

    @Test fun pinnedFirstAndArchivedHidden() {
        val l = listOf(chat(1, "a"), chat(2, "b", pinned = true), chat(3, "c", archived = true), chat(4, "d", pinned = true))
        assertEquals(listOf(2L, 4L, 1L), visibleChats(l).map { it.id })
    }

    @Test fun badgeCaps() {
        assertEquals("7", badge(7)); assertEquals("99+", badge(100))
    }

    @Test fun datesAreShortAndUnknownWhenZero() {
        assertEquals("unknown", fmtDate(0, java.time.ZoneOffset.UTC))
        assertEquals("1 Jan 1970", fmtDate(1, java.time.ZoneOffset.UTC))
    }
}
