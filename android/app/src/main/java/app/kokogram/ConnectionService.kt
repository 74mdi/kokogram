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
    private val onEvent: (FfiEvent) -> Unit = { e ->
        if (e is FfiEvent.Notify && !Foreground.visible) notify(e)
    }
    private val netCb = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = app.core.networkChanged()
    }

    override fun onBind(i: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val n = NotificationCompat.Builder(this, App.CH_SVC)
            .setSmallIcon(R.drawable.ic_notify)
            .setContentTitle("Kokogram")
            .setContentText("Connected for messages")
            .setOngoing(true).setContentIntent(open).setCategory(Notification.CATEGORY_SERVICE).build()
        startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        app.subscribe(onEvent)
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(netCb)
    }

    private fun notify(e: FfiEvent.Notify) {
        if (!app.prefs.notify) return
        val hide = app.prefs.hideText
        val open = PendingIntent.getActivity(this, e.channelId.toInt(),
            Intent(this, MainActivity::class.java).putExtra("channel", e.channelId), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(this, App.CH_MSG)
            .setSmallIcon(R.drawable.ic_notify)
            .setContentTitle(if (hide) "New message" else e.author)
            .apply { if (!hide) setContentText(e.content).setStyle(NotificationCompat.BigTextStyle().bigText(e.content)) }
            .setAutoCancel(true).setContentIntent(open)
            .setPriority(if (e.mention || e.direct) NotificationCompat.PRIORITY_HIGH else NotificationCompat.PRIORITY_DEFAULT)
            .build()
        try { NotificationManagerCompat.from(this).notify(e.channelId.toInt(), n) } catch (_: SecurityException) {}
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
        fun start(c: Context) = c.startForegroundService(Intent(c, ConnectionService::class.java))
    }
}

/** Set by the activity so the service doesn't notify for what the user is already looking at. */
object Foreground { @Volatile var visible = false }
