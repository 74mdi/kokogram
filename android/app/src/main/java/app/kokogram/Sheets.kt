package app.kokogram

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType
import app.kokogram.design.userColor
import uniffi.kokogram_ffi.FfiChat

@Composable
fun NewChatSheet(m: Model) {
    val c = Kokogram.colors
    var q by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<String>>(emptyList()) }
    val me = m.state?.username
    LaunchedEffect(q) {
        if (q.isBlank()) { found = emptyList(); return@LaunchedEffect }
        kotlinx.coroutines.delay(200)
        found = m.searchUsers(q)
    }
    Sheet("new chat", "dm", { m.newChatOpen = false }) {
        TextBox(q, { q = it }, "find a username", Modifier.fillMaxWidth().padding(vertical = 8.dp))
        for (u in found) Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).clickable(role = Role.Button) { m.startChat(u) }, verticalAlignment = Alignment.CenterVertically) {
            Label(if (u.equals(me, true)) "$u (you)" else u, KokogramType.base, userColor(c, u))
        }
        if (q.isNotBlank() && found.isEmpty()) Label("no one found", KokogramType.sm, c.ink3, Modifier.padding(top = 8.dp))
    }
}

/** Search inside the open chat. Results come from the local history, newest first. */
@Composable
fun SearchSheet(m: Model) {
    val c = Kokogram.colors
    var q by remember { mutableStateOf("") }
    val hits = remember(q) { if (q.isBlank()) emptyList() else m.searchMessages(q.trim()) }
    Sheet("search", "search", { m.searchOpen = false }) {
        TextBox(q, { q = it }, "words in this chat", Modifier.fillMaxWidth())
        Spacer(Modifier.height(8.dp))
        if (q.isNotBlank() && hits.isEmpty()) KText("nothing found", KokogramType.sm, c.ink3)
        for (h in hits) {
            Column(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                KText(h.author, KokogramType.xs, userColor(c, h.author))
                KText(h.content, KokogramType.base, c.ink)
            }
        }
    }
}

/**
 * Safety numbers for the other person's devices, plus the per-chat switches. Comparing the numbers
 * out loud or in person is the only way to know nobody sits between you.
 */
@Composable
fun ChatSheet(m: Model, chat: FfiChat) {
    val c = Kokogram.colors
    LaunchedEffect(chat.id) { m.loadBlocked() }
    val numbers = remember(chat.peer, m.keyChanged) { if (chat.kind == "self") emptyList() else m.core.safetyNumbers(chat.peer) }
    Sheet(chatTitle(chat), "shield", { m.chatSheetOpen = false }) {
        if (chat.kind != "self") {
            Label("safety numbers", KokogramType.mdMedium, c.ink)
            Label("Compare these with ${chat.peer}, in person or on a call. If they match, nobody is in between.", KokogramType.xs, c.ink3, Modifier.padding(top = 2.dp, bottom = 6.dp))
            if (numbers.isEmpty()) Label("no devices known yet", KokogramType.sm, c.ink3)
            for (n in numbers) {
                Label("device ${n.device}", KokogramType.xs, c.ink3, Modifier.padding(top = 6.dp))
                Label(n.number.chunked(5).joinToString(" "), KokogramType.base.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace), c.ink)
            }
            if (m.keyChanged == chat.peer) {
                Label("${chat.peer}'s key changed. Messages to them are held until you accept the new number.", KokogramType.sm, c.danger, Modifier.padding(top = 8.dp))
                TextAction("accept the new number", { m.acceptKeyChange(chat.peer) }, primary = true)
            }
        }
        Spacer(Modifier.height(12.dp))
        Toggle("pinned", chat.pinned) { m.setFlag(chat.id, pinned = it) }
        Toggle("muted", chat.muted) { m.setFlag(chat.id, muted = it) }
        Toggle("archived", chat.archived) { m.setFlag(chat.id, archived = it) }
        if (chat.kind != "self") {
            val blocked = chat.peer in m.blocked
            TextAction(if (blocked) "unblock ${chat.peer}" else "block ${chat.peer}", { m.setBlocked(chat.peer, !blocked) }, danger = !blocked)
        }
    }
}
