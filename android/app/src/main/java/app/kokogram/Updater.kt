package app.kokogram

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * Finds the newest GitHub release and installs its APK. It reads the `releases/latest` redirect instead of the
 * REST API, which rate-limits anonymous callers at 60 an hour per address.
 */
object Updater {
    private const val REPO = "https://github.com/74mdi/kokogram"
    /**
     * The Android build a release ships, read from its own SHA256SUMS. The name carries the version, so it is found
     * rather than assumed: this used to be the constant "app-release.apk", which no release has ever contained, so the
     * app could never update itself and said "no checksum for the apk" instead.
     */
    fun apkIn(sums: String): String? =
        sums.lineSequence().map { it.trim().split(Regex("\\s+"), 2) }
            .mapNotNull { if (it.size == 2) it[1].removePrefix("*") else null }
            .firstOrNull { it.startsWith("kokogram-") && it.endsWith("-android-arm64.apk") }

    /** A failure as a person should read it, and whether trying again can change it. */
    data class Failure(val text: String, val retryable: Boolean)

    fun failure(e: Exception): Failure {
        val m = e.message ?: ""
        return when {
            m.startsWith("this release has no Android build") -> Failure("this release has no Android app to install yet", false)
            m.startsWith("the release lists no checksum") -> Failure("this release is missing its checksum, so nothing was downloaded", false)
            m.startsWith("checksums missing") -> Failure("this release has no checksum file, so nothing was downloaded", false)
            m.startsWith("download failed") -> Failure("the app could not be downloaded from the release", true)
            m.startsWith("checksum mismatch") -> Failure("the download did not match its checksum and was thrown away", true)
            e is java.net.SocketTimeoutException || e is java.net.UnknownHostException -> Failure("could not reach the update server", true)
            else -> Failure("the update could not be downloaded", true)
        }
    }
    private const val TIMEOUT_MS = 15_000

    /** True when `latest` ("v4.2.5") is a higher version than `current` ("4.2.4"). Non-numbers count as 0. */
    fun newer(latest: String, current: String): Boolean {
        fun parts(v: String) = v.removePrefix("v").substringBefore('-').split('.').map { it.toIntOrNull() ?: 0 }
        val a = parts(latest)
        val b = parts(current)
        for (i in 0 until maxOf(a.size, b.size)) {
            val x = a.getOrElse(i) { 0 }
            val y = b.getOrElse(i) { 0 }
            if (x != y) return x > y
        }
        return false
    }

    /** The hash listed for `name` in a `sha256sum` file ("<hex>  <name>" per line). */
    fun hashFor(sums: String, name: String): String? =
        sums.lineSequence().map { it.trim().split(Regex("\\s+"), 2) }
            .firstOrNull { it.size == 2 && it[1].removePrefix("*") == name }?.get(0)?.lowercase()

    private fun open(url: String, follow: Boolean = true): HttpURLConnection =
        (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = TIMEOUT_MS; readTimeout = TIMEOUT_MS; instanceFollowRedirects = follow
            setRequestProperty("User-Agent", "kokogram-android")
        }

    /** Blocking. The tag of the newest published release, such as "v4.2.5". */
    fun latestTag(): String {
        val c = open("$REPO/releases/latest", follow = false)
        try {
            if (c.responseCode !in 300..399) throw IOException("GitHub answered ${c.responseCode}")
            val to = c.getHeaderField("Location") ?: throw IOException("no release found")
            return to.substringAfterLast("/tag/", "").ifEmpty { throw IOException("no release found") }
        } finally { c.disconnect() }
    }

    fun currentVersion(ctx: Context): String = ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: "0"

    /** Blocking. Downloads the APK of `tag`, reporting 0..1, and checks it against the release's SHA256SUMS before returning it. */
    fun download(ctx: Context, tag: String, onProgress: (Float) -> Unit): File {
        val sums = open("$REPO/releases/download/$tag/SHA256SUMS").run {
            try { if (responseCode != 200) throw IOException("checksums missing (${responseCode})"); inputStream.bufferedReader().readText() } finally { disconnect() }
        }
        val asset = apkIn(sums) ?: throw IOException("this release has no Android build")
        val want = hashFor(sums, asset) ?: throw IOException("the release lists no checksum for $asset")
        val dir = File(ctx.cacheDir, "updates").apply { mkdirs(); listFiles()?.forEach { it.delete() } }
        val part = File(dir, "kokogram.apk.part")
        val md = MessageDigest.getInstance("SHA-256")
        val c = open("$REPO/releases/download/$tag/$asset")
        try {
            if (c.responseCode != 200) throw IOException("download failed (${c.responseCode})")
            val total = c.contentLengthLong
            var got = 0L
            c.inputStream.use { input ->
                part.outputStream().use { out ->
                    val buf = ByteArray(32 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        out.write(buf, 0, n); md.update(buf, 0, n); got += n
                        if (total > 0) onProgress(got.toFloat() / total)
                    }
                }
            }
            if (total > 0 && got != total) throw IOException("download cut short")
        } catch (e: Exception) { part.delete(); throw e } finally { c.disconnect() }
        val have = md.digest().joinToString("") { "%02x".format(it) }
        if (have != want) { part.delete(); throw IOException("checksum mismatch, file discarded") }
        return File(dir, "kokogram.apk").also { part.renameTo(it) }
    }

    /** Hands the APK to the system installer. Returns false after opening the settings page where installs from kokogram must be allowed first. */
    fun install(ctx: Context, apk: File): Boolean {
        if (!ctx.packageManager.canRequestPackageInstalls()) {
            ctx.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${ctx.packageName}")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return false
        }
        val uri = FileProvider.getUriForFile(ctx, "${ctx.packageName}.updates", apk)
        ctx.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
        return true
    }
}
