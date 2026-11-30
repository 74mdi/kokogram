package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.kokogram_ffi.*

class NavLogicTest {
    private fun ch(id: Long, cat: Long? = null) = FfiChannel(id, 1L, "c$id", 0L, 0L, cat)
    private fun srv(id: Long, vararg ids: Long) = FfiServer(id, "s$id", FfiRole.MEMBER, ids.map { ch(it) }, emptyList(), emptyList(), null)

    @Test fun panesFollowTheBreakpoints() {
        assertEquals(Panes.COMPACT, Panes.of(599f))
        assertEquals(Panes.RAIL, Panes.of(600f))
        assertEquals(Panes.MEMBERS, Panes.of(840f))
        assertEquals(Panes.DESKTOP, Panes.of(1200f))
    }

    @Test fun sectionsPutUncategorisedFirstThenNewestCategory() {
        val s = FfiServer(1, "s", FfiRole.OWNER, listOf(ch(1, 7), ch(2), ch(3, 7), ch(4, 8)), emptyList(), listOf(FfiCategory(7, "a"), FfiCategory(8, "b")), null)
        val out = sections(s)
        assertEquals(listOf(null, "b", "a"), out.map { it.title })
        assertEquals(listOf(listOf(2L), listOf(4L), listOf(1L, 3L)), out.map { sec -> sec.channels.map { it.id } })
    }

    @Test fun membersAreOrderedByRoleThenName() {
        val l = listOf(FfiMember("zed", FfiRole.MEMBER), FfiMember("Bob", FfiRole.ADMIN), FfiMember("amy", FfiRole.MEMBER), FfiMember("cy", FfiRole.OWNER))
        assertEquals(listOf("cy", "Bob", "amy", "zed"), orderedMembers(l).map { it.username })
    }

    @Test fun activeServerPrefersChoiceThenOpenChannel() {
        val l = listOf(srv(1, 10), srv(2, 20))
        assertEquals(2L, activeServer(l, 2, 10)?.id)
        assertEquals(2L, activeServer(l, null, 20)?.id)
        assertEquals(1L, activeServer(l, null, null)?.id)
        assertEquals(null, activeServer(emptyList(), null, null))
    }

    @Test fun badgeCaps() {
        assertEquals("7", badge(7)); assertEquals("99+", badge(100))
    }

    @Test fun iconRules() {
        assertEquals(true, iconOk("K", "#111110", "#e6c274"))
        assertEquals(false, iconOk("", "#111110", "#e6c274"))
        assertEquals(false, iconOk("KO", "#111110", "#e6c274"))
        assertEquals(false, iconOk(" ", "#111110", "#e6c274"))
        assertEquals(false, iconOk("K", "red", "#e6c274"))
    }

    @Test fun onlyStaffManage() {
        assertEquals(true, canManage(FfiRole.OWNER)); assertEquals(true, canManage(FfiRole.ADMIN)); assertEquals(false, canManage(FfiRole.MEMBER))
    }

    @Test fun datesRead() {
        assertEquals("unknown", fmtDate(0, java.time.ZoneOffset.UTC))
        assertEquals("1 Jan 2021", fmtDate(1609459200000, java.time.ZoneOffset.UTC))
    }
}
