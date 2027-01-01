package app.kokogram

import android.content.ContentValues
import android.graphics.Bitmap
import android.os.Environment
import android.provider.MediaStore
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
    val fileName = name
    try {
        val roots = onAllNodes(isRoot()).fetchSemanticsNodes()
        check(roots.isNotEmpty()) { "no compose root was found to capture" }
        // The outermost root, not the last one: the chat's notice line - the sentence the server refused with - is drawn
        // above the pane the previous choice captured, so the refusal frame showed the row and not the reason. A frame that
        // is meant to carry the server's words has to include the place they are drawn.
        //
        // Taking the outermost root did not fix it, and the reason is now measured rather than guessed: in run 53089514341 the
        // refusal scene logged `error-at-capture=you cannot message this person` and `error-after-capture=you cannot message
        // this person` from the model at the moment of the capture, so the notice was set, and the semantics matcher had
        // found it, and it is still not in the pixels.
        //
        // It is the notice line alone. The typing frame from run 53093391152 shows the whole screen - back arrow, avatar,
        // name, presence dot, search, shield - so this is not a capture that starts below the header. Until the notice's own
        // root is understood, no Android frame in this project can show a notice: say so rather than captioning a picture
        // with words it does not contain.
        val image = onAllNodes(isRoot())[0].captureToImage().asAndroidBitmap()
        val dir = InstrumentationRegistry.getInstrumentation().targetContext.filesDir
        val out = File(dir, "$fileName.png")
        out.outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
        val png = out.readBytes()
        // And a second copy where the workflow can actually reach it. The orchestrator wipes the app's data between tests, so
        // the file above is gone long before the suite ends; the Pictures collection is not the app's data and survives.
        // A picture that arrives as a file is whole or missing - there is no half-written frame to mistake for a real one.
        publishToPictures(fileName, png)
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

/** Puts a picture where `adb pull` can find it: the device's Pictures collection, under a directory of its own. */
fun publishToPictures(fileName: String, png: ByteArray) {
    // The workflow's run id goes on the name here rather than at the call site, so every picture carries its own provenance
    // whichever path took it: a file from an earlier run cannot be passed off as this run's, and the pull asks for this run's
    // name rather than for whatever happens to be in the directory.
    val runId = InstrumentationRegistry.getArguments().getString("runId")?.takeIf { it.isNotBlank() }
    val plain = fileName.removeSuffix(".png")
    val base = if (runId != null) "$plain-$runId" else plain
    try {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "$base.png")
            put(MediaStore.Images.Media.MIME_TYPE, "image/png")
            put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/kokogram-shots")
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val uri = ctx.contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
        if (uri == null) {
            android.util.Log.e("kokogram-shot-publish", "$base: the collection refused an insert; the logcat copy is the only one")
            return
        }
        ctx.contentResolver.openOutputStream(uri)?.use { it.write(png) }
        val done = ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }
        ctx.contentResolver.update(uri, done, null, null)
        android.util.Log.i("kokogram-shot-publish", "$base: published as $uri")
    } catch (e: Throwable) {
        // Not fatal: the logcat copy still exists, and the workflow falls back to it. But it says so, because a silent
        // failure here would look exactly like a frame that was never taken.
        android.util.Log.e("kokogram-shot-publish", "$base: could not be published to Pictures: $e")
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
