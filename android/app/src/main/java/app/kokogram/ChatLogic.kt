package app.kokogram

import app.kokogram.design.KokogramTokens
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import uniffi.kokogram_ffi.FfiMessage

/** Pure chat rules, kept free of Compose so they can be unit tested. Same behavior as the desktop client. */

/** One message with what the list needs to draw it. */
class MsgRow(val msg: FfiMessage, val day: String?, val unreadHere: Boolean)

private fun dayOf(secs: Long, zone: ZoneId): LocalDate = Instant.ofEpochSecond(secs).atZone(zone).toLocalDate()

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
 * the font is scaled past 1.3. `chipDp` is the room a profile picture takes beside the name. Then rows stack: username and time on one line, text below.
 */
fun useGutter(widthDp: Float, fontScale: Float, longestAuthor: Int, chipDp: Float = 0f): Boolean {
    if (fontScale > KokogramTokens.STACKED_FONT_SCALE) return false
    val who = (longestAuthor.coerceIn(3, 16) * 8.2f + 4f + chipDp) * fontScale
    val gutter = 38f * fontScale + who + 16f
    return gutter <= widthDp * KokogramTokens.GUTTER_MAX_SHARE
}

/** A run of a search result's text, marked when it is the part the query matched. */
class SearchPart(val text: String, val hit: Boolean)

/**
 * Splits a message into runs, marking every case-insensitive occurrence of the query, so a search result can show
 * the word it was found by instead of leaving the person to find it. Same rule as the other clients.
 */
fun searchParts(text: String, query: String): List<SearchPart> {
    val needle = query.trim()
    if (needle.isEmpty()) return listOf(SearchPart(text, false))
    val out = ArrayList<SearchPart>()
    val hay = text.lowercase()
    val low = needle.lowercase()
    var at = 0
    while (true) {
        val i = hay.indexOf(low, at)
        if (i < 0) break
        if (i > at) out.add(SearchPart(text.substring(at, i), false))
        out.add(SearchPart(text.substring(i, i + needle.length), true))
        at = i + needle.length
    }
    if (at < text.length) out.add(SearchPart(text.substring(at), false))
    return out.ifEmpty { listOf(SearchPart(text, false)) }
}

/** A short window around the first match, so a long message still shows the word it was found by. */
fun searchWindow(text: String, query: String, width: Int = 90): String {
    val needle = query.trim()
    if (needle.isEmpty() || text.length <= width) return text
    val at = text.lowercase().indexOf(needle.lowercase())
    if (at < 0) return text.take(width)
    val start = (at - width / 2).coerceAtLeast(0)
    val end = (start + width).coerceAtMost(text.length)
    return (if (start > 0) "..." else "") + text.substring(start, end) + (if (end < text.length) "..." else "")
}

/**
 * The members the word being typed can still become: the text after the last `@`, with no space in it, matched
 * against the group's members. Empty when the draft is not in the middle of a mention.
 */
fun mentionHits(text: String, members: List<String>, me: String, editing: Boolean, group: Boolean): List<String> {
    if (!group || editing) return emptyList()
    val at = text.lastIndexOf('@')
    if (at < 0) return emptyList()
    val token = text.substring(at + 1)
    if (token.any { it.isWhitespace() }) return emptyList()
    return members.filter { it != me && it.startsWith(token, ignoreCase = true) }.sorted().take(6)
}

/** The draft with the half-typed mention replaced by the whole name and a space after it. */
fun completeMention(text: String, who: String): String {
    val at = text.lastIndexOf('@')
    return (if (at < 0) text else text.substring(0, at)) + "@" + who + " "
}
