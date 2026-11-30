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

    fun save(server: String, user: String, token: String) =
        prefs.edit().putString("server", server).putString("user", user).putString("token", token).apply()

    fun load(): Triple<String, String, String>? {
        val s = prefs.getString("server", null) ?: return null
        val u = prefs.getString("user", null) ?: return null
        val t = prefs.getString("token", null) ?: return null
        return Triple(s, u, t)
    }

    fun endpoint(): String? = prefs.getString("endpoint", null)
    fun saveEndpoint(e: String?) = prefs.edit().apply { if (e == null) remove("endpoint") else putString("endpoint", e) }.apply()

    fun clear() = prefs.edit().clear().apply()
}
