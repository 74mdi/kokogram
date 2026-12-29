package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.kokogram_ffi.FfiChat

class NavLogicTest {
    private fun chat(id: Long, peer: String, pinned: Boolean = false, archived: Boolean = false, kind: String = "dm", lastActivity: Long = 0) =
        FfiChat(id, kind, peer, pinned, false, archived, "", emptyList(), lastActivity)

    @Test fun twoPanesStartAt600dp() {
        assertEquals(false, twoPanes(599f))
        assertEquals(true, twoPanes(600f))
    }

    @Test fun selfChatIsNamedNotesToSelf() {
        assertEquals("notes to self", chatTitle(chat(1, "me", kind = "self")))
        assertEquals("amy", chatTitle(chat(2, "amy")))
    }

    @Test fun aDisplayNameIsShownWhenThereIsOne() {
        assertEquals("Amy Smith", chatTitle(chat(2, "amy")) { "Amy Smith" })
        assertEquals("amy", chatTitle(chat(2, "amy")) { null })
        assertEquals("amy", chatTitle(chat(2, "amy")) { "   " })
        assertEquals("notes to self", chatTitle(chat(1, "me", kind = "self")) { "Anything" })
        assertEquals("crew", chatTitle(chat(3, "crew", kind = "group")) { "Someone" })
    }

    @Test fun theListOrderIsSelfThenPinnedThenTheMostRecent() {
        val l = listOf(
            chat(1, "old", lastActivity = 100),
            chat(2, "me", kind = "self", lastActivity = 50),
            chat(3, "new", lastActivity = 900),
            chat(4, "pinned-old", pinned = true, lastActivity = 10),
        )
        assertEquals(
            "the note to self first because it is the note to self, then pinned, then the most recently active",
            listOf(2L, 4L, 3L, 1L),
            visibleChats(l).map { it.id },
        )
    }

    @Test fun aChatWithNoActivityKeepsItsCreationPlace() {
        val l = listOf(chat(5, "a"), chat(2, "b"), chat(9, "c", lastActivity = 700))
        assertEquals("no last activity means creation order inside the group, not invented recency", listOf(9L, 2L, 5L), visibleChats(l).map { it.id })
    }

    @Test fun archivedChatsAreTheOnesTheListHidesAndNothingElse() {
        val l = listOf(chat(1, "a"), chat(2, "b", pinned = true), chat(3, "c", archived = true), chat(4, "d", archived = true))
        assertEquals("the list and the archived section between them hold every chat once", 4, visibleChats(l).size + archivedChats(l).size)
        assertEquals(listOf(3L, 4L), archivedChats(l).map { it.id })
        assertEquals("an archived chat is not in the list", listOf(2L, 1L), visibleChats(l).map { it.id })
    }

    @Test fun pinnedFirstAndArchivedHidden() {
        val l = listOf(chat(1, "a"), chat(2, "b", pinned = true), chat(3, "c", archived = true), chat(4, "d", pinned = true))
        assertEquals(listOf(2L, 4L, 1L), visibleChats(l).map { it.id })
    }

    @Test fun badgeCaps() {
        assertEquals("7", badge(7)); assertEquals("99+", badge(100))
    }
}
