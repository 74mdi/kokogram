package app.kokogram

import android.content.Context
import android.util.Log
import org.unifiedpush.android.connector.MessagingReceiver
import org.unifiedpush.android.connector.UnifiedPush
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/**
 * UnifiedPush: a distributor app (ntfy, etc.) holds one connection for every app on the phone.
 * The server POSTs a tiny { channel, message } ping to our endpoint when the user has no live
 * socket. The ping carries no content: on receipt we just wake the connection service, and the
 * core fetches and notifies like it would on a normal websocket event.
 */
object Push {
    private const val TAG = "kokogram-push"

    /** Registers with the user's chosen distributor. Returns false when none is installed. */
    fun register(ctx: Context): Boolean {
        val ds = UnifiedPush.getDistributors(ctx)
        if (ds.isEmpty()) return false
        if (UnifiedPush.getSavedDistributor(ctx) == null) UnifiedPush.saveDistributor(ctx, ds.first())
        UnifiedPush.registerApp(ctx)
        return true
    }

    fun unregister(ctx: Context) {
        val app = ctx.applicationContext as App
        app.store.endpoint()?.let { post(app, "/api/push/remove", it, false) }
        app.store.saveEndpoint(null)
        UnifiedPush.unregisterApp(ctx)
    }

    internal fun post(app: App, path: String, endpoint: String, withKind: Boolean) {
        val (server, _, token) = app.store.load() ?: return
        thread {
            try {
                val c = URL(server.trimEnd('/') + path).openConnection() as HttpURLConnection
                c.requestMethod = "POST"
                c.setRequestProperty("Authorization", "Bearer $token")
                c.setRequestProperty("Content-Type", "application/json")
                c.doOutput = true
                val kind = if (withKind) "\"kind\":\"unifiedpush\"," else ""
                c.outputStream.use { it.write("{$kind\"endpoint\":\"${endpoint.replace("\"", "\\\"")}\"}".toByteArray()) }
                Log.i(TAG, "POST $path -> ${c.responseCode}")
                c.disconnect()
            } catch (e: Exception) { Log.w(TAG, "POST $path failed: $e") }
        }
    }
}

class PushReceiver : MessagingReceiver() {
    override fun onNewEndpoint(context: Context, endpoint: String, instance: String) {
        val app = context.applicationContext as App
        app.store.saveEndpoint(endpoint)
        Push.post(app, "/api/push", endpoint, true)
    }

    override fun onMessage(context: Context, message: ByteArray, instance: String) {
        ConnectionService.start(context)
        (context.applicationContext as App).core.networkChanged()
    }

    override fun onRegistrationFailed(context: Context, instance: String) { Log.w("kokogram-push", "registration failed") }

    override fun onUnregistered(context: Context, instance: String) {
        (context.applicationContext as App).store.saveEndpoint(null)
    }
}
