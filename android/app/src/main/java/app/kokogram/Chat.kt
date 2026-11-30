package app.kokogram

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import kotlinx.coroutines.launch
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.*
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import app.kokogram.design.*
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import uniffi.kokogram_ffi.FfiMessage
import uniffi.kokogram_ffi.FfiRole

private const val TIME_W = 38f
private const val GAP = 8f

@Composable
fun ChatScreen(m: Model, onMenu: (() -> Unit)?) {
    val c = Kokogram.colors
    val st = m.state
    val me = st?.username ?: ""
    val channelId = m.channelId ?: return
    val server = st?.servers?.firstOrNull { sv -> sv.channels.any { it.id == channelId } }
    val name = server?.channels?.firstOrNull { it.id == channelId }?.name?.let { "# $it" }
        ?: st?.dms?.firstOrNull { it.id == channelId }?.name ?: ""
    val members = server?.members ?: emptyList()
    val known = remember(members) { members.map { it.username.lowercase() }.toSet() }
    val admins = remember(members) { members.filter { it.role != FfiRole.MEMBER }.map { it.username }.toSet() }
    val iAmAdmin = me in admins

    val zone = remember { ZoneId.systemDefault() }
    val rows by remember { derivedStateOf { buildRows(m.messages.toList(), m.openUnread, zone, LocalDate.now(zone)).asReversed() } }
    val clock = remember { DateTimeFormatter.ofPattern("HH:mm").withZone(zone) }
    val listState = rememberLazyListState()
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val reducedMotion = reduceMotion()
    // Quoted message to the top of the list's view; index 0 is the newest because the list is reversed.
    val jump: (Long) -> Unit = { id ->
        val at = rows.indexOfFirst { it.msg.id == id }
        if (at >= 0) scope.launch { if (reducedMotion) listState.scrollToItem(at) else listState.animateScrollToItem(at) }
    }
    val newest = rows.firstOrNull()?.msg?.let { it.clientId.ifEmpty { it.id.toString() } }
    LaunchedEffect(channelId, newest) { if (listState.firstVisibleItemIndex <= 1) listState.scrollToItem(0) }
    LaunchedEffect(listState, channelId) { snapshotFlow { listState.canScrollForward }.collect { if (!it) m.older() } }
    val away by remember { derivedStateOf { listState.firstVisibleItemIndex > 4 } }

    Column(Modifier.fillMaxSize().background(c.bg)) {
        val compact = !Panes.of(LocalConfiguration.current.screenWidthDp.toFloat()).members
        TopBar(name, m.online, onMenu = onMenu, onSearch = { m.searchOpen = true }, onMembers = if (compact && server != null) ({ m.membersOf = server.id }) else null, onSettings = { m.settingsOpen = true })
        (m.notice ?: m.error)?.let { Notice(it) { m.notice = null; m.error = null } }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val fs = LocalDensity.current.fontScale
            val longest = remember(rows) { rows.maxOfOrNull { it.msg.author.length } ?: 4 }
            val gutter = useGutter(maxWidth.value, fs, longest)
            val whoW = (longest.coerceIn(3, 16) * 8.2f + 4f) * fs
            LazyColumn(Modifier.fillMaxSize(), state = listState, reverseLayout = true, contentPadding = PaddingValues(vertical = 4.dp)) {
                items(rows, key = { it.msg.clientId.ifEmpty { it.msg.id.toString() } }) { r ->
                    val mention = r.msg.author != me && !r.msg.deleted && mentionsMe(r.msg.content, me)
                    SwipeToReply(r.msg.deleted.not(), { m.editing = null; m.reply = r.msg }) {
                        MessageItem(r, rows, me, mention, known, r.msg.author in admins, gutter, whoW, fs, clock, onJoin = { code -> m.join(code) }, onQuote = jump,
                            actions = MsgActions(r.msg, me, iAmAdmin, onReply = { m.editing = null; m.reply = r.msg }, onEdit = { m.reply = null; m.editing = r.msg }, onDelete = { m.delete(r.msg) }))
                    }
                }
            }
            if (rows.isEmpty() && m.loadingFirst) Skeleton()
            if (away) Box(
                Modifier.align(Alignment.BottomEnd).padding(12.dp).size(COMPACT).clip(RoundedCornerShape(Kokogram.shape.md.dp))
                    .background(c.surface2).border(1.dp, c.line, RoundedCornerShape(Kokogram.shape.md.dp))
                    .clickable(role = androidx.compose.ui.semantics.Role.Button) { listState.requestScrollToItem(0) },
                contentAlignment = Alignment.Center,
            ) { KIcon("chevron-down", "jump to latest", tint = c.ink) }
        }
        Typing(m.typing)
        Composer(m, name, members.map { it.username }, iAmAdmin)
    }
}

@Composable
private fun TopBar(title: String, online: Boolean, onMenu: (() -> Unit)?, onSearch: () -> Unit, onMembers: (() -> Unit)?, onSettings: () -> Unit) {
    val c = Kokogram.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (onMenu != null) IconBtn("menu", "channels", onMenu) else Spacer(Modifier.width(12.dp))
        Text(title, KokogramType.mdMedium, c.ink, Modifier.weight(1f), maxLines = 1)
        val state = if (online) "online" else "offline, messages send when you are back"
        Box(Modifier.size(COMPACT).semantics { contentDescription = state }, contentAlignment = Alignment.Center) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(if (online) c.ok else c.warn))
        }
        IconBtn("search", "search this channel", onSearch)
        if (onMembers != null) IconBtn("members", "members", onMembers)
        IconBtn("settings", "appearance", onSettings)
    }
}

@Composable
private fun Notice(text: String, onClose: () -> Unit) {
    val c = Kokogram.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.surface2).padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, KokogramType.sm, c.ink, Modifier.weight(1f).padding(vertical = 8.dp))
        IconBtn("close", "dismiss", onClose)
    }
}

@Composable
private fun Text(text: String, style: androidx.compose.ui.text.TextStyle, color: Color, modifier: Modifier = Modifier, maxLines: Int = Int.MAX_VALUE) {
    androidx.compose.foundation.text.BasicText(text, modifier, style.copy(color = color), maxLines = maxLines, overflow = TextOverflow.Ellipsis)
}

@Composable
private fun Typing(who: String?) {
    Box(Modifier.fillMaxWidth().height(18.dp).padding(horizontal = 16.dp)) {
        if (who != null) Text("$who is typing", KokogramType.xs, Kokogram.colors.ink2, maxLines = 1)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MessageItem(
    r: MsgRow, all: List<MsgRow>, me: String, mention: Boolean, known: Set<String>, authorAdmin: Boolean,
    gutter: Boolean, whoW: Float, fs: Float, clock: DateTimeFormatter, onJoin: (String) -> Unit, onQuote: (Long) -> Unit, actions: MsgActions,
) {
    var menu by remember { mutableStateOf(false) }
    val c = Kokogram.colors
    val msg = r.msg
    val mine = msg.author == me
    Column(Modifier.fillMaxWidth()) {
        if (r.unreadHere) Divider("unread", c.accent)
        r.day?.let { Divider(it, c.ink3) }
        val tint = if (mention) c.mention.copy(alpha = 0.08f) else Color.Transparent
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 8.dp).clip(RoundedCornerShape(Kokogram.shape.row.dp)).background(tint)
                .combinedClickable(onClick = {}, onLongClick = { menu = true }, onLongClickLabel = "message actions")
                .padding(horizontal = 4.dp, vertical = 2.dp),
        ) {
            if (menu) ActionsMenu(actions, mine) { menu = false }
            val quoted = msg.replyTo?.let { id -> all.firstOrNull { it.msg.id == id }?.msg }
            if (quoted != null) Box(Modifier.padding(start = if (gutter) ((TIME_W + GAP) * fs + whoW + GAP).dp else 0.dp, top = 4.dp, bottom = 2.dp)) { Quote(quoted) { onQuote(quoted.id) } }
            val time = clock.format(java.time.Instant.ofEpochMilli(msg.created))
            val body: @Composable () -> Unit = { Body(msg, mine, known, authorAdmin, onJoin) { menu = true } }
            if (gutter) {
                Row(Modifier.semantics(mergeDescendants = true) {}) {
                    Box(Modifier.width((TIME_W * fs).dp).padding(top = 2.dp)) { Text(time, KokogramType.xs, c.ink3, maxLines = 1) }
                    Spacer(Modifier.width(GAP.dp))
                    Box(Modifier.width(whoW.dp), contentAlignment = Alignment.TopEnd) {
                        Text(msg.author, KokogramType.mdMedium.copy(fontSize = KokogramType.base.fontSize), userColor(c, msg.author), maxLines = 1)
                    }
                    Spacer(Modifier.width(GAP.dp))
                    Box(Modifier.weight(1f)) { body() }
                }
            } else {
                Column(Modifier.semantics(mergeDescendants = true) {}) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(msg.author, KokogramType.mdMedium.copy(fontSize = KokogramType.base.fontSize), userColor(c, msg.author), maxLines = 1, modifier = Modifier.weight(1f, fill = false))
                        Spacer(Modifier.width(GAP.dp))
                        Text(time, KokogramType.xs, c.ink3, maxLines = 1)
                    }
                    body()
                }
            }
        }
    }
}

@Composable
private fun Divider(label: String, color: Color) {
    val c = Kokogram.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f).height(1.dp).background(c.line))
        Text(label, KokogramType.xs, color, Modifier.padding(horizontal = 8.dp))
        Box(Modifier.weight(1f).height(1.dp).background(c.line))
    }
}

@Composable
private fun Quote(q: FfiMessage, onClick: () -> Unit) {
    val c = Kokogram.colors
    Row(
        Modifier.clip(RoundedCornerShape(Kokogram.shape.sm.dp)).background(c.surface2).clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = "go to the message", onClick = onClick).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(q.author, KokogramType.sm, userColor(c, q.author), maxLines = 1)
        Spacer(Modifier.width(8.dp))
        Text(q.content.lineSequence().firstOrNull().orEmpty(), KokogramType.sm, c.ink2, Modifier.weight(1f, fill = false), maxLines = 1)
    }
}

@Composable
private fun Body(msg: FfiMessage, mine: Boolean, known: Set<String>, authorAdmin: Boolean, onJoin: (String) -> Unit, onLongPress: () -> Unit) {
    val c = Kokogram.colors
    if (msg.deleted) return Text("message deleted", KokogramType.base, c.ink3)
    val ink = if (msg.id <= 0) c.ink2 else c.ink
    val text = remember(msg.content, msg.edited, known, authorAdmin, c) {
        buildAnnotatedString {
            appendMarkdown(msg.content, known, authorAdmin, c)
            if (msg.edited != null) withStyle(SpanStyle(color = c.ink3, fontSize = KokogramType.xs.fontSize)) { append("  edited") }
        }
    }
    val rtl = remember(msg.content) { uniffi.kokogram_ffi.isRtl(msg.content) }
    val base = KokogramType.base.copy(color = ink, textAlign = androidx.compose.ui.text.style.TextAlign.Start, textDirection = if (rtl) androidx.compose.ui.text.style.TextDirection.Rtl else androidx.compose.ui.text.style.TextDirection.Content)
    val code = inviteCode(msg.content)?.takeIf { !mine }
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val clip = androidx.compose.ui.platform.LocalClipboardManager.current
    Column {
        // Not ClickableText: it swallows long presses, so the actions menu only opened from the time column.
        var layout by remember { mutableStateOf<androidx.compose.ui.text.TextLayoutResult?>(null) }
        androidx.compose.foundation.text.BasicText(
            text, Modifier.fillMaxWidth().pointerInput(text) {
                fun linkAt(pos: androidx.compose.ui.geometry.Offset) = layout?.let { l -> val at = l.getOffsetForPosition(pos); text.getStringAnnotations("url", at, at).firstOrNull()?.item }
                detectTapGestures(
                    onLongPress = { pos ->
                        val url = linkAt(pos)
                        if (url == null) onLongPress() else {
                            clip.setText(androidx.compose.ui.text.AnnotatedString(url))
                            android.widget.Toast.makeText(ctx, "link copied", android.widget.Toast.LENGTH_SHORT).show()
                        }
                    },
                ) { pos -> linkAt(pos)?.let { openLink(ctx, it) } }
            },
            style = base, onTextLayout = { layout = it },
        )
        if (code != null) InviteChip { onJoin(code) }
    }
}

@Composable
private fun InviteChip(onJoin: () -> Unit) {
    val c = Kokogram.colors
    Box(Modifier.minimumInteractiveComponentSize().clickable(role = androidx.compose.ui.semantics.Role.Button, onClick = onJoin)) {
        Row(
            Modifier.clip(RoundedCornerShape(Kokogram.shape.sm.dp)).background(c.accent).padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            KIcon("join", null, tint = c.onAccent, size = 14.dp)
            Spacer(Modifier.width(6.dp))
            Text("join", KokogramType.sm, c.onAccent)
        }
    }
}

@Composable
private fun Composer(m: Model, name: String, members: List<String>, iAmAdmin: Boolean) {
    val c = Kokogram.colors
    val channelId = m.channelId ?: return
    var tfv by remember(channelId) { mutableStateOf((m.drafts[channelId] ?: "").let { TextFieldValue(it, TextRange(it.length)) }) }
    fun set(text: String) { tfv = TextFieldValue(text, TextRange(text.length)); if (text.isEmpty()) m.drafts.remove(channelId) else m.drafts[channelId] = text }
    LaunchedEffect(m.editing) { m.editing?.let { set(it.content) } }
    var lastTyping by remember { mutableStateOf(0L) }
    val focus = remember { FocusRequester() }
    val seenRefocus = remember { m.refocus }
    LaunchedEffect(m.refocus) { if (m.refocus != seenRefocus) focus.requestFocus() }
    val send = { val t = tfv.text; if (t.isNotBlank()) { m.send(t); set("") } }
    val cands = remember(tfv.text, members, iAmAdmin) { mentionCandidates(tfv.text, members, iAmAdmin) }
    val strip = m.editing ?: m.reply
    val radius = Kokogram.shape.md.dp
    val shape = if (strip != null) RoundedCornerShape(0.dp, 0.dp, radius, radius) else RoundedCornerShape(radius)

    Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp).padding(bottom = 6.dp)) {
        if (cands.isNotEmpty()) Column(Modifier.padding(bottom = 4.dp).clip(RoundedCornerShape(radius)).background(c.surface2)) {
            for (n in cands) Box(Modifier.fillMaxWidth().heightIn(min = COMPACT).clickable { set(pickMention(tfv.text, n)); focus.requestFocus() }.padding(horizontal = 12.dp), contentAlignment = Alignment.CenterStart) {
                Text(n, KokogramType.base, if (n == "everyone") c.mention else userColor(c, n))
            }
        }
        if (strip != null) Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(radius, radius, 0.dp, 0.dp)).background(c.surface2).padding(start = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            KIcon(if (m.editing != null) "edit" else "reply", null, size = 16.dp)
            Spacer(Modifier.width(8.dp))
            Text(if (m.editing != null) "editing" else strip.author, KokogramType.sm, c.ink2, Modifier.weight(1f), maxLines = 1)
            IconBtn("close", "cancel", { if (m.editing != null) set(""); m.editing = null; m.reply = null })
        }
        Row(Modifier.fillMaxWidth().clip(shape).background(c.surface).border(1.dp, c.line, shape), verticalAlignment = Alignment.Bottom) {
            BasicTextField(
                tfv,
                { val changed = it.text != tfv.text; tfv = it; m.drafts[channelId] = it.text
                  val now = System.currentTimeMillis()
                  if (changed && it.text.isNotEmpty() && m.editing == null && now - lastTyping > 2500) { lastTyping = now; m.core.typing(channelId) } },
                Modifier.weight(1f).focusRequester(focus).padding(horizontal = 12.dp, vertical = 14.dp).onPreviewKeyEvent {
                    if (it.key == Key.Enter && !it.isShiftPressed) { if (it.type == KeyEventType.KeyDown) send(); true } else false
                },
                textStyle = KokogramType.base.copy(color = c.ink),
                cursorBrush = SolidColor(c.accent),
                maxLines = 5,
                decorationBox = { inner ->
                    Box { if (tfv.text.isEmpty()) Text("message ${name.removePrefix("# ")}", KokogramType.base, c.ink3, maxLines = 1); inner() }
                },
            )
            val has = tfv.text.isNotBlank()
            IconBtn(if (m.editing != null) "check" else "send", if (m.editing != null) "save" else "send", send, tint = if (has) c.accent else c.ink3, enabled = has)
        }
    }
}

class MsgActions(val msg: FfiMessage, val me: String, val iAmAdmin: Boolean, val onReply: () -> Unit, val onEdit: () -> Unit, val onDelete: () -> Unit)

/** A small menu next to the message it acts on: below it, or above when there is no room. No scrim. */
@Composable
private fun ActionsMenu(a: MsgActions, mine: Boolean, onDismiss: () -> Unit) {
    val c = Kokogram.colors
    val clip = LocalClipboardManager.current
    val live = a.msg.id > 0 && !a.msg.deleted
    val pos = remember(mine) {
        object : PopupPositionProvider {
            override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
                val x = (if (mine) anchorBounds.right - popupContentSize.width else anchorBounds.left).coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0))
                val below = anchorBounds.bottom
                val y = if (below + popupContentSize.height <= windowSize.height) below else (anchorBounds.top - popupContentSize.height).coerceAtLeast(0)
                return IntOffset(x, y)
            }
        }
    }
    Popup(pos, onDismissRequest = onDismiss, properties = PopupProperties(focusable = true)) {
        val shape = RoundedCornerShape(Kokogram.shape.md.dp)
        Column(Modifier.width(IntrinsicSize.Max).widthIn(min = 132.dp).shadow(6.dp, shape).clip(shape).background(c.surface2).border(1.dp, c.line, shape)) {
            fun act(f: () -> Unit) = { f(); onDismiss() }
            if (live) MenuRow("reply", "reply", act(a.onReply))
            MenuRow("copy", "copy", act { clip.setText(AnnotatedString(a.msg.content)) })
            if (a.msg.author == a.me && live) MenuRow("edit", "edit", act(a.onEdit))
            if ((a.msg.author == a.me || a.iAmAdmin) && live) MenuRow("trash", "delete", act(a.onDelete), danger = true)
        }
    }
}

@Composable
private fun MenuRow(icon: String, label: String, onClick: () -> Unit, danger: Boolean = false) {
    val tint = if (danger) Kokogram.colors.danger else Kokogram.colors.ink
    Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).clickable(role = androidx.compose.ui.semantics.Role.Button, onClick = onClick).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        KIcon(icon, null, tint = tint, size = 18.dp)
        Spacer(Modifier.width(10.dp))
        Text(label, KokogramType.sm, tint)
    }
}

/** Drag a message right to reply. A short pull past the threshold replies with a tick; TalkBack gets a "reply" action instead. */
@Composable
private fun SwipeToReply(enabled: Boolean, onReply: () -> Unit, content: @Composable () -> Unit) {
    val density = LocalDensity.current
    val reduced = reduceMotion()
    val haptic = androidx.compose.ui.platform.LocalHapticFeedback.current
    val limit = with(density) { 72.dp.toPx() }
    var drag by remember { mutableStateOf(0f) }
    val shown by androidx.compose.animation.core.animateFloatAsState(drag, if (drag == 0f) uiTween(reduced) else androidx.compose.animation.core.snap(), label = "swipe")
    Box(
        Modifier
            .semantics { if (enabled) customActions = listOf(androidx.compose.ui.semantics.CustomAccessibilityAction("reply") { onReply(); true }) }
            .then(if (!enabled) Modifier else Modifier.pointerInput(Unit) {
                var crossed = false
                detectHorizontalDragGestures(
                    onDragStart = { crossed = false },
                    onDragEnd = { if (crossed) onReply(); drag = 0f },
                    onDragCancel = { drag = 0f },
                ) { _, dx ->
                    drag = (drag + dx).coerceIn(0f, limit * 1.3f)
                    if (!crossed && drag >= limit) { crossed = true; haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.LongPress) }
                    if (crossed && drag < limit) crossed = false
                }
            }),
    ) {
        if (shown > 0f) Box(Modifier.align(Alignment.CenterStart).padding(start = 12.dp).graphicsLayer { alpha = (shown / limit).coerceIn(0f, 1f) }) { KIcon("reply", null, tint = Kokogram.colors.accent) }
        Box(Modifier.graphicsLayer { translationX = shown }) { content() }
    }
}

/** Grey bars where messages will be, shown only while the first page of an empty channel is still loading. */
@Composable
private fun Skeleton() {
    val c = Kokogram.colors
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        for (w in listOf(0.55f, 0.8f, 0.4f, 0.7f, 0.5f, 0.65f)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(Modifier.size(width = 56.dp, height = 12.dp).clip(RoundedCornerShape(Kokogram.shape.sm.dp)).background(c.surface2))
                Box(Modifier.fillMaxWidth(w).height(12.dp).clip(RoundedCornerShape(Kokogram.shape.sm.dp)).background(c.surface2))
            }
        }
    }
}
