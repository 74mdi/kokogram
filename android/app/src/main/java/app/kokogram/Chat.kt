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
import uniffi.kokogram_ffi.FfiChat
import uniffi.kokogram_ffi.FfiMessage

private const val TIME_W = 38f
private const val GAP = 8f
@Composable
fun ChatScreen(m: Model, onBack: (() -> Unit)?) {
    val c = Kokogram.colors
    val st = m.state
    val me = st?.username ?: ""
    val chatId = m.chatId ?: return
    val chat = st?.chats?.firstOrNull { it.id == chatId }
    val name = chat?.let { chatTitle(it) { n -> m.displayName(n) } } ?: ""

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
    LaunchedEffect(chatId, newest) { if (listState.firstVisibleItemIndex <= 1) listState.scrollToItem(0) }
    LaunchedEffect(listState, chatId) { snapshotFlow { listState.canScrollForward }.collect { if (!it) m.older() } }
    val away by remember { derivedStateOf { listState.firstVisibleItemIndex > 4 } }

    Column(Modifier.fillMaxSize().background(c.bg)) {
        val isDm = chat?.kind == "dm"
        TopBar(
            m, name, isDm, presenceDot(localOnline = m.online, isDm = isDm, peerOnline = chat?.let { m.userOnline(it.peer) } == true),
            onBack = onBack, onSearch = { m.searchOpen = true }, onDetails = { m.chatSheetOpen = true },
        )
        (m.notice ?: m.error)?.let { NoticeLine(it) { m.notice = null; m.error = null } }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val fs = LocalDensity.current.fontScale
            val longest = remember(rows) { rows.maxOfOrNull { it.msg.author.length } ?: 4 }
            val chip = 0f
            val gutter = useGutter(maxWidth.value, fs, longest, chip)
            val whoW = (longest.coerceIn(3, 16) * 8.2f + 4f + chip) * fs
            LazyColumn(Modifier.fillMaxSize(), state = listState, reverseLayout = true, contentPadding = PaddingValues(vertical = 4.dp)) {
                // What this phone is still holding, newest first because the list is reversed. A refused message is
                // here rather than in the chat, and it says so instead of vanishing: the composer clears on send, so
                // without this the words were gone with nothing but a banner that goes away.
                val waiting = m.waiting(m.chatId ?: 0L)
                items(m.pending.asReversed(), key = { "out-${it.clientId}" }) { item ->
                    PendingItem(
                        item.content, item.failed, waiting[item.clientId], onRetry = { m.retry(item.clientId) },
                        onDiscard = { m.discard(item.clientId) }, waitingForLink = !m.online, prep = item.prep,
                    )
                }
                items(rows, key = { it.msg.clientId.ifEmpty { it.msg.id.toString() } }) { r ->
                    SwipeToReply(r.msg.deleted.not(), { m.editing = null; m.reply = r.msg }) {
                        MessageItem(m, m.peerRead, r, rows, me, if (chat?.kind == "group") me else null, gutter, whoW, fs, clock, onQuote = jump,
                            actions = MsgActions(r.msg, me, onReply = { m.editing = null; m.reply = r.msg }, onEdit = { m.reply = null; m.editing = r.msg }, onDelete = { m.delete(r.msg) }))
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
        Composer(m, name, chat, me)
    }
}

/** What the dot in a chat header is allowed to say. */
internal enum class Presence(val description: String, val ok: Boolean) {
    /** This phone has no connection: the message will wait. It is a fact about this device, not about them. */
    Offline("you are offline, messages send when you are back", false),
    /** The other person is online, which the core knows from presence frames. */
    Here("online", true),
}

/**
 * The dot beside a chat's title, or null for no dot at all.
 *
 * The header used to show this phone's own connection as a green dot beside the other person's name, so a DM with
 * someone who had the app closed read "online". The core knows the peer's presence (`user_online`) and this asks it;
 * when nothing is known, nothing is drawn, because a dot that means nothing is worse than no dot.
 */
internal fun presenceDot(localOnline: Boolean, isDm: Boolean?, peerOnline: Boolean): Presence? = when {
    !localOnline -> Presence.Offline
    isDm == true && peerOnline -> Presence.Here
    else -> null
}

@Composable
private fun TopBar(m: Model, title: String, showAvatar: Boolean, presence: Presence?, onBack: (() -> Unit)?, onSearch: () -> Unit, onDetails: () -> Unit) {
    val c = Kokogram.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (onBack != null) IconBtn("back", "back to chats", onBack) else Spacer(Modifier.width(12.dp))
        if (showAvatar) Avatar(m, title, size = 28.dp)
        Text(title, KokogramType.mdMedium, c.ink, Modifier.weight(1f), maxLines = 1)
        if (presence != null) {
            Box(Modifier.size(COMPACT).semantics { contentDescription = presence.description }, contentAlignment = Alignment.Center) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(if (presence.ok) c.ok else c.warn))
            }
        } else {
            Spacer(Modifier.size(COMPACT))
        }
        IconBtn("search", "search this chat", onSearch)
        IconBtn("shield", "safety numbers and chat options", onDetails)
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
internal fun MessageItem(
    m: Model?, peerRead: Long?, r: MsgRow, all: List<MsgRow>, me: String, mention: String?,
    gutter: Boolean, whoW: Float, fs: Float, clock: DateTimeFormatter, onQuote: (Long) -> Unit, actions: MsgActions,
) {
    var menu by remember { mutableStateOf(false) }
    val c = Kokogram.colors
    val msg = r.msg
    val mine = msg.author == me
    Column(Modifier.fillMaxWidth()) {
        if (r.unreadHere) Divider("unread", c.accent)
        r.day?.let { Divider(it, c.ink3) }
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 8.dp).clip(RoundedCornerShape(Kokogram.shape.row.dp))
                .combinedClickable(onClick = {}, onLongClick = { menu = true }, onLongClickLabel = "message actions")
                .padding(horizontal = 4.dp, vertical = 2.dp),
        ) {
            if (menu && m != null) ActionsMenu(m, actions, mine) { menu = false }
            val quoted = msg.replyTo?.let { id -> all.firstOrNull { it.msg.id == id }?.msg }
            if (quoted != null) Box(Modifier.padding(start = if (gutter) ((TIME_W + GAP) * fs + whoW + GAP).dp else 0.dp, top = 4.dp, bottom = 2.dp)) { Quote(quoted) { onQuote(quoted.id) } }
            val time = clock.format(java.time.Instant.ofEpochSecond(msg.created))
            // The core answers whether the text runs right to left. A row drawn without a model (the render test) has no core to ask.
            val rtl = remember(msg.content) { m?.let { uniffi.kokogram_ffi.isRtl(msg.content) } ?: false }
            val body: @Composable () -> Unit = { Body(m, msg, mention, rtl, pending = m?.pendingDeletes?.contains(msg.clientId) == true) { menu = true } }
            if (gutter) {
                Row(Modifier.semantics(mergeDescendants = true) {}) {
                    Box(Modifier.width((TIME_W * fs).dp).padding(top = 2.dp)) { Text(time, KokogramType.xs, c.ink3, maxLines = 1) }
                    Spacer(Modifier.width(GAP.dp))
                    Row(Modifier.width(whoW.dp), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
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
                    if (mine && peerRead?.let { msg.id <= it } == true) {
                        Text("read", KokogramType.xs, c.ink3, Modifier.padding(top = 2.dp))
                    }
                }
            }
        }
    }
}

/**
 * A message this phone is holding: either still on its way or refused by the server.
 *
 * The two states are the difference between "wait" and "this will never arrive", so they say different words and only
 * the refused one is a control. Tapping it tries again, which is the one thing a person can do about it.
 */
@Composable
fun PendingItem(content: String, failed: Boolean, waiting: String?, onRetry: () -> Unit, onDiscard: () -> Unit = {}, waitingForLink: Boolean = false, prep: String = "unknown") {
    val c = Kokogram.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp)) {
        Text(content, KokogramType.base, if (failed) c.ink2 else c.ink3, maxLines = 6)
        if (failed) {
            Text(
                "not sent - tap to try again",
                KokogramType.xs,
                c.danger,
                Modifier.padding(top = 2.dp).clip(RoundedCornerShape(4.dp)).clickable(role = androidx.compose.ui.semantics.Role.Button, onClick = onRetry).padding(vertical = 2.dp),
            )
        } else if (waiting != null) {
            // Waiting is not sending: nothing is on its way yet. It is not a failure either, so it is neither the danger
            // colour nor a claim that the message is moving, and there is no retry because pressing cannot help until the
            // reason stops being true. A message that can neither go nor be retried has to be removable, so it can.
            Row(Modifier.padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("waiting", KokogramType.xs, c.ink2)
                Text(
                    "discard",
                    KokogramType.xs,
                    c.accent,
                    Modifier.padding(start = 8.dp).clip(RoundedCornerShape(4.dp)).clickable(role = androidx.compose.ui.semantics.Role.Button, onClick = onDiscard).padding(vertical = 2.dp),
                )
            }
            // The reason is a line of its own: beside the status it runs off the end of a phone and takes the discard with
            // it, which is the one control a waiting row has.
            Text(waiting, KokogramType.xs, c.ink3, Modifier.padding(top = 1.dp), maxLines = 3)
        } else if (prep == "unprepared") {
            // The fact this file holds: no record that it prepared the message. Not "it was not prepared" - the envelopes
            // and the record are one write, so the only window left is a message that went out whose record failed, and
            // this sentence is true there too. The promise a waiting row makes is one this row cannot keep either way.
            Row(Modifier.padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("could not confirm it was prepared", KokogramType.xs, c.ink2)
                Text(
                    "discard",
                    KokogramType.xs,
                    c.accent,
                    Modifier.padding(start = 8.dp).clip(RoundedCornerShape(4.dp)).clickable(role = androidx.compose.ui.semantics.Role.Button, onClick = onDiscard).padding(vertical = 2.dp),
                )
            }
        } else if (waitingForLink) {
            // The same fact the dot beside the title carries: nothing is on its way because this phone has no link. It is
            // not the "waiting" above, which is a message blocked by a reason a person can act on, and it is not a
            // failure, so it is neither a control nor the danger colour. The queue drains by itself when the link returns.
            Text("waiting for the connection", KokogramType.xs, c.ink3, Modifier.padding(top = 2.dp))
        } else {
            Text("sending", KokogramType.xs, c.ink3, Modifier.padding(top = 2.dp))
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

/**
 * A deleted message's row. The other devices still show the message until the delete reaches them, so a delete still in
 * the outbox says so - the same words as the web, the desktop and iOS. Its own composable so a render test can draw both
 * states without a chat around them.
 */
@Composable
internal fun DeletedBody(pending: Boolean) {
    val c = Kokogram.colors
    if (!pending) { Text("message deleted", KokogramType.base, c.ink3); return }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("message deleted", KokogramType.base, c.ink3)
        Spacer(Modifier.width(6.dp))
        Text("still going out", KokogramType.xs, c.ink2)
    }
}

@Composable
private fun Body(m: Model?, msg: FfiMessage, mention: String?, rtl: Boolean, pending: Boolean = false, onLongPress: () -> Unit) {
    val c = Kokogram.colors
    if (msg.deleted) return DeletedBody(pending)
    val ink = if (msg.id <= 0) c.ink2 else c.ink
    val text = remember(msg.content, msg.edited, c) {
        buildAnnotatedString {
            appendMarkdown(msg.content, c, mention)
            if (msg.edited != null) withStyle(SpanStyle(color = c.ink3, fontSize = KokogramType.xs.fontSize)) { append("  edited") }
        }
    }
    val base = KokogramType.base.copy(color = ink, textAlign = androidx.compose.ui.text.style.TextAlign.Start, textDirection = if (rtl) androidx.compose.ui.text.style.TextDirection.Rtl else androidx.compose.ui.text.style.TextDirection.Content)
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val clip = androidx.compose.ui.platform.LocalClipboardManager.current
    val pictureBytes = remember(msg.id, msg.deleted) { if (msg.id > 0) m?.picture(msg.id) else null }
    Column {
        if (pictureBytes != null) MessagePicture(pictureBytes, msg.author)
        // Not ClickableText: it swallows long presses, so the actions menu only opened from the time column.
        var layout by remember { mutableStateOf<androidx.compose.ui.text.TextLayoutResult?>(null) }
        if (!(pictureBytes != null && msg.content == IMAGE_PLACEHOLDER)) androidx.compose.foundation.text.BasicText(
            text, Modifier.fillMaxWidth().pointerInput(text) {
                fun linkAt(pos: androidx.compose.ui.geometry.Offset) = layout?.let { l -> val at = l.getOffsetForPosition(pos); text.getStringAnnotations("url", at, at).firstOrNull()?.item }
                detectTapGestures(
                    onLongPress = { pos ->
                        val url = linkAt(pos)
                        if (url == null) onLongPress() else {
                            clip.setText(androidx.compose.ui.text.AnnotatedString(url))
                            m?.copied("Link copied")
                        }
                    },
                ) { pos -> linkAt(pos)?.let { openLink(ctx, it) } }
            },
            style = base, onTextLayout = { layout = it },
        )
    }
}

@Composable
private fun Composer(m: Model, name: String, chat: FfiChat?, me: String) {
    val c = Kokogram.colors
    val chatId = m.chatId ?: return
    var tfv by remember(chatId) { mutableStateOf((m.drafts[chatId] ?: "").let { TextFieldValue(it, TextRange(it.length)) }) }
    fun set(text: String) { tfv = TextFieldValue(text, TextRange(text.length)); if (text.isEmpty()) m.drafts.remove(chatId) else m.drafts[chatId] = text }
    LaunchedEffect(m.editing) { m.editing?.let { set(it.content) } }
    var lastTyping by remember { mutableStateOf(0L) }
    // Who you can call out: the word after the last @, in a group, matched against the members. The keyboard is
    // the thing to be careful of here - completion has to work while the IME is composing, not only for a
    // hardware key, so the row offers a tap as well as Tab and Enter.
    val hits = remember(tfv.text, chat?.id) {
        mentionHits(tfv.text, chat?.members ?: emptyList(), me, m.editing != null, chat?.kind == "group")
    }
    val focus = remember { FocusRequester() }
    fun pickMention(who: String) {
        set(completeMention(tfv.text, who))
        focus.requestFocus()
    }
    val seenRefocus = remember { m.refocus }
    LaunchedEffect(m.refocus) { if (m.refocus != seenRefocus) focus.requestFocus() }
    val send = { val t = tfv.text; if (t.isNotBlank()) { m.send(t); set("") } }
    val pick = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.GetContent()) { uri ->
        if (uri != null) { m.sendPicture(uri, tfv.text); set("") }
    }
    val strip = m.editing ?: m.reply
    val radius = Kokogram.shape.md.dp
    val shape = if (strip != null) RoundedCornerShape(0.dp, 0.dp, radius, radius) else RoundedCornerShape(radius)

    Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp).padding(bottom = 6.dp)) {
        if (m.heldDelete != null) Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(radius, radius, 0.dp, 0.dp)).background(c.surface2).padding(start = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("deleting that message", KokogramType.sm, c.ink2, Modifier.weight(1f), maxLines = 1)
            Text("undo", KokogramType.sm, c.accent, Modifier.clickable { m.undoDelete() }.padding(12.dp))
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
        if (hits.isNotEmpty()) Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(radius, radius, 0.dp, 0.dp)).background(c.surface2).padding(start = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("mention", KokogramType.xs, c.ink3)
            for (who in hits) Text(
                "@$who", KokogramType.sm, c.ink,
                Modifier.clip(RoundedCornerShape(4.dp)).clickable { pickMention(who) }.padding(horizontal = 8.dp, vertical = 6.dp),
                maxLines = 1,
            )
        }
        Row(Modifier.fillMaxWidth().clip(shape).background(c.surface).border(1.dp, c.line, shape), verticalAlignment = Alignment.Bottom) {
            if (m.editing == null) IconBtn("image", "send a picture", { pick.launch("image/*") })
            BasicTextField(
                tfv,
                { val changed = it.text != tfv.text; tfv = it; m.drafts[chatId] = it.text
                  val now = System.currentTimeMillis()
                  if (changed && it.text.isNotEmpty() && m.editing == null && now - lastTyping > 2500) { lastTyping = now; m.core.typing(chatId) } },
                Modifier.weight(1f).focusRequester(focus).padding(end = 12.dp, start = if (m.editing == null) 0.dp else 12.dp).padding(vertical = 14.dp).onPreviewKeyEvent {
                    if (hits.isNotEmpty() && it.type == KeyEventType.KeyDown && (it.key == Key.Tab || (it.key == Key.Enter && !it.isShiftPressed))) {
                        pickMention(hits.first()); true
                    } else if (it.key == Key.Enter && !it.isShiftPressed) { if (it.type == KeyEventType.KeyDown) send(); true } else false
                },
                textStyle = KokogramType.base.copy(color = c.ink),
                cursorBrush = SolidColor(c.accent),
                maxLines = 5,
                decorationBox = { inner ->
                    Box { if (tfv.text.isEmpty()) Text("message $name", KokogramType.base, c.ink3, maxLines = 1); inner() }
                },
            )
            val has = tfv.text.isNotBlank()
            IconBtn(if (m.editing != null) "check" else "send", if (m.editing != null) "save" else "send", send, tint = if (has) c.accent else c.ink3, enabled = has)
        }
    }
}

class MsgActions(val msg: FfiMessage, val me: String, val onReply: () -> Unit, val onEdit: () -> Unit, val onDelete: () -> Unit)

/** A small menu next to the message it acts on: below it, or above when there is no room. No scrim. */
@Composable
private fun ActionsMenu(m: Model, a: MsgActions, mine: Boolean, onDismiss: () -> Unit) {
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
            MenuRow("copy", "copy", act { clip.setText(AnnotatedString(a.msg.content)); m.copied() })
            if (a.msg.author == a.me && live) MenuRow("edit", "edit", act(a.onEdit))
            if (a.msg.author == a.me && live) MenuRow("trash", "delete", act(a.onDelete), danger = true)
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

/** Grey bars where messages will be, shown only while the first page of an empty chat is still loading. */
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
