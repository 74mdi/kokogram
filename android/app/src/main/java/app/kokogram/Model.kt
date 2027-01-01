package app.kokogram

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateListOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.kokogram_ffi.*

private val themes = setOf("system", "light", "dark", "amoled", "contrast")
/** The largest file taken from the picker. The core draws it again at a sendable size. */
private const val PICK_MAX = 32 * 1024 * 1024
private val shapes = setOf("rounded", "sharp", "pill")

class Model(private val app: App, given: KokogramCore? = null) : ViewModel() {
    private val store = app.store
    /** The app's one core, unless a test hands its own so two tests do not share a session. */
    val core: KokogramCore = given ?: app.core
    private val listener: (FfiEvent) -> Unit = { onEvent(it) }

    var state by mutableStateOf<FfiState?>(null)
    var loggedIn by mutableStateOf(false)
    var online by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)
    var busy by mutableStateOf(false)
    var phrase by mutableStateOf(core.recoveryPhrase())
    var phrasePending by mutableStateOf(core.recoveryUnconfirmed())
    var copied by mutableStateOf<String?>(null)
    private var copiedJob: kotlinx.coroutines.Job? = null

    fun dismissCopied() { copiedJob?.cancel(); copied = null }
    fun copied(label: String = "Copied") {
        copiedJob?.cancel(); copied = label
        copiedJob = viewModelScope.launch { kotlinx.coroutines.delay(4000); copied = null }
    }
    fun confirmPhrase() { core.confirmRecoverySaved(); phrasePending = false }
    fun newPhrase(password: String) = act { phrase = core.newRecoveryPhrase(password) }

    fun recover(server: String, user: String, words: String, password: String) {
        busy = true; error = null
        viewModelScope.launch {
            try {
                core.recoverAccount(server.trim(), user.trim(), words, password, android.os.Build.MODEL)
                finishSignIn(server, user)
            } catch (e: Exception) { error = clean(e) ?: "recovery failed" }
            busy = false
        }
    }

    private fun finishSignIn(server: String, user: String) {
        core.sessionToken()?.let { store.save(server.trim(), user.trim(), it) }
        phrase = core.recoveryPhrase(); phrasePending = core.recoveryUnconfirmed()
        loggedIn = true; syncAppearance(); refresh(); ConnectionService.start(app); Push.register(app); checkUpdate(); warnAboutOtherDevices(); warnAboutUnsealedQueue()
    }
    var chatId by mutableStateOf<Long?>(null)
    val messages = mutableStateListOf<FfiMessage>()
    /**
     * Messages written here that the server has not accepted yet, newest last. A refused one stays here with `failed`
     * set, which is the only way the screen can say so: the chat itself has no row for it, and before this the message
     * simply disappeared after the composer cleared.
     */
    var pending by mutableStateOf<List<FfiOutboxItem>>(emptyList())

    /**
     * The client ids of messages in the open chat whose delete has not gone out yet. The row says "still going out"
     * beside "message deleted" for these: the other devices still show the message until the queue drains.
     */
    var pendingDeletes by mutableStateOf<List<String>>(emptyList())
        private set

    private fun refreshPendingDeletes(id: Long) { pendingDeletes = core.pendingDeletes(id) }
    var notice by mutableStateOf<String?>(null)
    var typing by mutableStateOf<String?>(null)

    /**
     * Bumped whenever something that can carry a profile picture changes. `Avatar` decodes a picture once and remembers it,
     * keyed on this rather than on the account state: an avatar arrives as a message, and the state does not change when one
     * does - so a screen keyed on the state kept the initial letter while the bytes sat in the core. The frame in run
     * 53103266872 is that bug: the picture was held and the circle still said "A".
     */
    var avatarTick by mutableStateOf(0)
    var theme by mutableStateOf(app.prefs.theme)
    var shape by mutableStateOf(app.prefs.shape)
    var accent by mutableStateOf(app.prefs.accent)
    var notifyOn by mutableStateOf(app.prefs.notify)
    var hideText by mutableStateOf(app.prefs.hideText)
    var updateCheckOn by mutableStateOf(app.prefs.updateCheck)
    var stayConnected by mutableStateOf(app.prefs.stayConnected)
    var update by mutableStateOf<UpdateUi>(UpdateUi.Idle)
    var settingsOpen by mutableStateOf(false)
    var loadingFirst by mutableStateOf(false)
    var searchOpen by mutableStateOf(false)
    var newChatOpen by mutableStateOf(false)
    var chatSheetOpen by mutableStateOf(false)
    var reply by mutableStateOf<FfiMessage?>(null)
    var editing by mutableStateOf<FfiMessage?>(null)
    /** Whose key changed and has not been accepted yet. */
    var keyChanged by mutableStateOf<String?>(null)
    var blocked by mutableStateOf<List<String>>(emptyList())
    /** Why the blocked list is not known, when the ask failed. Null once an answer has arrived. */
    var blockedError by mutableStateOf<String?>(null)
    /** The account's three privacy settings. Off until the account says otherwise, like the core's own gate. */
    var privacy by mutableStateOf(FfiPrivacy(false, false, false))
    /** Whether the switches came from the account, and why they did not. */
    var privacyKnown by mutableStateOf(false)
    var privacyError by mutableStateOf<String?>(null)
    private var presenceTick by mutableStateOf(0)
    private var unreadTick by mutableStateOf(0)
    /** Bumped to ask the composer to take focus (and so raise the keyboard) again. */
    var refocus by mutableStateOf(0)
    /** Unread count the chat had when it was opened, for the divider. */
    var openUnread by mutableStateOf(0)
    /** Newest message id of yours the other person has read in this chat, null when they have read none. */
    var peerRead by mutableStateOf<Long?>(null)
    /** Unsent text per chat. Kept for the life of the process. */
    val drafts = HashMap<Long, String>()

    init {
        error = app.recovered
        app.subscribe(listener)
        if (store.load() != null) { loggedIn = true; syncAppearance(); refresh(); ConnectionService.start(app); Push.register(app); checkUpdate(); warnAboutOtherDevices(); warnAboutUnsealedQueue() }
    }

    override fun onCleared() { app.unsubscribe(listener) }

    // Called on a core thread: hop to the main dispatcher before touching Compose state.
    private fun onEvent(event: FfiEvent) {
        viewModelScope.launch {
            when (event) {
                is FfiEvent.Connected -> online = true
                is FfiEvent.Disconnected -> online = false
                is FfiEvent.SignedOut -> { store.clear(); loggedIn = false; state = null; phrase = null; phrasePending = false; error = event.reason }
                is FfiEvent.StateChanged -> { avatarTick++; refresh() }
                is FfiEvent.MessagesChanged -> { unreadTick++; avatarTick++; if (event.chatId == chatId) { typingJob?.cancel(); typing = null; reload() } }
                // The tick is what the row's "waiting" reason is read through: `waiting()` reads it, so without this a
                // reason that arrives after the row is drawn is never drawn. The emulator found it - the screen said
                // "sending" for twenty seconds while the core had already decided there was nobody to send to.
                is FfiEvent.OutboxChanged -> if (event.chatId == chatId) { unreadTick++; pending = core.outbox(event.chatId); refreshPendingDeletes(event.chatId) }
                is FfiEvent.ChatRead -> unreadTick++
                is FfiEvent.Receipt -> if (event.chatId == chatId) peerRead = core.peerRead(event.chatId)
                is FfiEvent.PresenceChanged -> presenceTick++
                is FfiEvent.Typing -> if (event.chatId == chatId) showTyping(event.username)
                is FfiEvent.KeyChanged -> { keyChanged = event.username; notice = "${event.username}'s safety number changed. Check it before you accept." }
                is FfiEvent.DecryptFailed -> notice = "A message from ${event.username} could not be decrypted."
                is FfiEvent.SendFailed -> { error = event.message; chatId?.let { pending = core.outbox(it) } }
                else -> {}
            }
        }
    }

    /** True when `name` has a live socket on the server. Your own row follows your own connection. */
    fun userOnline(name: String): Boolean {
        presenceTick // read so composables that call this redraw on a presence event
        return if (name == state?.username) online else core.userOnline(name)
    }

    /**
     * Tells this device, once, that the account has another one which may be holding messages for it. Silent when the
     * server cannot be asked: a notice that might be wrong is worse than the silence it is warning about.
     */
    private fun warnAboutOtherDevices() {
        val me = username ?: return
        if (app.prefs.toldAboutOtherDevices(me)) return
        viewModelScope.launch {
            val others = runCatching { core.devices().count { !it.current } }.getOrNull() ?: return@launch
            val text = otherDeviceNotice(others, app.prefs.toldAboutOtherDevices(me)) ?: return@launch
            notice = text
            app.prefs.toldAboutOtherDevices(me, true)
        }
    }

    /**
     * Says so, once, when the core cannot confirm this device's queue is sealed at rest. The core answers from the file
     * itself rather than from a build's assumption; a sealed queue says nothing, because silence is the correct signal.
     */
    private fun warnAboutUnsealedQueue() {
        val me = username ?: return
        if (app.prefs.toldAboutUnsealedQueue(me)) return
        val text = queueNotice(core.queueSealed(), false) ?: return
        notice = text
        app.prefs.toldAboutUnsealedQueue(me, true)
    }

    fun unread(chat: Long): Long {
        unreadTick // read so the list redraws when counts change
        return core.unread(chat)
    }

    /** The newest local message is enough for the compact home-row preview. */
    /** The newest message's id in this chat, or null when it has none. */
    fun lastMessageId(chat: Long): Long? {
        unreadTick
        return core.cached(chat, null, 1u).firstOrNull()?.id
    }

    fun preview(chat: Long): String {
        unreadTick
        val message = core.cached(chat, null, 1u).firstOrNull() ?: return ""
        // The list and the row have to say the same thing: a delete still in the outbox has not reached the other
        // devices, and a preview that says the message is gone claims more than the row does.
        if (message.deleted) return deletedPreview(core.pendingDeletes(chat).contains(message.clientId))
        return message.content.lineSequence().firstOrNull().orEmpty()
    }

    private var typingJob: kotlinx.coroutines.Job? = null

    /**
     * The server only says "typing" and never "stopped", so the line clears itself after the last signal. The window is
     * longer than the core's three-second frame spacing (see TYPING_WINDOW_MS), or the line blinks off between frames
     * while the person is still typing.
     */
    private fun showTyping(who: String) {
        typing = who
        typingJob?.cancel()
        typingJob = viewModelScope.launch { kotlinx.coroutines.delay(TYPING_WINDOW_MS); typing = null }
    }

    /** The generated errors print as "reason=...", show only the reason. */
    private fun clean(e: Exception): String = describeFailure(e)

    private fun refresh() { state = core.state(); online = core.isOnline(); unreadTick++ }

    private var window = 100u

    private fun reload() {
        val id = chatId ?: return
        val list = core.cached(id, null, window).sortedBy { it.id.takeIf { i -> i > 0 } ?: Long.MAX_VALUE }
        messages.clear(); messages.addAll(list)
        pending = core.outbox(id)
        refreshPendingDeletes(id)
        core.markRead(id)
        peerRead = core.peerRead(id)
        unreadTick++
    }

    /** Called when the list is scrolled to its oldest row. History lives on this device, so it just widens the window. */
    fun older() {
        if (messages.size < window.toInt()) return
        window += 50u
        reload()
    }

    fun signIn(server: String, user: String, pass: String, register: Boolean) {
        busy = true; error = null
        viewModelScope.launch {
            try {
                core.signIn(server.trim(), user.trim(), pass, register, android.os.Build.MODEL)
                finishSignIn(server, user)
            } catch (e: Exception) { error = clean(e) ?: "sign in failed" }
            busy = false
        }
    }

    fun signOut() = viewModelScope.launch {
        try { Push.unregister(app); core.signOut() } catch (_: Exception) {}
        store.clear(); app.stopService(android.content.Intent(app, ConnectionService::class.java)); loggedIn = false; state = null; chatId = null; phrase = null; phrasePending = false
    }

    fun open(chat: Long?) {
        openUnread = chat?.let { core.unread(it).toInt() } ?: 0
        chatId = chat
        reply = null; editing = null; chatSheetOpen = false
        core.setForeground(chat)
        window = 100u
        messages.clear()
        peerRead = null
        typing = null
        if (chat != null) reload()
        unreadTick++
    }

    /** Tries a refused message again, and says so on the row if it is refused again. */
    fun retry(clientId: String) = act { core.retrySend(clientId) }

    /** Why messages are waiting, by client id, in the person's words. A row here is queued, not failed: it goes by itself
     *  when the reason stops being true, which is why the row says waiting and offers nothing to press but discard. */
    fun waiting(chat: Long): Map<String, String> {
        unreadTick
        return core.outboxWaiting(chat).associate { it.clientId to it.reason }
    }

    /** Takes a message that can neither go nor be retried out of the queue and off the screen. */
    fun discard(clientId: String) = act { core.discardSend(clientId) }

    fun send(text: String) {
        val id = chatId ?: return
        if (text.isBlank()) return
        try {
            val e = editing
            if (e != null) core.edit(e.id, text.trim()) else core.send(id, text.trim(), reply?.id?.takeIf { it > 0 })
            reply = null; editing = null; reload()
        } catch (e: Exception) { error = clean(e) }
    }

    /** The bytes of a file the person picked, or an error when it is too large to be a picture worth sending. */
    private fun read(uri: android.net.Uri): ByteArray {
        val input = app.contentResolver.openInputStream(uri) ?: throw IllegalStateException("That file cannot be opened.")
        input.use {
            val out = java.io.ByteArrayOutputStream()
            val buf = ByteArray(64 * 1024)
            while (true) {
                val n = it.read(buf)
                if (n < 0) break
                if (out.size() + n > PICK_MAX) throw IllegalStateException("That picture is too large.")
                out.write(buf, 0, n)
            }
            return out.toByteArray()
        }
    }

    /** Sends the picked picture to the open chat. The text in the box goes along as its caption. */
    fun sendPicture(uri: android.net.Uri, caption: String) {
        val id = chatId ?: return
        val quoted = reply?.id?.takeIf { it > 0 }
        viewModelScope.launch {
            try {
                withContext(Dispatchers.Default) { core.sendPicture(id, caption.trim(), read(uri), quoted) }
                reply = null; reload()
            } catch (e: Exception) { error = clean(e) }
        }
    }

    /** Sets my profile picture from the picked file, or takes it back with null. */
    fun setAvatar(uri: android.net.Uri?) = act { withContext(Dispatchers.Default) { core.setAvatar(uri?.let { read(it) }) } }

    val username: String get() = core.session()?.username ?: ""

    private fun applyAppearance(t: String, sh: String, ac: String) {
        theme = t; shape = sh; accent = ac
        app.prefs.theme = t; app.prefs.shape = sh; app.prefs.accent = ac
    }

    /** A change made here: apply, remember on the device, and send it to the account so other devices follow. */
    fun setAppearance(t: String = theme, sh: String = shape, ac: String = accent) {
        applyAppearance(t, sh, ac)
        viewModelScope.launch { try { core.appearanceSet(t, sh, ac) } catch (_: Exception) {} }
    }

    /** The account's value wins. With none stored yet, publish this device's. */
    private fun syncAppearance() = viewModelScope.launch {
        val a = try { core.appearanceGet() } catch (_: Exception) { return@launch }
        if (a != null) applyAppearance(a.theme.takeIf { it in themes } ?: "system", a.shape.takeIf { it in shapes } ?: "sharp", a.accent)
        else if (theme != "system" || shape != "sharp" || accent.isNotEmpty()) try { core.appearanceSet(theme, shape, accent) } catch (_: Exception) {}
    }

    /** Runs a server call, shows its error in the notice bar, and refreshes state after. */
    fun act(done: () -> Unit = {}, call: suspend () -> Unit) = viewModelScope.launch {
        try {
            call(); refresh(); done()
        } catch (e: kotlinx.coroutines.CancellationException) {
            // Cancelling is not failing: a screen going away must not raise an error banner.
            throw e
        } catch (e: Throwable) {
            // Everything else is reported, and reported so that it cannot read as success. A failure used to be stored as
            // `e.message`, which is null for an exception thrown without one - so a call could fail, write nothing, and
            // leave `error` reading null, which is exactly what a success looks like. That cost a day.
            error = describeFailure(e)
            android.util.Log.e("kokogram", "a model call failed: ${describeFailure(e)}", e)
        }
    }

    fun searchMessages(q: String): List<FfiMessage> {
        val id = chatId ?: return emptyList()
        return core.search(q, id, 50u)
    }

    suspend fun searchUsers(q: String): List<String> = core.searchUsers(q)

    fun picture(messageId: Long) = core.picture(messageId)

    fun avatar(name: String) = core.avatar(name)

    /** The name this person set, if they have set one. */
    fun displayName(name: String): String? = core.displayName(name)

    /** My own display name, or null when I have not set one. */
    val myDisplayName: String? get() = core.myDisplayName()

    /** Sets my display name, or clears it with an empty one. Every chat gets it. */
    fun setDisplayName(name: String) = act { core.setDisplayName(name.trim()) }

    fun startChat(name: String) = act { open(core.openChat(name.trim())); newChatOpen = false }

    fun startGroup(name: String, members: List<String>) = act { open(core.createGroup(name.trim(), members)); newChatOpen = false }

    fun addMember(chat: Long, name: String) = act { core.addGroupMember(chat, name.trim().trimStart('@')) }

    fun removeMember(chat: Long, name: String) = act { core.removeGroupMember(chat, name) }

    fun setFlag(chat: Long, pinned: Boolean? = null, muted: Boolean? = null, archived: Boolean? = null) =
        act { core.setChatFlags(chat, pinned, muted, archived) }

    fun setBlocked(name: String, on: Boolean) = act {
        if (on) core.block(name) else core.unblock(name)
        loadBlocked()
    }

    /** Asks the server who is blocked. A failed ask is kept as a reason, not as an empty list: "nobody blocked" is a
     *  claim about the account, and a server that could not be reached is not the same fact. */
    suspend fun loadBlocked() {
        try {
            blocked = core.blocked()
            blockedError = null
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            blockedError = "could not ask the server who is blocked: " + (clean(e) ?: "the server could not be reached")
        }
    }

    /** Opening the settings tab asks the account which settings it has, the way the desktop card does when it opens. */
    fun openSettings() {
        settingsOpen = true
        viewModelScope.launch { loadPrivacy() }
    }

    /** Asks the account which settings it has. A failed ask says so; it never draws this phone's values as the account's. */
    suspend fun loadPrivacy() {
        privacyKnown = false
        try {
            privacy = core.settingsGet()
            privacyError = null
            privacyKnown = true
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            privacyError = "could not ask the server which settings this account has: " + (clean(e) ?: "the server could not be reached")
        }
    }

    /** Turns one switch: it moves at once, goes back if the account did not take it, and says why. */
    fun setPrivacy(which: Int, on: Boolean) {
        val before = privacy
        val next = FfiPrivacy(
            if (which == 0) on else before.presence,
            if (which == 1) on else before.readReceipts,
            if (which == 2) on else before.typing,
        )
        privacy = next
        privacyError = null
        viewModelScope.launch {
            try {
                core.settingsSet(next.presence, next.readReceipts, next.typing)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Exception) {
                privacy = before
                privacyError = "these settings did not change: " + (clean(e) ?: "the server could not be reached")
            }
        }
    }

    fun acceptKeyChange(name: String) { core.acceptKeyChange(name); keyChanged = null; notice = null }

    /** The switch also hands the UnifiedPush endpoint back, so a phone with notifications off stops being woken. */
    fun changeNotify(on: Boolean) {
        notifyOn = on; app.prefs.notify = on
        if (on) Push.register(app) else Push.unregister(app)
    }
    fun changeHideText(on: Boolean) { hideText = on; app.prefs.hideText = on }
    fun changeUpdateCheck(on: Boolean) { updateCheckOn = on; app.prefs.updateCheck = on; if (on) checkUpdate() else update = UpdateUi.Idle }
    fun changeStayConnected(on: Boolean) { stayConnected = on; app.prefs.stayConnected = on }

    private var updateJob: kotlinx.coroutines.Job? = null

    /** Asks GitHub for the newest release. Silent when there is nothing newer or the network is down. */
    fun checkUpdate() {
        if (!updateCheckOn || update !is UpdateUi.Idle) return
        updateJob = viewModelScope.launch {
            val tag = try { kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { Updater.latestTag() } } catch (_: Exception) { return@launch }
            if (Updater.newer(tag, Updater.currentVersion(app))) applyUpdate(tag)
        }
    }

    /** Downloads and verifies `tag`, then leaves installation to an explicit user action. */
    fun applyUpdate(tag: String) {
        updateJob?.cancel()
        update = UpdateUi.Downloading(tag, 0f)
        updateJob = viewModelScope.launch {
            try {
                val apk = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                    Updater.download(app, tag) { p -> update = UpdateUi.Downloading(tag, p) }
                }
                update = UpdateUi.Ready(tag, apk)
            } catch (e: kotlinx.coroutines.CancellationException) { throw e
            } catch (e: Exception) { update = Updater.failure(e).let { UpdateUi.Failed(tag, it.text, it.retryable) } }
        }
    }

    fun installUpdate(u: UpdateUi.Ready) {
        update = if (Updater.install(app, u.apk)) UpdateUi.Installing(u.tag) else UpdateUi.Failed(u.tag, "allow installs from kokogram, then tap install", retryable = true)
    }

    fun dismissUpdate() { updateJob?.cancel(); update = UpdateUi.Idle }

    /** A delete waiting out its undo window. Nothing has left the device while this is set. */
    var heldDelete by mutableStateOf<Long?>(null)
        private set
    private var heldJob: kotlinx.coroutines.Job? = null

    /** Holds the delete for a moment so a mistap can be taken back. The core sends nothing until it lands. */
    fun delete(m: FfiMessage) {
        heldJob?.cancel()
        heldDelete = m.id
        heldJob = viewModelScope.launch {
            kotlinx.coroutines.delay(5000)
            if (heldDelete != m.id) return@launch
            heldDelete = null
            try { core.delete(m.id) } catch (e: Exception) { error = clean(e) }
        }
    }

    /** Undo stops the delete. It does not take back a message the other person has already read. */
    fun undoDelete() {
        heldJob?.cancel()
        heldJob = null
        heldDelete = null
    }
}

/**
 * What a chat's list preview says about a last message that was deleted. Its own function so a test can pin the words:
 * the list and the row have to agree, and a delete still in the outbox has not reached the other devices, so the preview
 * says so too. Same sentence as the web, the desktop and iOS.
 */
internal fun deletedPreview(pending: Boolean): String =
    if (pending) "message deleted, still going out" else "message deleted"

/**
 * What to show a person when something fails.
 *
 * Never empty and never null: an exception with no message is described by its class, because "no message" and "no
 * failure" have to be different things. The `reason=` prefix comes from the server's error strings and is noise here.
 */
internal fun describeFailure(e: Throwable): String {
    val message = e.message?.removePrefix("reason=")?.trim()
    if (!message.isNullOrEmpty()) return message
    val name = e::class.java.simpleName.ifEmpty { e::class.java.name }
    return "$name with no message"
}
