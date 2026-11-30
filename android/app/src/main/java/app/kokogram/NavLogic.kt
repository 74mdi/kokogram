package app.kokogram

import app.kokogram.design.KokogramTokens
import uniffi.kokogram_ffi.FfiChannel
import uniffi.kokogram_ffi.FfiMember
import uniffi.kokogram_ffi.FfiRole
import uniffi.kokogram_ffi.FfiServer

/** How much of the app fits on screen at once, from the window width in dp (600, 840 and 1200). */
enum class Panes(val rail: Boolean, val members: Boolean) {
    COMPACT(false, false), RAIL(true, false), MEMBERS(true, true), DESKTOP(true, true);

    companion object {
        fun of(widthDp: Float): Panes = when {
            widthDp >= KokogramTokens.WINDOW_DESKTOP -> DESKTOP
            widthDp >= KokogramTokens.WINDOW_MEMBERS -> MEMBERS
            widthDp >= KokogramTokens.WINDOW_RAIL -> RAIL
            else -> COMPACT
        }
    }
}

/** Channels with no category first, then each category in order, as the desktop list does. */
data class Section(val title: String?, val channels: List<FfiChannel>)

fun sections(s: FfiServer): List<Section> {
    val loose = s.channels.filter { c -> s.categories.none { it.id == c.category } }
    return listOfNotNull(loose.takeIf { it.isNotEmpty() }?.let { Section(null, it) }) +
        s.categories.asReversed().map { cat -> Section(cat.name, s.channels.filter { it.category == cat.id }) }
}

/** Owners, then admins, then members, each group sorted by name. */
fun orderedMembers(list: List<FfiMember>): List<FfiMember> =
    list.sortedWith(compareBy({ it.role.ordinal }, { it.username.lowercase() }))

fun roleLabel(r: FfiRole): String = when (r) { FfiRole.OWNER -> "owner"; FfiRole.ADMIN -> "admin"; FfiRole.MEMBER -> "member" }

/** The server tile that is selected: the chosen one, else the one holding the open channel, else the first. */
fun activeServer(servers: List<FfiServer>, chosen: Long?, openChannel: Long?): FfiServer? =
    servers.firstOrNull { it.id == chosen }
        ?: servers.firstOrNull { s -> s.channels.any { it.id == openChannel } }
        ?: servers.firstOrNull()

fun badge(n: Long): String = if (n > 99) "99+" else n.toString()

/** Owners and admins manage a server. */
fun canManage(r: FfiRole): Boolean = r != FfiRole.MEMBER

/** The server wants one visible character and two `#rrggbb` colors. */
fun iconOk(letter: String, fg: String, bg: String): Boolean =
    letter.codePointCount(0, letter.length) == 1 && !letter[0].isWhitespace() && !letter[0].isISOControl() && parseAccent(fg) != null && parseAccent(bg) != null

fun channelNameOk(s: String): Boolean = s.trim().isNotEmpty()

fun fmtDate(ms: Long, zone: java.time.ZoneId): String =
    if (ms <= 0) "unknown" else java.time.format.DateTimeFormatter.ofPattern("d MMM yyyy").withZone(zone).format(java.time.Instant.ofEpochMilli(ms))
