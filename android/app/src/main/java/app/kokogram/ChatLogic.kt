package app.kokogram

import app.kokogram.design.KokogramTokens
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import uniffi.kokogram_ffi.FfiMessage

/** Pure chat rules, kept free of Compose so they can be unit tested. Same behavior as the desktop client. */

/** True when `content` has `@me` as a whole word. Same rule as the core's `mentions`. */
fun mentionsMe(content: String, me: String): Boolean {
    val lc = content.lowercase()
    val needle = "@" + me.lowercase()
    var from = 0
    while (true) {
        val i = lc.indexOf(needle, from)
        if (i < 0) return false
        val next = lc.getOrNull(i + needle.length)
        if (next == null || !isNameChar(next)) return true
        from = i + 1
    }
}

private fun isNameChar(c: Char) = (c in 'a'..'z') || (c in 'A'..'Z') || (c in '0'..'9') || c == '_' || c == '.' || c == '-'

/** Ranges (including the `@`) of mentions that name a known member, or `@everyone` from an admin. */
fun mentionRanges(content: String, known: Set<String>, authorIsAdmin: Boolean): List<IntRange> {
    val out = ArrayList<IntRange>()
    var i = 0
    while (i < content.length) {
        if (content[i] == '@' && (i == 0 || content[i - 1].isWhitespace())) {
            var j = i + 1
            while (j < content.length && isNameChar(content[j])) j++
            val name = content.substring(i + 1, j).lowercase()
            if (name.isNotEmpty() && (name in known || (name == "everyone" && authorIsAdmin))) out.add(i until j)
            i = j
        } else i++
    }
    return out
}

/** The 12-hex code from a "... with invite code <code>" message. */
fun inviteCode(content: String): String? {
    val rest = content.split(" with invite code ").getOrNull(1) ?: return null
    val code = rest.take(12)
    return code.takeIf { it.length == 12 && it.all { c -> c in '0'..'9' || c in 'a'..'f' || c in 'A'..'F' } }
}

/** The `@word` being typed at the end of the composer, without the `@`. */
fun mentionToken(input: String): String? {
    val w = input.substringAfterLast(' ').substringAfterLast('\n')
    val t = w.removePrefix("@")
    return if (w.startsWith("@") && t.all { isNameChar(it) }) t else null
}

/** Names the @ popup offers: members matching what is typed, and `everyone` for admins. */
fun mentionCandidates(input: String, members: List<String>, isAdmin: Boolean): List<String> {
    val tok = mentionToken(input)?.lowercase() ?: return emptyList()
    val out = ArrayList<String>()
    if (isAdmin && "everyone".startsWith(tok)) out.add("everyone")
    members.filterTo(out) { it.lowercase().startsWith(tok) }
    val top = out.take(6)
    return if (top.size == 1 && top[0].lowercase() == tok) emptyList() else top
}

fun pickMention(input: String, name: String): String {
    val cut = maxOf(input.lastIndexOf(' '), input.lastIndexOf('\n')) + 1
    return input.substring(0, cut) + "@$name "
}

/** One message with what the list needs to draw it. */
class MsgRow(val msg: FfiMessage, val day: String?, val unreadHere: Boolean)

private fun dayOf(ms: Long, zone: ZoneId): LocalDate = Instant.ofEpochMilli(ms).atZone(zone).toLocalDate()

fun dayLabel(d: LocalDate, today: LocalDate): String = when (d) {
    today -> "today"
    today.minusDays(1) -> "yesterday"
    else -> d.toString()
}

/**
 * Oldest first. Every row shows its own username. A row gets a day label when the day changes and the unread divider
 * where the unread run starts. Unsent messages (id <= 0) never start a new day.
 */
fun buildRows(list: List<FfiMessage>, unread: Int, zone: ZoneId, today: LocalDate): List<MsgRow> {
    val firstUnread = if (unread > 0) maxOf(0, list.size - unread) else -1
    return list.mapIndexed { i, m ->
        val prev = list.getOrNull(i - 1)
        val newDay = m.id > 0 && (prev == null || dayOf(prev.created, zone) != dayOf(m.created, zone))
        val divider = i == firstUnread && i > 0
        MsgRow(m, if (newDay) dayLabel(dayOf(m.created, zone), today) else null, divider)
    }
}

/**
 * The desktop gutter (time | right-aligned username | text) unless it would take more than 40% of the width or
 * the font is scaled past 1.3. Then rows stack: username and time on one line, text below.
 */
fun useGutter(widthDp: Float, fontScale: Float, longestAuthor: Int): Boolean {
    if (fontScale > KokogramTokens.STACKED_FONT_SCALE) return false
    val who = (longestAuthor.coerceIn(3, 16) * 8.2f + 4f) * fontScale
    val gutter = 38f * fontScale + who + 16f
    return gutter <= widthDp * KokogramTokens.GUTTER_MAX_SHARE
}
