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
    if (m.settingsOpen) {
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f)) { AppearanceSheet(m) }
            BottomBar(m)
        }
        return
    }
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
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Avatar(m, st?.username ?: m.username, size = 32.dp)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                KText(st?.username ?: m.username, KokogramType.mdMedium, c.ink, maxLines = 1)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(7.dp).clip(CircleShape).background(if (m.online) c.ok else c.warn))
                    Spacer(Modifier.width(5.dp))
                    KText(if (m.online) "online" else "offline", KokogramType.xs, c.ink3, maxLines = 1)
                }
            }
        }
        // A notice raised at sign-in belongs on the first screen a person sees, not only inside a chat they may not open.
        ChatListNotice(m.notice, m.error) { m.notice = null; m.error = null }
        val all = st?.chats ?: emptyList()
        val archived = archivedChats(all)
        val shown = remember { mutableStateOf(false) }
        LazyColumn(Modifier.weight(1f)) {
            items(visibleChats(all), key = { it.id }) { ch -> ChatRow(m, ch, m.chatId == ch.id) { m.open(ch.id) } }
            // Archived chats stay out of the list until asked for, and there is always a way to ask.
            if (archived.isNotEmpty()) {
                item(key = "archived-header") { ArchivedHeader(archived.size, shown.value) { shown.value = !shown.value } }
                if (shown.value) items(archived, key = { "archived-" + it.id }) { ch -> ArchivedRow(m, ch) }
            }
        }
        BottomBar(m)
    }
}

/**
 * The chat list's one line for what the app has to say that is not a chat.
 *
 * It is a separate composable so a test can draw exactly what the list draws: a new device lands here, so this is where
 * the new-device notice has to be, and "it is set on the model" is not the same claim as "it is on this screen".
 */
@Composable
internal fun ChatListNotice(notice: String?, error: String?, clear: () -> Unit) {
    (notice ?: error)?.let { NoticeLine(it, clear) }
}

/** The way back to an archived chat. Archiving hides a chat, it does not delete it, so the door opens both ways. */
@Composable
private fun ArchivedHeader(count: Int, expanded: Boolean, onToggle: () -> Unit) {
    val c = Kokogram.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = COMPACT).clip(RoundedCornerShape(Kokogram.shape.md.dp))
            .clickable(role = Role.Button, onClick = onToggle).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KText("Archived ($count)", KokogramType.xs, c.ink3, maxLines = 1)
        Spacer(Modifier.weight(1f))
        KText(if (expanded) "hide" else "show", KokogramType.xs, c.ink3, maxLines = 1)
    }
}

/** One archived chat, with the control that puts it back in the list. */
@Composable
private fun ArchivedRow(m: Model, ch: FfiChat) {
    val c = Kokogram.colors
    Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        KText(chatTitle(ch) { n -> m.displayName(n) }, KokogramType.base, c.ink2, maxLines = 1)
        Spacer(Modifier.weight(1f))
        KText(
            "restore",
            KokogramType.xs,
            c.accent,
            modifier = Modifier.clip(RoundedCornerShape(Kokogram.shape.md.dp)).clickable(role = Role.Button) { m.setFlag(ch.id, archived = false) }.padding(8.dp),
            maxLines = 1,
        )
    }
}

@Composable
private fun ChatRow(m: Model, ch: FfiChat, on: Boolean, onClick: () -> Unit) {
    val c = Kokogram.colors
    val unread = m.unread(ch.id)
    val title = chatTitle(ch) { n -> m.displayName(n) }
    val tint = if (on || unread > 0) c.ink else c.ink2
    Row(
        Modifier.fillMaxWidth().heightIn(min = COMPACT).padding(horizontal = 8.dp, vertical = 1.dp)
            .clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(if (on) c.highlight else Color.Transparent)
            .semantics { selected = on; if (unread > 0) contentDescription = "$title, $unread unread" }
            .clickable(role = Role.Tab, onClick = onClick).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (ch.kind == "dm") { PresenceDot(m.userOnline(ch.peer)); Spacer(Modifier.width(8.dp)) }
        // A picture says more in a 32dp square than the word for it does.
        val thumb = m.lastMessageId(ch.id)?.let { remember(it) { pictureThumb(m, it) } }
        if (thumb != null) {
            androidx.compose.foundation.Image(bitmap = thumb, contentDescription = null, contentScale = androidx.compose.ui.layout.ContentScale.Crop, modifier = Modifier.size(32.dp).clip(RoundedCornerShape(6.dp)))
            Spacer(Modifier.width(8.dp))
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            KText(title, if (unread > 0) KokogramType.mdMedium else KokogramType.base, tint, maxLines = 1)
            // The picture is right there; the word for it adds nothing. A caption still shows.
            val preview = m.preview(ch.id).let { if (thumb != null && it == IMAGE_PLACEHOLDER) "" else it }
            if (preview.isNotEmpty()) KText(preview, KokogramType.xs, c.ink3, maxLines = 1)
        }
        if (ch.pinned) KIcon("pin", "pinned", size = 14.dp, tint = c.ink3)
        if (ch.muted) KIcon("bell-off", "muted", size = 14.dp, tint = c.ink3)
        // A muted chat keeps its count, quietly: muting is about sound, not about pretending nothing arrived.
        unreadBadge(unread, ch.muted)?.let { b ->
            Box(Modifier.padding(start = 6.dp).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(if (b.quiet) c.surface2 else c.accent).padding(horizontal = 6.dp, vertical = 1.dp)) {
                KText(b.count, KokogramType.xs, if (b.quiet) c.ink2 else c.onAccent)
            }
        }
    }
}

internal const val CHAT_TAB_ICON = "dm"

@Composable
internal fun HomeBottomBar(settings: Boolean, onChats: () -> Unit, onNew: () -> Unit, onSettings: () -> Unit) {
    val c = Kokogram.colors
    Column(Modifier.fillMaxWidth().background(c.surface)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(c.line))
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BottomTab(CHAT_TAB_ICON, "chats", !settings, onChats)
            Box(
                Modifier.size(48.dp).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.surface2)
                    .clickable(role = Role.Button, onClick = onNew).semantics { contentDescription = "new chat" },
                contentAlignment = Alignment.Center,
            ) { KIcon("plus", null, tint = c.ink) }
            BottomTab("settings", "settings", settings, onSettings)
        }
    }
}

@Composable
private fun BottomBar(m: Model) = HomeBottomBar(
    m.settingsOpen,
    onChats = { m.settingsOpen = false; m.open(null) },
    onNew = { m.newChatOpen = true },
    onSettings = { m.settingsOpen = true },
)

@Composable
private fun BottomTab(iconName: String, label: String, selected: Boolean, onClick: () -> Unit) {
    val c = Kokogram.colors
    Column(
        Modifier.widthIn(min = 72.dp).heightIn(min = 48.dp).clip(RoundedCornerShape(Kokogram.shape.md.dp))
            .background(if (selected) c.surface2 else Color.Transparent).clickable(role = Role.Tab, onClick = onClick)
            .semantics { this.selected = selected; contentDescription = label },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        KIcon(iconName, null, tint = if (selected) c.accent else c.ink2, size = 18.dp)
        KText(label, KokogramType.xs, if (selected) c.accent else c.ink2, maxLines = 1)
    }
}
