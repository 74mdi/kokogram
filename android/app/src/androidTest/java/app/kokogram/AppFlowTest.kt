package app.kokogram

import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * The app's own screens on a device, against the real server this job starts: sign up, get past the recovery gate,
 * open the note to self, type a message and send it, then look for the message on the screen.
 *
 * Everything else the Android client claims rests on the core being right (CoreDeviceTest) or on a Robolectric
 * render. Neither is this: it is the screen a person touches, driven through the composition the app itself built,
 * so a sign-in screen that cannot sign in or a composer that never sends is caught here.
 *
 * What it does not prove: that a phone's keyboard behaves (that is MentionImeTest), how anything looks, or that a
 * message from another person arrives on the screen - that one is still the core's test.
 */
@RunWith(AndroidJUnit4::class)
class AppFlowTest {
    // The activity is launched by hand rather than by the rule: a launch that dies then says why in its own
    // exception, instead of surfacing as "no compose hierarchies found in the app".
    @get:Rule
    val rule = createEmptyComposeRule()

    private lateinit var scenario: ActivityScenario<MainActivity>

    @Before
    fun launch() {
        scenario = ActivityScenario.launch(MainActivity::class.java)
    }

    /** The app writes the last crash it caught here, so a launch that dies says why instead of only "no compose". */
    private fun lastCrash(): String? =
        File(InstrumentationRegistry.getInstrumentation().targetContext.filesDir, "last-crash.txt")
            .takeIf { it.exists() }?.readText()?.take(2000)

    private fun waitForText(text: String, timeout: Long = 30_000) {
        rule.waitUntil(timeout) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    @Test
    fun signingUpAndSendingAMessageOnTheScreen() {
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val name = "ui" + System.currentTimeMillis().toString().takeLast(7)

        try {
            // The app's own first screen, before anything is touched.
            waitForText("kokogram", 20_000)
            rule.onNodeWithContentDescription("server").performTextReplacement(server)
            rule.onNodeWithContentDescription("username").performTextReplacement(name)
            rule.onNodeWithContentDescription("password").performTextReplacement("password123")
            rule.onNodeWithText("register").performClick()

            // A new account sees the recovery phrase before anything else, and nothing opens until it says so.
            waitForText("save your recovery phrase")
            rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
            rule.onNodeWithText("continue").performClick()

            // The note to self is the only chat a fresh account has.
            waitForText("notes to self")
            rule.onNodeWithText("notes to self").performClick()

            val text = "hello from the screen"
            rule.onNode(hasSetTextAction()).performTextInput(text)
            rule.onNodeWithContentDescription("send").performClick()
            waitForText(text, 20_000)
        } catch (e: Throwable) {
            val crash = lastCrash()
            val state = runCatching { scenario.state.name }.getOrElse { "unknown" }
            val views = runCatching {
                var n = -1
                scenario.onActivity { a -> n = (a.window.decorView as android.view.ViewGroup).childCount }
                n
            }.getOrElse { -1 }
            fail(
                "the app never reached the step above (activity ${state}, ${views} view(s) in its window)" +
                    (if (crash == null) ": ${e.message}" else "; its last crash was:\n$crash")
            )
        } finally {
            scenario.close()
        }
    }
}
