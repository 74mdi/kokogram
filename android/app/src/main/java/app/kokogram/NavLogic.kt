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

/**
 * The archived chats, kept out of the way until asked for. Without a way to ask, archiving is a one-way door: the chat
 * leaves the list and the only control that could bring it back sits inside the chat itself.
 */
fun archivedChats(list: List<FfiChat>): List<FfiChat> = list.filter { it.archived }

fun badge(n: Long): String = if (n > 99) "99+" else n.toString()

/** What a chat row draws for waiting messages, and whether it draws it quietly. */
data class UnreadBadge(val count: String, val quiet: Boolean)

/**
 * How long a typing line stays up after the last frame. The core sends at most one typing frame every three seconds
 * (see `typing` in kokogram-client-core), so a window that short lets the line drop out between frames while the person
 * is still typing: the reader is told nobody is typing when somebody is. Five seconds is the window the web, the desktop
 * and iOS already use.
 */
internal const val TYPING_WINDOW_MS = 5_000L

/** Whether a typing line whose last frame arrived at [lastFrameMs] is still true at [nowMs]. */
fun typingShown(lastFrameMs: Long, nowMs: Long): Boolean = nowMs - lastFrameMs < TYPING_WINDOW_MS

/**
 * The unread count a chat row draws. Muting is about sound: a muted chat still says how many messages are waiting,
 * drawn quietly. Hiding the count made an unread chat look empty, which is the one thing a chat list must never do.
 */
fun unreadBadge(unread: Long, muted: Boolean): UnreadBadge? =
    if (unread <= 0) null else UnreadBadge(badge(unread), quiet = muted)
