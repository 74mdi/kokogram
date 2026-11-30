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
