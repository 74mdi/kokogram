package app.kokogram

import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import uniffi.kokogram_ffi.FfiEvent

/**
 * Keeps the process alive so the core's websocket stays connected, and turns Notify events into
 * notifications while the UI is closed. Network changes poke the core to reconnect right away.
 */
class ConnectionService : Service() {
    private val app get() = application as App
    private var open: PendingIntent? = null
    private val onEvent: (FfiEvent) -> Unit = { e ->
        when (e) {
            is FfiEvent.Notify -> if (!Foreground.visible) notify(e)
            // The ongoing notification is a claim about this phone's connection. It used to say "Connected for messages"
            // from the moment the service started and never change, so a phone in a tunnel still told the shade it was
            // connected. It follows the core's own events now, which are the only thing that knows.
            is FfiEvent.Connected -> setConnection(true)
            is FfiEvent.Disconnected -> setConnection(false)
            is FfiEvent.SignedOut -> setConnection(false)
            else -> {}
        }
    }
    private val netCb = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = app.core.networkChanged()
    }

    override fun onBind(i: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        startForeground(FOREGROUND_ID, connectionNotification(connected = false), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        app.subscribe(onEvent)
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(netCb)
    }

    /** The ongoing notification, saying what the connection is actually doing. */
    private fun connectionNotification(connected: Boolean): Notification =
        NotificationCompat.Builder(this, App.CH_SVC)
            .setSmallIcon(R.drawable.ic_notify)
            .setContentTitle("Kokogram")
            .setContentText(connectionText(connected))
            .setOngoing(true)
            .apply { open?.let { setContentIntent(it) } }
            .setCategory(Notification.CATEGORY_SERVICE).build()

    private fun setConnection(connected: Boolean) {
        try {
            NotificationManagerCompat.from(this).notify(FOREGROUND_ID, connectionNotification(connected))
        } catch (_: SecurityException) {
            // Notifications switched off for the app: the service is still running, the shade just cannot say so.
        }
    }

    private fun notify(e: FfiEvent.Notify) {
        if (!app.prefs.notify) return
        val hide = app.prefs.hideText
        val open = PendingIntent.getActivity(this, e.chatId.toInt(),
            Intent(this, MainActivity::class.java).putExtra("chat", e.chatId), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(this, App.CH_MSG)
            .setSmallIcon(R.drawable.ic_notify)
            .setContentTitle(if (hide) "New message" else e.author)
            .apply { if (!hide) setContentText(e.content).setStyle(NotificationCompat.BigTextStyle().bigText(e.content)) }
            .setAutoCancel(true).setContentIntent(open)
            .setPriority(if (e.mention || e.direct) NotificationCompat.PRIORITY_HIGH else NotificationCompat.PRIORITY_DEFAULT)
            .build()
        try { NotificationManagerCompat.from(this).notify(e.chatId.toInt(), n) } catch (_: SecurityException) {}
    }

    /** Swiped away from recents. Unless the user chose to stay connected, drop the socket so the server shows them offline. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!app.prefs.stayConnected) {
            stopSelf()
            android.os.Process.killProcess(android.os.Process.myPid())
        }
        super.onTaskRemoved(rootIntent)
    }

    override fun onStartCommand(i: Intent?, f: Int, id: Int) = START_STICKY

    override fun onDestroy() {
        app.unsubscribe(onEvent)
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(netCb)
        super.onDestroy()
    }

    companion object {
        private const val FOREGROUND_ID = 1
        fun start(c: Context) = c.startForegroundService(Intent(c, ConnectionService::class.java))
    }
}

/** Set by the activity so the service doesn't notify for what the user is already looking at. */
object Foreground { @Volatile var visible = false }

/**
 * What the ongoing notification says. The service starts before the socket is up, so it starts by not claiming one, and the
 * core's own events move it. A phone with no connection still receives messages - the server keeps them - and the second
 * line says that rather than implying they are lost.
 */
internal fun connectionText(connected: Boolean): String =
    if (connected) "Connected for messages" else "Not connected, messages arrive when it is back"
