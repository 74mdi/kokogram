package app.kokogram

import android.graphics.Bitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * The three things every scene in this bundle needs, written once: a wait that says what was on the screen when it gave up,
 * a picture streamed out through logcat, and an account on the server with no device.
 */

/** Waits for a node reading [text], and when it gives up says what the screen actually held. */
fun ComposeTestRule.waitForText(text: String, timeout: Long = 30_000) {
    try {
        waitUntil(timeout) { onAllNodes(androidx.compose.ui.test.hasText(text)).fetchSemanticsNodes().isNotEmpty() }
    } catch (e: Throwable) {
        // A wait that gives up has to say what was on the screen: the first runs of the waiting-row scene failed with
        // "Condition still not satisfied" and nothing else, which leaves the next person guessing at which words the row
        // drew. The full semantics tree is one multi-line string that the emulator's log keeps only the first line of, so
        // the text is collected and printed in short pieces.
        val texts = onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text)).fetchSemanticsNodes()
            .flatMap { it.config.getOrNull(SemanticsProperties.Text)?.map { t -> t.text } ?: emptyList() }
        val screen = texts.joinToString(" | ")
        for ((i, c) in screen.chunked(300).withIndex()) println("KOKOGRAM-SCREEN ${i + 1}: $c")
        throw AssertionError("no node reading \"$text\" within $timeout ms; the screen said: $screen", e)
    }
}

/**
 * Writes the picture of what is on screen, then streams it out through logcat in bounded base64 chunks: adb cannot read the
 * app's files on Android 11+ and the orchestrator wipes them between tests, so the file this writes is gone long before the
 * workflow could pull it. That is why the picture travels through a ring buffer, and why the buffer is made large and the
 * reassembler refuses a short emission by name - the transport can lose chunks under load, and the one thing it must never do
 * is hand back a picture that looks whole.
 */
fun ComposeTestRule.shot(name: String, tag: String) {
    try {
        val roots = onAllNodes(isRoot()).fetchSemanticsNodes()
        check(roots.isNotEmpty()) { "no compose root was found to capture" }
        // The outermost root, not the last one: the chat's notice line - the sentence the server refused with - is drawn
        // above the pane the previous choice captured, so the refusal frame showed the row and not the reason. A frame that
        // is meant to carry the server's words has to include the place they are drawn.
        val image = onAllNodes(isRoot())[0].captureToImage().asAndroidBitmap()
        val dir = InstrumentationRegistry.getInstrumentation().targetContext.filesDir
        val out = File(dir, "$name.png")
        out.outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
        val png = out.readBytes()
        check(png.size > 8 && png[0] == 0x89.toByte() && png[1] == 'P'.code.toByte() && png[2] == 'N'.code.toByte() && png[3] == 'G'.code.toByte()) {
            "$name.png is not a PNG (${png.size} bytes)"
        }
        val b64 = android.util.Base64.encodeToString(png, android.util.Base64.NO_WRAP)
        val chunk = 3000
        val parts = (b64.length + chunk - 1) / chunk
        android.util.Log.i(tag, "b64 begin $parts ${png.size}")
        for (i in 0 until parts) {
            val piece = b64.substring(i * chunk, minOf(b64.length, (i + 1) * chunk))
            android.util.Log.i(tag, "b64 $i/$parts $piece")
        }
        android.util.Log.i(tag, "b64 end")
    } catch (e: Throwable) {
        android.util.Log.e(tag, "the $name picture failed: $e", e)
        throw AssertionError("the $name picture was not written: $e", e)
    }
}

/** Puts an account on the server without a device: registering over HTTP makes no device, which is the whole point. */
fun registerOnly(server: String, name: String) {
    val conn = (URL("$server/api/register").openConnection() as HttpURLConnection).apply {
        requestMethod = "POST"
        doOutput = true
        setRequestProperty("Content-Type", "application/json")
        connectTimeout = 10_000
        readTimeout = 10_000
    }
    conn.outputStream.use { it.write("""{"username":"$name","password":"password123"}""".toByteArray()) }
    val code = conn.responseCode
    conn.disconnect()
    check(code == 200) { "registering $name returned $code, so this run would prove nothing" }
}
