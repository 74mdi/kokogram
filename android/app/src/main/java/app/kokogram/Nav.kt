package app.kokogram

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.rememberDrawerState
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
import app.kokogram.design.userColor
import kotlinx.coroutines.launch
import uniffi.kokogram_ffi.FfiChannel
import uniffi.kokogram_ffi.FfiServer

/** The whole signed-in app: a modal drawer on phones, a persistent rail and list from 600dp, plus members from 840dp. */
@Composable
fun Shell(m: Model) {
    val c = Kokogram.colors
    val panes = Panes.of(LocalConfiguration.current.screenWidthDp.toFloat())
    val st = m.state
    val server = activeServer(st?.servers ?: emptyList(), m.serverId, m.channelId)
    val wide = panes == Panes.DESKTOP
    val listW = if (wide) 280.dp else 240.dp

    if (panes.rail) {
        Row(Modifier.fillMaxSize()) {
            NavPane(m, server, listW) { m.open(it) }
            Box(Modifier.width(1.dp).fillMaxHeight().background(c.line))
            Box(Modifier.weight(1f)) { Content(m, null) }
            if (panes.members && m.channelId != null && server != null && server.channels.any { it.id == m.channelId }) {
                Box(Modifier.width(1.dp).fillMaxHeight().background(c.line))
                MemberPanel(server, if (wide) 260.dp else 220.dp, m::userOnline) { m.memberOf = server.id to it }
            }
        }
        return
    }

    val drawer = rememberDrawerState(if (m.channelId == null) DrawerValue.Open else DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    LaunchedEffect(m.channelId) { if (m.channelId == null) drawer.open() else drawer.close() }
    // Opening the drawer drops the keyboard; closing it brings the keyboard back if it was up.
    val focusManager = androidx.compose.ui.platform.LocalFocusManager.current
    val view = androidx.compose.ui.platform.LocalView.current
    @OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
    val imeUp = WindowInsets.isImeVisible
    val imeNow by rememberUpdatedState(imeUp)
    var restore by remember { mutableStateOf(false) }
    LaunchedEffect(drawer.targetValue) {
        if (drawer.targetValue == DrawerValue.Open) {
            restore = imeNow
            focusManager.clearFocus(); (view.context as? android.app.Activity)?.window?.let { w -> androidx.core.view.WindowCompat.getInsetsController(w, view).hide(androidx.core.view.WindowInsetsCompat.Type.ime()) }
        } else if (restore) {
            restore = false
            if (m.channelId != null) m.refocus++
        }
    }
    BackHandler(m.channelId != null && drawer.isClosed) { m.open(null) }
    ModalNavigationDrawer(
        drawerContent = {
            ModalDrawerSheet(drawerContainerColor = c.surface, drawerContentColor = c.ink, drawerShape = RoundedCornerShape(topEnd = Kokogram.shape.lg.dp, bottomEnd = Kokogram.shape.lg.dp), modifier = Modifier.widthIn(max = 336.dp)) {
                NavPane(m, server, 264.dp) { m.open(it) }
            }
        },
        drawerState = drawer,
        scrimColor = c.scrim,
    ) { Content(m) { scope.launch { drawer.open() } } }
}

@Composable
private fun Content(m: Model, onMenu: (() -> Unit)?) {
    val c = Kokogram.colors
    if (m.channelId != null) ChatScreen(m, onMenu)
    else Box(Modifier.fillMaxSize().background(c.bg), contentAlignment = Alignment.Center) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            KText("kokogram", KokogramType.xl, c.ink)
            Spacer(Modifier.height(8.dp))
            KText(if (onMenu != null) "open the menu and pick a channel" else "pick a channel", KokogramType.sm, c.ink3)
        }
    }
}

/** The server rail and the channel list beside it. */
@Composable
fun NavPane(m: Model, server: FfiServer?, listWidth: Dp, onOpen: (Long) -> Unit) {
    val c = Kokogram.colors
    val st = m.state
    Row(Modifier.fillMaxHeight().background(c.surface)) {
        Column(Modifier.width(56.dp).fillMaxHeight().background(c.bg).padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            val dmUnread = st?.dms?.sumOf { it.unread } ?: 0L
            Tile("dm", null, "direct messages", m.dmMode, dmUnread) { m.dmMode = true }
            for (s in st?.servers ?: emptyList()) {
                Tile(null, s, s.name, !m.dmMode && s.id == server?.id, s.channels.sumOf { it.unread }) { m.dmMode = false; m.serverId = s.id }
            }
            IconBtn("plus", "create or join a server", { m.addServerOpen = true })
            Spacer(Modifier.weight(1f))
            IconBtn("settings", "appearance", { m.settingsOpen = true })
        }
        Column(Modifier.width(listWidth).fillMaxHeight()) {
            val title = if (m.dmMode) "direct messages" else server?.name ?: "kokogram"
            Row(Modifier.fillMaxWidth().height(COMPACT).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                KText(title, KokogramType.mdMedium, c.ink, Modifier.weight(1f), maxLines = 1)
                if (m.dmMode) IconBtn("plus", "new message", { m.newMessageOpen = true })
                else if (server != null) IconBtn("settings", "settings for ${server.name}", { m.serverSettings = server.id })
            }
            LazyColumn(Modifier.weight(1f)) {
                if (m.dmMode) {
                    items(st?.dms ?: emptyList(), key = { it.id }) { d -> ChannelRow("@", d, m.channelId == d.id, presence = m.userOnline(d.name)) { onOpen(d.id) } }
                } else if (server != null) {
                    for (sec in sections(server)) {
                        sec.title?.let { t -> item(key = "cat-$t") { KText(t.lowercase(), KokogramType.xs, c.ink3, Modifier.padding(start = 16.dp, top = 14.dp, bottom = 4.dp), maxLines = 1) } }
                        items(sec.channels, key = { it.id }) { ch -> ChannelRow("#", ch, m.channelId == ch.id) { onOpen(ch.id) } }
                    }
                }
            }
            Row(Modifier.fillMaxWidth().background(c.surface2).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(if (m.online) c.ok else c.warn))
                Spacer(Modifier.width(8.dp))
                KText(st?.username ?: "", KokogramType.sm, c.ink, Modifier.weight(1f), maxLines = 1)
                IconBtn("logout", "sign out", { m.signOut() })
            }
        }
    }
}

@Composable
private fun Tile(icon: String?, server: FfiServer?, desc: String, on: Boolean, unread: Long, onClick: () -> Unit) {
    val c = Kokogram.colors
    val side = COMPACT
    Box(Modifier.size(side + 8.dp), contentAlignment = Alignment.Center) {
        Box(
            Modifier.size(side).semantics { contentDescription = if (unread > 0) "$desc, $unread unread" else desc; selected = on }
                .clickable(role = Role.Tab, onClick = onClick),
            contentAlignment = Alignment.Center,
        ) {
            if (server != null) ServerGlyph(server, side, on)
            else Box(Modifier.size(side).clip(RoundedCornerShape(if (on) 14.dp else Kokogram.shape.md.dp)).background(if (on) c.accent else c.surface2), contentAlignment = Alignment.Center) {
                KIcon(icon ?: "dm", null, tint = if (on) c.onAccent else c.ink)
            }
        }
        if (unread > 0 && !on) Box(Modifier.align(Alignment.TopEnd).size(10.dp).clip(CircleShape).background(c.mention))
    }
}

@Composable
private fun ChannelRow(prefix: String, ch: FfiChannel, on: Boolean, presence: Boolean? = null, onClick: () -> Unit) {
    val c = Kokogram.colors
    val tint = if (on) c.ink else if (ch.unread > 0) c.ink else c.ink2
    Row(
        Modifier.fillMaxWidth().heightIn(min = COMPACT).padding(horizontal = 8.dp, vertical = 1.dp)
            .clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(if (on) c.highlight else Color.Transparent)
            .semantics { selected = on; if (ch.unread > 0) contentDescription = "${ch.name}, ${ch.unread} unread" }
            .clickable(role = Role.Tab, onClick = onClick).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KText(prefix, KokogramType.base, c.ink3)
        Spacer(Modifier.width(8.dp))
        if (presence != null) { PresenceDot(presence); Spacer(Modifier.width(8.dp)) }
        KText(ch.name, if (ch.unread > 0) KokogramType.mdMedium else KokogramType.base, tint, Modifier.weight(1f), maxLines = 1)
        if (ch.unread > 0) Box(Modifier.clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.accent).padding(horizontal = 6.dp, vertical = 1.dp)) {
            KText(badge(ch.unread), KokogramType.xs, c.onAccent)
        }
    }
}

@Composable
fun MemberPanel(server: FfiServer, width: Dp, online: (String) -> Boolean, onMember: (String) -> Unit) {
    val c = Kokogram.colors
    val list = remember(server.members) { orderedMembers(server.members) }
    Column(Modifier.width(width).fillMaxHeight().background(c.surface)) {
        Row(Modifier.fillMaxWidth().height(COMPACT).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            KText("members", KokogramType.mdMedium, c.ink, Modifier.weight(1f))
            KText("${list.size}", KokogramType.sm, c.ink3, Modifier.padding(end = 16.dp))
        }
        LazyColumn {
            items(list, key = { it.username }) { mem ->
                Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).clickable(role = Role.Button) { onMember(mem.username) }.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    PresenceDot(online(mem.username)); Spacer(Modifier.width(8.dp))
                    KText(mem.username, KokogramType.base, userColor(c, mem.username), Modifier.weight(1f), maxLines = 1)
                    if (mem.role != uniffi.kokogram_ffi.FfiRole.MEMBER) KText(roleLabel(mem.role), KokogramType.xs, c.ink3)
                }
            }
        }
    }
}
