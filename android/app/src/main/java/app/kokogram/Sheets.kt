package app.kokogram

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
    var group by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    var members by remember { mutableStateOf("") }
    Sheet(if (group) "new group" else "new chat", if (group) "members" else "dm", { m.newChatOpen = false }) {
        if (group) {
            TextBox(name, { name = it }, "group name", Modifier.fillMaxWidth().padding(vertical = 8.dp))
            TextBox(members, { members = it }, "members, separated by commas (up to 7)", Modifier.fillMaxWidth())
            val names = members.split(',', ' ').map { it.trim().trimStart('@') }.filter { it.isNotEmpty() }
            TextAction("make group", { m.startGroup(name, names) }, primary = true)
            return@Sheet
        }
        TextAction("make a group instead", { group = true })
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
        val clock = remember { java.time.format.DateTimeFormatter.ofPattern("HH:mm").withZone(java.time.ZoneId.systemDefault()) }
        for (h in hits) {
            Column(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    KText(h.author, KokogramType.xs, userColor(c, h.author))
                    Spacer(Modifier.width(8.dp))
                    // When it was said, beside who said it: two matching lines with no time leave a person
                    // reading every result to find the one they meant.
                    KText(clock.format(java.time.Instant.ofEpochSecond(h.created)), KokogramType.xs, c.ink3)
                }
                val marked = buildAnnotatedString {
                    for (part in searchParts(searchWindow(h.content, q.trim()), q.trim())) {
                        if (part.hit) withStyle(SpanStyle(background = c.highlight)) { append(part.text) } else append(part.text)
                    }
                }
                Text(marked, color = c.ink, fontSize = 15.sp)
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
    val group = chat.kind == "group"
    val numbers = remember(chat.peer, m.keyChanged) { if (chat.kind == "dm") m.core.safetyNumbers(chat.peer) else emptyList() }
    Sheet(chatTitle(chat), if (group) "members" else "shield", { m.chatSheetOpen = false }) {
        Row(Modifier.fillMaxWidth().padding(bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Avatar(m, chat.peer, size = 56.dp)
            Spacer(Modifier.width(12.dp))
            Column {
                Label(chatTitle(chat), KokogramType.mdMedium, c.ink)
                Label(if (group) "${chat.members.size} members · owner ${chat.owner}" else if (m.userOnline(chat.peer)) "online" else "offline", KokogramType.sm, if (!group && m.userOnline(chat.peer)) c.ok else c.ink3)
            }
        }
        if (group) GroupMembers(m, chat)
        if (chat.kind == "dm") {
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
        if (chat.kind == "dm") {
            val blocked = chat.peer in m.blocked
            TextAction(if (blocked) "unblock ${chat.peer}" else "block ${chat.peer}", { m.setBlocked(chat.peer, !blocked) }, danger = !blocked)
        }
    }
}

@Composable
private fun GroupMembers(m: Model, chat: FfiChat) {
    val c = Kokogram.colors
    val me = m.state?.username
    val isOwner = chat.owner == me
    var add by remember { mutableStateOf("") }
    Label("members", KokogramType.mdMedium, c.ink)
    for (u in chat.members) Row(Modifier.fillMaxWidth().heightIn(min = COMPACT), verticalAlignment = Alignment.CenterVertically) {
        Label(if (u == chat.owner) "$u (owner)" else u, KokogramType.base, userColor(c, u), Modifier.weight(1f))
        if (u != chat.owner && (isOwner || u == me)) TextAction(if (u == me) "leave" else "remove", {
            if (u == me) m.chatSheetOpen = false
            m.removeMember(chat.id, u)
        }, danger = true)
    }
    if (isOwner) {
        TextBox(add, { add = it }, "add a member", Modifier.fillMaxWidth().padding(vertical = 8.dp))
        TextAction("add", { m.addMember(chat.id, add); add = "" }, primary = true)
    }
}
