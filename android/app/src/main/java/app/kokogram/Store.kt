package app.kokogram

import android.content.Context
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey

/** Keystore-backed storage for the session token. The core never writes it to disk on Android. */
class Store(ctx: Context) {
    private val prefs = EncryptedSharedPreferences.create(
        ctx, "kokogram_session",
        MasterKey.Builder(ctx).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build(),
        EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
        EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
    )

    // commit(), not apply(): apply() hands the write to a background thread, and a process that dies before that thread
    // runs loses it. Run 52773586176 showed the cost - the online half wrote a session with a 64-character token and the
    // next process found nothing, because the test process was stopped before the write reached disk. The same thing
    // happens to a person: sign in, have the system kill the app, and they are logged out. A token is written once at
    // sign-in, so the few milliseconds a synchronous write costs here are the cheapest thing in the app.
    fun save(server: String, user: String, token: String): Boolean =
        prefs.edit().putString("server", server).putString("user", user).putString("token", token).commit()

    fun load(): Triple<String, String, String>? {
        val s = prefs.getString("server", null) ?: return null
        val u = prefs.getString("user", null) ?: return null
        val t = prefs.getString("token", null) ?: return null
        return Triple(s, u, t)
    }

    fun endpoint(): String? = prefs.getString("endpoint", null)
    fun saveEndpoint(e: String?) = prefs.edit().apply { if (e == null) remove("endpoint") else putString("endpoint", e) }.apply()

    // Synchronous for the same reason as save: a sign-out that does not reach disk leaves the session behind.
    fun clear(): Boolean = prefs.edit().clear().commit()
}
