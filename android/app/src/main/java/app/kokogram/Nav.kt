package app.kokogram

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType
import uniffi.kokogram_ffi.FfiChat

/** The whole signed-in app: the chat list beside the open chat from 600dp, one or the other below that. */
@Composable
fun Shell(m: Model) {
    val c = Kokogram.colors
    if (twoPanes(LocalConfiguration.current.screenWidthDp.toFloat())) {
        Row(Modifier.fillMaxSize()) {
            ChatList(m, 280.dp)
            Box(Modifier.width(1.dp).fillMaxHeight().background(c.line))
            Box(Modifier.weight(1f)) { Content(m, null) }
        }
        return
    }
    BackHandler(m.chatId != null) { m.open(null) }
    if (m.chatId != null) Content(m, { m.open(null) }) else ChatList(m, null)
}

@Composable
private fun Content(m: Model, onBack: (() -> Unit)?) {
    val c = Kokogram.colors
    if (m.chatId != null) ChatScreen(m, onBack)
    else Box(Modifier.fillMaxSize().background(c.bg), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            KText("kokogram", KokogramType.xl, c.ink)
            Spacer(Modifier.height(8.dp))
            KText("pick a chat or start a new one", KokogramType.sm, c.ink3)
        }
    }
}

/** Every chat that is not archived, with the account row at the bottom. A null width fills the screen. */
@Composable
fun ChatList(m: Model, width: Dp?) {
    val c = Kokogram.colors
    val st = m.state
    Column((if (width != null) Modifier.width(width) else Modifier.fillMaxSize()).fillMaxHeight().background(c.surface)) {
        Row(Modifier.fillMaxWidth().height(COMPACT).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            KText("kokogram", KokogramType.mdMedium, c.ink, Modifier.weight(1f), maxLines = 1)
            IconBtn("plus", "new chat", { m.newChatOpen = true })
            IconBtn("settings", "settings", { m.settingsOpen = true })
        }
        LazyColumn(Modifier.weight(1f)) {
            items(visibleChats(st?.chats ?: emptyList()), key = { it.id }) { ch -> ChatRow(m, ch, m.chatId == ch.id) { m.open(ch.id) } }
        }
        Row(Modifier.fillMaxWidth().background(c.surface2).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(if (m.online) c.ok else c.warn))
            Spacer(Modifier.width(8.dp))
            KText(st?.username ?: "", KokogramType.sm, c.ink, Modifier.weight(1f), maxLines = 1)
            IconBtn("logout", "sign out", { m.signOut() })
        }
    }
}

@Composable
private fun ChatRow(m: Model, ch: FfiChat, on: Boolean, onClick: () -> Unit) {
    val c = Kokogram.colors
    val unread = m.unread(ch.id)
    val title = chatTitle(ch)
    val tint = if (on || unread > 0) c.ink else c.ink2
    Row(
        Modifier.fillMaxWidth().heightIn(min = COMPACT).padding(horizontal = 8.dp, vertical = 1.dp)
            .clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(if (on) c.highlight else Color.Transparent)
            .semantics { selected = on; if (unread > 0) contentDescription = "$title, $unread unread" }
            .clickable(role = Role.Tab, onClick = onClick).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (ch.kind == "dm") { PresenceDot(m.userOnline(ch.peer)); Spacer(Modifier.width(8.dp)) }
        KText(title, if (unread > 0) KokogramType.mdMedium else KokogramType.base, tint, Modifier.weight(1f), maxLines = 1)
        if (ch.pinned) KIcon("pin", "pinned", size = 14.dp, tint = c.ink3)
        if (ch.muted) KIcon("bell-off", "muted", size = 14.dp, tint = c.ink3)
        if (unread > 0 && !ch.muted) Box(Modifier.padding(start = 6.dp).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.accent).padding(horizontal = 6.dp, vertical = 1.dp)) {
            KText(badge(unread), KokogramType.xs, c.onAccent)
        }
    }
}
