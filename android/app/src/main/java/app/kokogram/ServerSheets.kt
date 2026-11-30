package app.kokogram

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType
import app.kokogram.design.userColor
import java.time.ZoneId
import uniffi.kokogram_ffi.*

fun iconFont(name: String): FontFamily = when (name) { "serif" -> FontFamily.Serif; "mono" -> FontFamily.Monospace; "cursive" -> FontFamily.Cursive; else -> FontFamily.SansSerif }

/** The server's rail tile face: its glyph icon if it has one, else its first letter. */
@Composable
fun ServerGlyph(s: FfiServer, size: androidx.compose.ui.unit.Dp, on: Boolean) {
    val c = Kokogram.colors
    val icon = s.icon
    val fg = icon?.let { parseAccent(it.fg) } ?: if (on) c.onAccent else c.ink
    val bg = icon?.let { parseAccent(it.bg) } ?: if (on) c.accent else c.surface2
    Box(Modifier.size(size).clip(RoundedCornerShape(if (on) 14.dp else Kokogram.shape.md.dp)).background(bg), contentAlignment = Alignment.Center) {
        androidx.compose.foundation.text.BasicText(icon?.letter ?: s.name.take(1).uppercase(), style = KokogramType.mdMedium.copy(color = fg, fontFamily = icon?.let { iconFont(it.font) } ?: KokogramType.mdMedium.fontFamily))
    }
}

@Composable
private fun Section(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 6.dp)) {
        Label(title, KokogramType.sm, Kokogram.colors.ink2, Modifier.padding(bottom = 4.dp))
        content()
    }
}

/** One renamable, deletable line: channels and categories. */
@Composable
private fun EditRow(prefix: String, name: String, onRename: (String) -> Unit, onDelete: () -> Unit) {
    var text by remember(name) { mutableStateOf(name) }
    var sure by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Label(prefix, KokogramType.base, Kokogram.colors.ink3, Modifier.padding(end = 6.dp))
        TextBox(text, { text = it }, "name", Modifier.weight(1f), onDone = { if (channelNameOk(text) && text != name) onRename(text.trim()) })
        if (text.trim() != name && channelNameOk(text)) TextAction("save", { onRename(text.trim()) })
        else if (sure) TextAction("really delete", { onDelete(); sure = false }, danger = true)
        else IconBtn("trash", "delete $name", { sure = true }, tint = Kokogram.colors.danger)
    }
}

@Composable
private fun AddRow(hint: String, onAdd: (String) -> Unit) {
    var text by remember { mutableStateOf("") }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        TextBox(text, { text = it }, hint, Modifier.weight(1f), onDone = { if (channelNameOk(text)) { onAdd(text.trim()); text = "" } })
        IconBtn("plus", "add", { if (channelNameOk(text)) { onAdd(text.trim()); text = "" } }, enabled = channelNameOk(text), tint = if (channelNameOk(text)) Kokogram.colors.accent else Kokogram.colors.ink3)
    }
}

@Composable
fun ServerSettingsSheet(m: Model, serverId: Long) {
    val c = Kokogram.colors
    val s = m.state?.servers?.firstOrNull { it.id == serverId }
    val close = { m.serverSettings = null }
    if (s == null) { close(); return }
    val admin = canManage(s.role)
    var name by remember(s.name) { mutableStateOf(s.name) }
    var letter by remember(s.icon) { mutableStateOf(s.icon?.letter ?: s.name.take(1).uppercase()) }
    var font by remember(s.icon) { mutableStateOf(s.icon?.font ?: "sans") }
    var fg by remember(s.icon) { mutableStateOf(s.icon?.fg ?: "#111110") }
    var bg by remember(s.icon) { mutableStateOf(s.icon?.bg ?: "#e6c274") }
    var invite by remember { mutableStateOf<String?>(null) }
    val clip = LocalClipboardManager.current
    val iconValid = iconOk(letter, fg, bg)

    Sheet(s.name, "settings", close) {
        if (admin) {
            Section("Name") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextBox(name, { name = it }, "server name", Modifier.weight(1f))
                    TextAction("save", { m.act { m.core.updateServer(s.id, name.trim(), null) } }, enabled = channelNameOk(name) && name.trim() != s.name)
                }
            }
            Section("Icon") {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    val preview = FfiServer(s.id, s.name, s.role, emptyList(), emptyList(), emptyList(), if (iconValid) FfiIcon(letter, font, fg, bg) else null)
                    ServerGlyph(preview, COMPACT, false)
                    TextBox(letter, { letter = it.take(2).let { v -> if (v.codePointCount(0, v.length) > 1) v.substring(0, v.offsetByCodePoints(0, 1)) else v } }, "letter", Modifier.width(72.dp), error = !iconValid && letter.isNotEmpty())
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        TextBox(fg, { fg = it }, "text color", Modifier.fillMaxWidth(), error = parseAccent(fg) == null)
                        TextBox(bg, { bg = it }, "background", Modifier.fillMaxWidth(), error = parseAccent(bg) == null)
                    }
                }
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    for (f in listOf("sans", "serif", "mono", "cursive")) Chip(f, font == f) { font = f }
                }
                Row {
                    TextAction("save icon", { m.act { m.core.updateServer(s.id, null, FfiIcon(letter, font, fg.lowercase(), bg.lowercase())) } }, enabled = iconValid, primary = true)
                    if (s.icon != null) TextAction("remove icon", { m.act { m.core.clearServerIcon(s.id) } })
                }
            }
        }
        Section("Channels") {
            for (ch in s.channels) {
                if (admin) EditRow("#", ch.name, { n -> m.act { m.core.renameChannel(ch.id, n) } }, { m.act { if (m.channelId == ch.id) m.open(null); m.core.deleteChannel(ch.id) } })
                if (admin && s.categories.isNotEmpty()) Row(Modifier.horizontalScroll(rememberScrollState()).padding(bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    val placed = s.categories.any { it.id == ch.category }
                    Chip("none", !placed) { if (placed) m.act { m.core.setChannelCategory(ch.id, null) } }
                    for (cat in s.categories.asReversed()) Chip(cat.name, ch.category == cat.id) { if (ch.category != cat.id) m.act { m.core.setChannelCategory(ch.id, cat.id) } }
                }
                else Label("# ${ch.name}", KokogramType.base, c.ink, Modifier.heightIn(min = COMPACT).padding(top = 8.dp))
            }
            if (admin) AddRow("new channel") { n -> m.act { m.core.createChannel(s.id, n) } }
        }
        Section("Categories") {
            if (admin) AddRow("new category") { n -> m.act { m.core.createCategory(s.id, n) } }
            for (cat in s.categories.asReversed()) {
                if (admin) EditRow("", cat.name, { n -> m.act { m.core.renameCategory(cat.id, n) } }, { m.act { m.core.deleteCategory(cat.id) } })
                else Label(cat.name, KokogramType.base, c.ink, Modifier.heightIn(min = COMPACT).padding(top = 8.dp))
            }
            if (s.categories.isEmpty() && !admin) Label("none", KokogramType.sm, c.ink3)
        }
        Section("Members (${s.members.size})") {
            for (mem in orderedMembers(s.members)) {
                Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).clickable(role = Role.Button) { m.memberOf = s.id to mem.username }, verticalAlignment = Alignment.CenterVertically) {
                PresenceDot(m.userOnline(mem.username)); Spacer(Modifier.width(8.dp))
                    Label(mem.username, KokogramType.base, userColor(c, mem.username), Modifier.weight(1f))
                    Label(roleLabel(mem.role), KokogramType.xs, c.ink3)
                }
            }
        }
        Section(if (s.role == FfiRole.OWNER) "Delete server" else "Leave server") {
            var open by remember { mutableStateOf(false) }
            var typed by remember { mutableStateOf("") }
            if (!open) TextAction(if (s.role == FfiRole.OWNER) "delete this server" else "leave this server", { open = true }, danger = true)
            else if (s.role == FfiRole.OWNER) {
                Label("Deletes ${s.name} with every channel and message, for everyone. This cannot be undone. Type its name to confirm.", KokogramType.sm, c.ink2, Modifier.padding(bottom = 4.dp))
                TextBox(typed, { typed = it }, "server name", Modifier.fillMaxWidth())
                Row {
                    TextAction("delete", { m.act { m.core.deleteServer(s.id, s.name) } }, enabled = typed == s.name, danger = true)
                    TextAction("cancel", { open = false; typed = "" })
                }
            } else Row {
                TextAction("leave ${s.name}", { m.act { m.core.leaveServer(s.id) } }, danger = true)
                TextAction("cancel", { open = false })
            }
        }
        if (admin) Section("Invite link") {
            invite?.let { code ->
                Label(code, KokogramType.base, c.ink, Modifier.padding(bottom = 4.dp))
                TextAction("copy", { clip.setText(AnnotatedString(code)) })
            }
            TextAction(if (invite == null) "create invite" else "new invite", { m.act { invite = m.core.createInvite(s.id) } }, primary = invite == null)
        }
    }
}

@Composable
fun MemberSheet(m: Model, serverId: Long, username: String) {
    val c = Kokogram.colors
    val s = m.state?.servers?.firstOrNull { it.id == serverId }
    val me = m.state?.username
    val close = { m.memberOf = null }
    var info by remember { mutableStateOf<FfiMemberInfo?>(null) }
    var failed by remember { mutableStateOf(false) }
    val clip = LocalClipboardManager.current
    val zone = remember { ZoneId.systemDefault() }
    LaunchedEffect(serverId, username, s?.members) {
        try { info = m.memberInfo(serverId, username); failed = false } catch (_: Exception) { failed = true }
    }
    val role = s?.members?.firstOrNull { it.username == username }?.role
    Sheet(username, "members", close) {
        if (failed && info == null) Label("Could not load this member. Check your connection.", KokogramType.sm, c.warn)
        info?.let { i ->
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 8.dp)) {
                Box(Modifier.size(10.dp).clip(androidx.compose.foundation.shape.CircleShape).background(if (i.online) c.ok else c.ink3))
                Spacer(Modifier.width(8.dp))
                Label(if (i.online) "online" else "offline", KokogramType.base, c.ink)
            }
            Fact("role", roleLabel(i.role))
            Fact("joined this server", fmtDate(i.joined, zone))
            Fact("account created", fmtDate(i.accountCreated, zone))
            Fact("messages here", i.messages.toString())
        }
        TextAction("copy username", { clip.setText(AnnotatedString(username)) })
        if (s != null && canManage(s.role) && role != null && username != me && role != FfiRole.OWNER) {
            Section("Manage") {
                Row {
                    if (s.role == FfiRole.OWNER) TextAction(if (role == FfiRole.ADMIN) "remove admin" else "make admin", { m.act { m.core.setAdmin(serverId, username, role != FfiRole.ADMIN) } })
                    var sure by remember { mutableStateOf(false) }
                    if (sure) TextAction("really remove", { m.act(done = close) { m.core.kick(serverId, username) } }, danger = true)
                    else TextAction("remove from server", { sure = true }, danger = true)
                }
            }
        }
    }
}

@Composable
private fun Fact(k: String, v: String) {
    Row(Modifier.fillMaxWidth().heightIn(min = 36.dp), verticalAlignment = Alignment.CenterVertically) {
        Label(k, KokogramType.sm, Kokogram.colors.ink2, Modifier.weight(1f))
        Label(v, KokogramType.base, Kokogram.colors.ink)
    }
}

@Composable
fun AddServerSheet(m: Model) {
    var name by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    Sheet("add a server", "plus", { m.addServerOpen = false }) {
        Section("Create a server") {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextBox(name, { name = it }, "server name", Modifier.weight(1f), onDone = { if (name.isNotBlank()) m.createServer(name.trim()) })
                TextAction("create", { m.createServer(name.trim()) }, enabled = name.isNotBlank(), primary = true)
            }
        }
        Section("Join with a code") {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextBox(code, { code = it }, "invite code", Modifier.weight(1f), onDone = { if (code.isNotBlank()) m.joinWithCode(code.trim()) })
                TextAction("join", { m.joinWithCode(code.trim()) }, enabled = code.isNotBlank(), primary = true)
            }
        }
    }
}

@Composable
fun NewMessageSheet(m: Model) {
    val c = Kokogram.colors
    val close = { m.newMessageOpen = false }
    var q by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<String>>(emptyList()) }
    val me = m.state?.username
    LaunchedEffect(q) {
        if (q.isBlank()) { found = emptyList(); return@LaunchedEffect }
        kotlinx.coroutines.delay(200)
        found = m.searchUsers(q)
    }
    Sheet("new message", "dm", close) {
        TextBox(q, { q = it }, "find a username", Modifier.fillMaxWidth().padding(vertical = 8.dp))
        for (u in found) Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).clickable(role = Role.Button) { m.startDm(u) }, verticalAlignment = Alignment.CenterVertically) {
            Label(if (u.equals(me, true)) "$u (you)" else u, KokogramType.base, userColor(c, u))
        }
        if (q.isNotBlank() && found.isEmpty()) Label("no one found", KokogramType.sm, c.ink3, Modifier.padding(top = 8.dp))
    }
}

/** The member list as a sheet, for screens too narrow for the side panel. */
@Composable
fun MembersSheet(m: Model, serverId: Long) {
    val c = Kokogram.colors
    val s = m.state?.servers?.firstOrNull { it.id == serverId } ?: return
    val list = remember(s.members) { orderedMembers(s.members) }
    Sheet("members, ${list.size}", "members", { m.membersOf = null }) {
        for (mem in list) {
            Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).clickable(role = Role.Button) { m.memberOf = s.id to mem.username }, verticalAlignment = Alignment.CenterVertically) {
                KText(mem.username, KokogramType.base, userColor(c, mem.username), Modifier.weight(1f), maxLines = 1)
                if (mem.role != uniffi.kokogram_ffi.FfiRole.MEMBER) KText(roleLabel(mem.role), KokogramType.xs, c.ink3)
            }
        }
    }
}

/** Search inside the open channel. Results come from the local cache, newest first. */
@Composable
fun SearchSheet(m: Model) {
    val c = Kokogram.colors
    var q by remember { mutableStateOf("") }
    val hits = remember(q) { if (q.isBlank()) emptyList() else m.searchMessages(q.trim()) }
    Sheet("search", "search", { m.searchOpen = false }) {
        TextBox(q, { q = it }, "words in this channel", Modifier.fillMaxWidth())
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
