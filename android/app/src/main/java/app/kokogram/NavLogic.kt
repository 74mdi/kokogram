package app.kokogram

import app.kokogram.design.KokogramTokens
import uniffi.kokogram_ffi.FfiChat

/** From 600dp the chat list and the open chat sit side by side; below that one fills the screen. */
fun twoPanes(widthDp: Float): Boolean = widthDp >= KokogramTokens.WINDOW_RAIL

/** What a chat is called in the list and the top bar. */
fun chatTitle(c: FfiChat): String = if (c.kind == "self") "notes to self" else c.peer

/**
 * What a chat is called when a display name may be known for the other person. A group keeps its name; a direct
 * chat shows the name they set and falls back to the username, which is the identity either way.
 */
fun chatTitle(c: FfiChat, name: (String) -> String?): String =
    if (c.kind == "self") "notes to self"
    else if (c.kind == "dm") name(c.peer)?.takeIf { it.isNotBlank() } ?: c.peer
    else c.peer

/** Pinned chats first, archived ones hidden. The order inside each group is the server's. */
fun visibleChats(list: List<FfiChat>): List<FfiChat> = list.filter { !it.archived }.sortedByDescending { it.pinned }

fun badge(n: Long): String = if (n > 99) "99+" else n.toString()
