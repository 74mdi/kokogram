package app.kokogram

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateListOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.launch
import uniffi.kokogram_ffi.*

private val themes = setOf("system", "light", "dark", "amoled", "contrast")
private val shapes = setOf("rounded", "sharp", "pill")

class Model(private val app: App) : ViewModel() {
    private val store = app.store
    val core: KokogramCore = app.core
    private val listener: (FfiEvent) -> Unit = { onEvent(it) }

    var state by mutableStateOf<FfiState?>(null)
    var loggedIn by mutableStateOf(false)
    var online by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)
    var busy by mutableStateOf(false)
    var serverId by mutableStateOf<Long?>(null)
    var channelId by mutableStateOf<Long?>(null)
    var dmMode by mutableStateOf(false)
    val messages = mutableStateListOf<FfiMessage>()
    var notice by mutableStateOf<String?>(null)
    var typing by mutableStateOf<String?>(null)
    var theme by mutableStateOf(app.prefs.theme)
    var shape by mutableStateOf(app.prefs.shape)
    var accent by mutableStateOf(app.prefs.accent)
    var notifyOn by mutableStateOf(app.prefs.notify)
    var hideText by mutableStateOf(app.prefs.hideText)
    var updateCheckOn by mutableStateOf(app.prefs.updateCheck)
    var stayConnected by mutableStateOf(app.prefs.stayConnected)
    var update by mutableStateOf<UpdateUi>(UpdateUi.Idle)
    var settingsOpen by mutableStateOf(false)
    var serverSettings by mutableStateOf<Long?>(null)
    var loadingFirst by mutableStateOf(false)
    var searchOpen by mutableStateOf(false)
    var membersOf by mutableStateOf<Long?>(null)
    var memberOf by mutableStateOf<Pair<Long, String>?>(null)
    var newMessageOpen by mutableStateOf(false)
    var addServerOpen by mutableStateOf(false)
    var reply by mutableStateOf<FfiMessage?>(null)
    var editing by mutableStateOf<FfiMessage?>(null)
    private var presenceTick by mutableStateOf(0)
    /** Bumped to ask the composer to take focus (and so raise the keyboard) again. */
    var refocus by mutableStateOf(0)
    /** Unread count the channel had when it was opened, for the divider. */
    var openUnread by mutableStateOf(0)
    /** Unsent text per channel. Kept for the life of the process. */
    val drafts = HashMap<Long, String>()

    init {
        error = app.recovered
        app.subscribe(listener)
        if (store.load() != null) { loggedIn = true; syncAppearance(); refresh(); ConnectionService.start(app); Push.register(app); checkUpdate() }
    }

    override fun onCleared() { app.unsubscribe(listener) }

    // Called on a core thread: hop to the main dispatcher before touching Compose state.
    private fun onEvent(event: FfiEvent) {
        viewModelScope.launch {
            when (event) {
                is FfiEvent.Connected -> online = true
                is FfiEvent.Disconnected -> online = false
                is FfiEvent.SignedOut -> { store.clear(); loggedIn = false; state = null; error = event.reason }
                is FfiEvent.StateChanged -> refresh()
                is FfiEvent.MessagesChanged -> if (event.channelId == channelId) { typingJob?.cancel(); typing = null; reload() }
                is FfiEvent.PresenceChanged -> presenceTick++
                is FfiEvent.Typing -> if (event.channelId == channelId) showTyping(event.username)
                else -> {}
            }
        }
    }

    /** True when `name` has a live socket on the server. Your own row follows your own connection. */
    fun userOnline(name: String): Boolean {
        presenceTick // read so composables that call this redraw on a presence event
        return if (name == state?.username) online else core.userOnline(name)
    }

    private var typingJob: kotlinx.coroutines.Job? = null

    /** The server only says "typing" and never "stopped", so the line clears itself 3 seconds after the last signal. */
    private fun showTyping(who: String) {
        typing = who
        typingJob?.cancel()
        typingJob = viewModelScope.launch { kotlinx.coroutines.delay(3000); typing = null }
    }

    /** The generated errors print as "reason=...", show only the reason. */
    private fun clean(e: Exception): String? = e.message?.removePrefix("reason=")

    private fun refresh() { state = core.state(); online = core.isOnline() }

    private var window = 100u
    private var paging = false

    private fun reload() {
        val id = channelId ?: return
        val list = core.cached(id, null, window).sortedBy { it.id.takeIf { i -> i > 0 } ?: Long.MAX_VALUE }
        messages.clear(); messages.addAll(list)
        core.markRead(id)
    }

    /** Called when the list is scrolled to its oldest row. Fetches 50 older messages if a full window is showing. */
    fun older() {
        val id = channelId ?: return
        val oldest = messages.firstOrNull { it.id > 0 }?.id ?: return
        if (paging || messages.size < window.toInt()) return
        paging = true
        viewModelScope.launch {
            try { core.page(id, oldest, 50u); window += 50u; reload() } catch (e: Exception) { error = clean(e) }
            paging = false
        }
    }

    fun signIn(server: String, user: String, pass: String, register: Boolean) {
        busy = true; error = null
        viewModelScope.launch {
            try {
                core.signIn(server.trim(), user.trim(), pass, register)
                core.sessionToken()?.let { store.save(server.trim(), user.trim(), it) }
                loggedIn = true; syncAppearance(); refresh(); ConnectionService.start(app); Push.register(app); checkUpdate()
            } catch (e: Exception) { error = clean(e) ?: "sign in failed" }
            busy = false
        }
    }

    fun signOut() = viewModelScope.launch {
        try { Push.unregister(app); core.signOut() } catch (_: Exception) {}
        store.clear(); app.stopService(android.content.Intent(app, ConnectionService::class.java)); loggedIn = false; state = null; serverId = null; channelId = null; dmMode = false
    }

    fun open(channel: Long?) {
        openUnread = state?.let { st -> (st.servers.flatMap { it.channels } + st.dms).firstOrNull { it.id == channel }?.unread?.toInt() } ?: 0
        channelId = channel
        reply = null; editing = null
        core.setForeground(channel)
        window = 100u
        messages.clear()
        typing = null
        if (channel != null) {
            reload()
            loadingFirst = messages.isEmpty()
            viewModelScope.launch {
                try { core.page(channel, null, 50u); reload() } catch (e: Exception) { error = clean(e) }
                loadingFirst = false
            }
        }
    }

    val inviteRe = Regex("""invite code ([A-Za-z0-9]+)""")

    fun join(code: String) = viewModelScope.launch {
        try { core.joinServer(code); refresh() } catch (e: Exception) { error = clean(e) }
    }

    /** /invite shows a code, /invite name DMs it, /kick name removes a member. Same grammar as desktop. */
    private fun slash(id: Long, text: String): Boolean {
        val parts = text.trim().split(Regex("\\s+"))
        val server = state?.servers?.firstOrNull { sv -> sv.channels.any { it.id == id } }
        when (parts[0]) {
            "/invite" -> viewModelScope.launch {
                try {
                    val sv = server ?: throw IllegalStateException("not in a server channel")
                    val code = core.createInvite(sv.id)
                    if (parts.size == 1) notice = "Invite code: $code"
                    else {
                        val dm = core.openDm(parts[1])
                        core.send(dm, "Join ${sv.name} with invite code $code", null)
                        notice = "Invite sent to ${parts[1]}"
                    }
                } catch (e: Exception) { error = clean(e) }
            }
            "/kick" -> viewModelScope.launch {
                try {
                    val sv = server ?: throw IllegalStateException("not in a server channel")
                    if (parts.size < 2) throw IllegalArgumentException("usage: /kick name")
                    core.kick(sv.id, parts[1]); notice = "Kicked ${parts[1]}"
                } catch (e: Exception) { error = clean(e) }
            }
            "/webhook" -> viewModelScope.launch {
                try {
                    if (parts.size < 2) throw IllegalArgumentException("usage: /webhook name")
                    notice = "Webhook URL, shown once: " + core.createWebhook(id, parts[1])
                } catch (e: Exception) { error = clean(e) }
            }
            else -> return false
        }
        return true
    }

    fun send(text: String) {
        val id = channelId ?: return
        if (text.isBlank()) return
        if (text.startsWith("/") && editing == null && slash(id, text)) return
        try {
            val e = editing
            if (e != null) core.edit(e.id, text.trim()) else core.send(id, text.trim(), reply?.id?.takeIf { it > 0 })
            reply = null; editing = null; reload()
        } catch (e: Exception) { error = clean(e) }
    }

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
        try { call(); refresh(); done() } catch (e: Exception) { error = clean(e) }
    }

    suspend fun memberInfo(server: Long, name: String): FfiMemberInfo = core.memberInfo(server, name)
    fun searchMessages(q: String): List<FfiMessage> {
        val id = channelId ?: return emptyList()
        return core.search(q, id, null, 50u)
    }

    suspend fun searchUsers(q: String): List<String> = core.searchUsers(q)

    /** Opens the server the user just made or joined. */
    private fun landOn(id: Long) { serverId = id; dmMode = false; addServerOpen = false }
    fun createServer(name: String) = act { landOn(core.createServer(name)) }
    fun joinWithCode(code: String) = act { landOn(core.joinServer(code)) }

    fun startDm(name: String) = act { open(core.openDm(name)); dmMode = true; newMessageOpen = false }

    fun changeNotify(on: Boolean) { notifyOn = on; app.prefs.notify = on }
    fun changeHideText(on: Boolean) { hideText = on; app.prefs.hideText = on }
    fun changeUpdateCheck(on: Boolean) { updateCheckOn = on; app.prefs.updateCheck = on; if (on) checkUpdate() else update = UpdateUi.Idle }
    fun changeStayConnected(on: Boolean) { stayConnected = on; app.prefs.stayConnected = on }

    private var updateJob: kotlinx.coroutines.Job? = null

    /** Asks GitHub for the newest release. Silent when there is nothing newer or the network is down. */
    fun checkUpdate() {
        if (!updateCheckOn || update !is UpdateUi.Idle) return
        updateJob = viewModelScope.launch {
            val tag = try { kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { Updater.latestTag() } } catch (_: Exception) { return@launch }
            if (Updater.newer(tag, Updater.currentVersion(app))) update = UpdateUi.Available(tag)
        }
    }

    /** Downloads and installs `tag`. A failure leaves a Retry button; progress is 0..1. */
    fun applyUpdate(tag: String) {
        updateJob?.cancel()
        update = UpdateUi.Downloading(tag, 0f)
        updateJob = viewModelScope.launch {
            try {
                val apk = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                    Updater.download(app, tag) { p -> update = UpdateUi.Downloading(tag, p) }
                }
                update = if (Updater.install(app, apk)) UpdateUi.Installing(tag) else UpdateUi.Failed(tag, "allow installs from kokogram, then tap retry")
            } catch (e: kotlinx.coroutines.CancellationException) { throw e
            } catch (e: Exception) { update = UpdateUi.Failed(tag, e.message ?: "download failed") }
        }
    }

    fun dismissUpdate() { updateJob?.cancel(); update = UpdateUi.Idle }

    fun delete(m: FfiMessage) {
        try { core.delete(m.id) } catch (e: Exception) { error = clean(e) }
    }
}
