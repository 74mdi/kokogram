package app.kokogram

import android.graphics.Bitmap
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.io.FileOutputStream
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The same card with the server gone: the switches must not be drawn as the account's, and the card must say it could not
 * ask and offer a way to try again. Runs after the online test has left a session on this device, in its own process, with
 * the host's server stopped by the job script.
 */
@RunWith(AndroidJUnit4::class)
class PrivacyOfflineDeviceTest {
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
        FileOutputStream(File(dir, name)).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun theSwitchesSayTheyCouldNotAsk() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val app = ctx.applicationContext as App
        val m = Model(app)
        waitFor("the session to come back") { m.loggedIn }

        rule.setContent { AppearanceSheet(m) }
        // Same as the online half: the ask runs in a LaunchedEffect, so the test rule has to drive the clock for it to run.
        rule.waitUntil(40_000) { m.privacyError != null || m.privacyKnown }
        rule.waitForIdle()
        Thread.sleep(1500)
        shoot("privacy-offline.png")

        rule.onNodeWithText("could not ask the server which settings this account has", substring = true).assertIsDisplayed()
        rule.onNodeWithText("try again").assertIsDisplayed()
    }
}
