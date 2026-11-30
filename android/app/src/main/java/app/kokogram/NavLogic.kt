package app.kokogram

import app.kokogram.design.KokogramTokens
import uniffi.kokogram_ffi.FfiChat

/** From 600dp the chat list and the open chat sit side by side; below that one fills the screen. */
fun twoPanes(widthDp: Float): Boolean = widthDp >= KokogramTokens.WINDOW_RAIL

/** What a chat is called in the list and the top bar. */
fun chatTitle(c: FfiChat): String = if (c.kind == "self") "notes to self" else c.peer

/** Pinned chats first, archived ones hidden. The order inside each group is the server's. */
fun visibleChats(list: List<FfiChat>): List<FfiChat> = list.filter { !it.archived }.sortedByDescending { it.pinned }

fun badge(n: Long): String = if (n > 99) "99+" else n.toString()

fun fmtDate(ms: Long, zone: java.time.ZoneId): String =
    if (ms <= 0) "unknown" else java.time.format.DateTimeFormatter.ofPattern("d MMM yyyy").withZone(zone).format(java.time.Instant.ofEpochMilli(ms))
