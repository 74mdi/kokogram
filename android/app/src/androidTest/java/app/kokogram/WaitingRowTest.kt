package app.kokogram

import android.graphics.Bitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * A message to someone who has not opened Kokogram on a device yet, on a real emulator.
 *
 * The desktop is where this state was first driven, and it is the only client where it has been seen on a screen. This is
 * the same scene folded into the nightly sweep so the phone gets a frame too: the row says "waiting" with the sentence
 * naming the person, it is not drawn as a failure, there is nothing to retry, and then the other account signs in on a
 * device of its own and the message goes by itself without anyone pressing anything.
 *
 * The run names itself in two places rather than in a note: the message text carries a clock stamp, and the picture's file
 * name carries the same stamp, so two runs cannot produce the same frame and nobody has to say which run this was.
 */
@RunWith(AndroidJUnit4::class)
class WaitingRowTest {
    @get:Rule
    val rule = createComposeRule()

    private fun waitForText(text: String, timeout: Long = 30_000) {
        try {
            rule.waitUntil(timeout) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
        } catch (e: Throwable) {
            // A wait that gives up has to say what was on the screen. The first two runs of this test failed with
            // "Condition still not satisfied after 40000 ms" and nothing else, which leaves the next person guessing at
            // which words the row actually drew.
            // The words on the screen, one line per node and split into short pieces: the full semantics tree is one
            // multi-line string, and the emulator's log kept only its first line - "Printing with useUnmergedTree" and
            // nothing else - which is the same silence this print exists to end.
            val texts = rule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text)).fetchSemanticsNodes()
                .flatMap { it.config.getOrNull(SemanticsProperties.Text)?.map { t -> t.text } ?: emptyList() }
            val screen = texts.joinToString(" | ")
            for ((i, c) in screen.chunked(300).withIndex()) println("KOKOGRAM-SCREEN ${i + 1}: $c")
            throw AssertionError("no node reading \"$text\" within $timeout ms; the screen said: $screen", e)
        }
    }

    /** Puts an account on the server without a device: registering over HTTP makes no device, which is the whole point. */
    private fun registerOnly(server: String, name: String) {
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

    @Test
    fun aMessageWaitingForSomeoneWithNoDeviceSaysSoAndThenGoesByItself() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "wr$stamp"
        val other = "nd$stamp"
        val model = Model(app)
        rule.setContent { KokogramApp(model) }

        waitForText("kokogram", 20_000)
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(me)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()
        waitForText("save your recovery phrase")
        rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
        rule.onNodeWithText("continue").performClick()
        waitForText("notes to self")

        // The other person exists and has never signed in on a device, so there is nothing to encrypt to yet.
        registerOnly(server, other)
        model.startChat(other)
        rule.waitUntil(20_000) { model.chatId != null }
        // On a phone the chat list is what is on screen, so the new chat has to be opened by its row before there is a
        // composer to type into. Without this the test typed into whatever field was showing and then waited forty
        // seconds for a row that was never drawn - the emulator said so at "waiting", not at the send.
        rule.waitUntil(20_000) { rule.onAllNodesWithText(other).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(other)[0].performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().isNotEmpty() }

        val text = "waiting on $stamp"
        rule.onNode(hasSetTextAction()).performTextInput(text)
        rule.waitForIdle()
        rule.onNodeWithContentDescription("send").performClick()
        rule.waitForIdle()

        // The state first, the words second. A run timed out here with the screen reading "sending": the row existed and
        // the core had not yet decided there was nothing to send to, so a wait on the word was really a wait on the
        // network, and its failure could not say which of the two it was. This waits for the core to mark the message
        // waiting - and if it never does, that is the finding, not a slow emulator.
        rule.waitUntil(120_000) { model.waiting(model.chatId ?: 0L).isNotEmpty() }
        waitForText("waiting", 20_000)
        waitForText("this will go when $other opens Kokogram on a device", 20_000)
        assertTrue(
            "a waiting message is not a failure and must not be drawn as one",
            rule.onAllNodesWithText("not sent", substring = true).fetchSemanticsNodes().isEmpty(),
        )
        shot("waiting-row-$stamp", "kokogram-shot-waiting")

        // The other person opens Kokogram on a device. Nobody presses anything on this phone from here on.
        val alice = KokogramCore.open(null, false)
        runBlocking { alice.signIn(server, other, "password123", false, "second") }
        // The row goes by itself: the outbox empties without anyone pressing anything. Waiting on the words would prove
        // nothing - the pending row draws the same words the sent message does, so a text match cannot tell the two
        // states apart, which is exactly how this test passed its wait and then failed its own assertion on the emulator.
        rule.waitUntil(60_000) { model.pending.isEmpty() }
        assertTrue(
            "the words are a message in the chat now",
            rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty(),
        )
        assertTrue(
            "once it has gone there is nothing waiting",
            rule.onAllNodesWithText("waiting").fetchSemanticsNodes().isEmpty(),
        )
        // The second frame, on its own logcat tag: one stream per picture, so the two do not collide in the reassembler.
        shot("waiting-done-$stamp", "kokogram-shot-done")
        alice.close()
    }

    /**
     * The picture goes out the way the pin sheet's does: written to the app's files, then streamed through logcat in
     * bounded base64 chunks, because adb cannot read the app's files on Android 11+ and the orchestrator wipes them
     * between tests. A capture that fails fails the test - a swallowed exception here reads exactly like a missing frame.
     */
    private fun shot(name: String, tag: String) {
        try {
            val roots = rule.onAllNodes(isRoot()).fetchSemanticsNodes()
            check(roots.isNotEmpty()) { "no compose root was found to capture" }
            val image = rule.onAllNodes(isRoot())[roots.size - 1].captureToImage().asAndroidBitmap()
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
}
