package app.kokogram

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import java.io.File
import kotlinx.coroutines.runBlocking

/**
 * The new-device notice on a phone, on the path that has no sign-in in it: an app that already holds a session.
 *
 * The JVM tests cover the rule, and a Robolectric test covers the drawing, but both start from state a test wrote. The
 * question here is the one a person meets after an update or a reinstall: the app opens with a stored session, the
 * account turns out to have another device, and the line has to appear on the chat list - once, and dismissible. The
 * second device is a real one: another core, another device name, the same account, against the server this job starts.
 *
 * What it does not prove: that the notice is right for a person whose other device is actually gone, only that the
 * account having one is enough to say it.
 */
@RunWith(AndroidJUnit4::class)
class DeviceNoticeDeviceTest {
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

    @Test
    fun aRestoredSessionOnADeviceWithAnotherOneSaysOnce() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val app = ctx.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val name = "dn" + System.currentTimeMillis().toString().takeLast(7)

        // This device signs up: one device on the account, so there is nothing to be told.
        val first = Model(app)
        first.signIn(server, name, "password123", register = true)
        waitFor("sign-up to finish") { first.loggedIn && !first.busy }
        first.confirmPhrase()
        waitFor("the first device to settle", 10_000) { first.notice == null }

        // A second device on the same account, through a core of its own.
        val dir = File(ctx.filesDir, "device-notice-second").apply { deleteRecursively(); mkdirs() }
        val second = KokogramCore.open(dir.path, false)
        runBlocking { second.signIn(server, name, "password123", false, "second device") }
        second.close()

        // A fresh launch over the stored session - no sign-in - is where a person meets this.
        val restored = Model(app)
        waitFor("the restored session to say it once") { restored.notice == OTHER_DEVICE_NOTICE }

        // A restored session on a device that has already saved its recovery phrase is the state a person is in after an
        // update; the phrase screen is a different question and its own test.
        if (restored.phrasePending) restored.confirmPhrase()
        rule.setContent { KokogramApp(restored) }
        rule.onNodeWithText(OTHER_DEVICE_NOTICE).assertIsDisplayed()
        rule.onNodeWithContentDescription("dismiss").performClick()
        assertNull("dismissing the notice must dismiss it", restored.notice)

        // And once means once: another launch says nothing, because the mark is kept on this device for this account.
        val again = Model(app)
        Thread.sleep(3000)
        assertNull("the second launch must not say it again", again.notice)
        assertEquals(true, app.prefs.toldAboutOtherDevices(name))
    }
}
