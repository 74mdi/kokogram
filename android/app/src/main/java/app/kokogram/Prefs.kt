package app.kokogram

import android.content.Context

/** Per-device choices that are not secrets. Theme, shape and accent also sync to the account; the rest stay here. */
class UiPrefs(ctx: Context) {
    private val p = ctx.getSharedPreferences("kokogram_ui", Context.MODE_PRIVATE)

    var theme: String
        get() = p.getString("theme", "system") ?: "system"
        set(v) = p.edit().putString("theme", v).apply()
    var shape: String
        get() = p.getString("shape", "sharp") ?: "sharp"
        set(v) = p.edit().putString("shape", v).apply()
    /** `#rrggbb`, or empty for the theme's own accent. */
    var accent: String
        get() = p.getString("accent", "") ?: ""
        set(v) = p.edit().putString("accent", v).apply()
    var notify: Boolean
        get() = p.getBoolean("notify", true)
        set(v) = p.edit().putBoolean("notify", v).apply()
    /** Check GitHub for a newer release when you sign in or open the app. */
    var updateCheck: Boolean
        get() = p.getBoolean("update_check", true)
        set(v) = p.edit().putBoolean("update_check", v).apply()
    /** Whether this device has already been told that the account has another device. Kept per account. */
    fun toldAboutOtherDevices(username: String): Boolean = p.getBoolean("devices-told:$username", false)

    fun toldAboutOtherDevices(username: String, told: Boolean) = p.edit().putBoolean("devices-told:$username", told).apply()

    /** Whether this account has been told its queue could not be sealed. Once is once. */
    fun toldAboutUnsealedQueue(username: String): Boolean = p.getBoolean("queue-told:$username", false)

    fun toldAboutUnsealedQueue(username: String, told: Boolean) = p.edit().putBoolean("queue-told:$username", told).apply()

    /** Keep the connection (and so your online dot and notifications) after the app is swiped away. Off means closing the app signs you off. */
    var stayConnected: Boolean
        get() = p.getBoolean("stay_connected", false)
        set(v) = p.edit().putBoolean("stay_connected", v).apply()
    /** Notifications say "New message" and nothing else. */
    var hideText: Boolean
        get() = p.getBoolean("hide_text", false)
        set(v) = p.edit().putBoolean("hide_text", v).apply()
}
