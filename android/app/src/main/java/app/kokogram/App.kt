package app.kokogram

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import uniffi.kokogram_ffi.*
import java.util.concurrent.CopyOnWriteArrayList

/** Owns the one core for the process. The UI and the service both subscribe to its events. */
class App : Application(), EventListener {
    lateinit var core: KokogramCore
    lateinit var store: Store
    lateinit var prefs: UiPrefs
    /** Set when the last start had to throw local data away; the login screen shows it once. */
    var recovered: String? = null
    private val subs = CopyOnWriteArrayList<(FfiEvent) -> Unit>()

    override fun onCreate() {
        super.onCreate()
        val gp = getSharedPreferences("kokogram_guard", Context.MODE_PRIVATE)
        val guard = CrashGuard(object : GuardStore {
            override var strikes: Int
                get() = gp.getInt("strikes", 0)
                set(v) { gp.edit().putInt("strikes", v).commit() }
            override var pending: Boolean
                get() = gp.getBoolean("pending", false)
                set(v) { gp.edit().putBoolean("pending", v).commit() }
        })
        val log = filesDir.resolve("last-crash.txt")
        val prior = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { t, e ->
            runCatching { log.writeText("${t.name}\n${e.stackTraceToString()}") }
            prior?.uncaughtException(t, e)
        }
        val recovery = guard.begin()
        recovered = CrashGuard.message(recovery)
        val dir = filesDir.resolve("kokogram")
        if (recovery != Recovery.NONE) dir.deleteRecursively()
        store = openStore(recovery == Recovery.SESSION)
        prefs = UiPrefs(this)
        core = openCore(dir)
        store.load()?.let { (s, u, t) -> core.restoreSession(s, u, t) }
        core.startEvents(this)
        Handler(Looper.getMainLooper()).postDelayed({ guard.stable() }, 8000)
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CH_MSG, "Messages", NotificationManager.IMPORTANCE_HIGH))
        nm.createNotificationChannel(NotificationChannel(CH_SVC, "Connection", NotificationManager.IMPORTANCE_MIN))
    }

    /** A Keystore that no longer opens the stored session is the same as no session. */
    private fun openStore(wipe: Boolean): Store {
        if (!wipe) runCatching { return Store(this) }
        deleteSharedPreferences("kokogram_session")
        return Store(this)
    }

    /** A cache the core cannot open is rebuilt from the server. */
    private fun openCore(dir: java.io.File): KokogramCore =
        try { KokogramCore.open(dir.apply { mkdirs() }.path, false) }
        catch (e: Throwable) {
            dir.deleteRecursively()
            KokogramCore.open(dir.apply { mkdirs() }.path, false)
        }

    override fun onEvent(event: FfiEvent) { subs.forEach { it(event) } }
    fun subscribe(f: (FfiEvent) -> Unit) = subs.add(f)
    fun unsubscribe(f: (FfiEvent) -> Unit) = subs.remove(f)

    companion object {
        const val CH_MSG = "messages"
        const val CH_SVC = "connection"
    }
}
