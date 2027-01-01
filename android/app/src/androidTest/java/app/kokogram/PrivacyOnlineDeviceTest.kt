package app.kokogram

import android.graphics.Bitmap
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.assertIsDisplayed
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.io.FileOutputStream
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The privacy switches on a phone, with the account answering: the three switches must show what the account has, which is
 * typing indicators off, and the card must say nothing about failing to ask.
 *
 * The account is real (the server this job starts), the ask is the app's own, and the frame is taken from the device.
 */
@RunWith(AndroidJUnit4::class)
class PrivacyOnlineDeviceTest {
    @get:Rule
    val rule = createComposeRule()

    private fun waitFor(what: String, timeout: Long = 40_000, cond: () -> Boolean) {
        val until = System.currentTimeMillis() + timeout
        while (System.currentTimeMillis() < until) {
            if (cond()) return
            Thread.sleep(100)
        }
        throw AssertionError("$what did not happen in ${timeout / 1000}s")
    }

    private fun shoot(name: String) {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val bmp: Bitmap = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
        // The app's own files directory: the job reads frames with `run-as`, and adb cannot read external files on 11+.
        val dir = ctx.filesDir.apply { mkdirs() }
        val out = File(dir, name)
        FileOutputStream(out).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
        // The same bytes through logcat, on a tag of their own. Under the orchestrator the app's data is wiped before
        // every test, so the file above is gone by the time the job pulls it: run 52927926708 reported "privacy-online.png
        // not taken" while this test passed, which is a frame that silently is not there. The pin sheet and the waiting
        // row already come out this way.
        val png = out.readBytes()
        check(png.size > 8 && png[0] == 0x89.toByte() && png[1] == 'P'.code.toByte() && png[2] == 'N'.code.toByte() && png[3] == 'G'.code.toByte()) {
            "$name is not a PNG (${png.size} bytes)"
        }
        // And where the job can pull it as a file: the Pictures collection survives the wipe the app's own directory does
        // not, so this frame stops depending on a logcat buffer that can lose a chunk under load.
        publishToPictures(name.removeSuffix(".png"), png)
        val b64 = android.util.Base64.encodeToString(png, android.util.Base64.NO_WRAP)
        val chunk = 3000
        val parts = (b64.length + chunk - 1) / chunk
        android.util.Log.i("kokogram-shot-privacy", "b64 begin $parts ${png.size}")
        for (i in 0 until parts) {
            android.util.Log.i("kokogram-shot-privacy", "b64 $i/$parts " + b64.substring(i * chunk, minOf(b64.length, (i + 1) * chunk)))
        }
        android.util.Log.i("kokogram-shot-privacy", "b64 end")
    }

    @Test
    fun theSwitchesShowWhatTheAccountHas() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val app = ctx.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val name = "pv" + System.currentTimeMillis().toString().takeLast(7)

        val m = Model(app)
        m.signIn(server, name, "password123", register = true)
        waitFor("sign-up to finish") { m.loggedIn && !m.busy }
        m.confirmPhrase()
        // The account says: presence on, receipts on, typing off.
        runBlocking { m.core.settingsSet(true, true, false) }

        // The ask is made here, on the test thread, rather than left to the sheet's LaunchedEffect: a Compose test drives
        // composition with its own clock, and an effect that suspends on a native call does not reliably run under it.
        // The app's own path is the same call; what this frame proves is that the card draws the account's answer.
        runBlocking { m.loadPrivacy() }
        rule.setContent { AppearanceSheet(m) }
        rule.waitForIdle()
        Thread.sleep(1500)
        shoot("privacy-online.png")

        // What the store holds, in the app's own words. The offline half is supposed to restore this in a new process,
        // and neither frame can say whether it was ever written: run 52770026230 kept the app installed and still had
        // no session to restore, so the next run has to answer "saved, then lost" or "never saved".
        val saved = app.store.load()
        File(ctx.filesDir, "session-check.txt").writeText(
            "online saved: " + (saved?.let { "server=${it.first} user=${it.second} token=${it.third.length} chars" } ?: "none") +
                " reread=" + (if (app.store.load() != null) "present" else "none") + "\n",
        )

        // The frame is the evidence, but the state is asserted too so a blank card cannot pass as a drawn one.
        rule.onNodeWithText("Send typing indicators").assertIsDisplayed()
        rule.onNodeWithText("could not ask the server", substring = true).assertDoesNotExist()
        if (!m.privacyKnown || m.privacyError != null || m.privacy.typing) {
            throw AssertionError("the switches did not show the account's own values: known=${m.privacyKnown} error=${m.privacyError} typing=${m.privacy.typing}")
        }
        // The session is already saved by the app's own sign-in path (Model.finishSignIn), which is what the offline half
        // restores in its own process. Saving it again here with a token that may be null would overwrite a good one.
    }
}
