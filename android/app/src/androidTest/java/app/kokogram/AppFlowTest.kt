package app.kokogram

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.darkColorScheme
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramTheme
import app.kokogram.design.ShapeName
import app.kokogram.design.ThemeName
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The app's own screens, on a device, against the real server this job starts: sign up, get past the recovery gate,
 * open the note to self, type a message, send it, and look for the message on the screen.
 *
 * The screens are the app's own composables (`Root`, which is what `MainActivity` puts in its window) and the model
 * is the app's own `Model` over the app's own core, so this is the real flow. What it does not do is go through the
 * activity itself: launching `MainActivity` from here left the activity STARTED with the notification permission
 * dialog in front of it and no composition the test could see, and driving the composables is the part that says
 * whether a person can sign up and send. `docs/decisions.md` records that.
 *
 * What it does not prove: that a phone's keyboard behaves (that is MentionImeTest), how anything looks, or that a
 * message from another person arrives on the screen (that one is CoreDeviceTest's second case).
 *
 * Delete goes through the five second hold the app has: the item is chosen, the strip with "undo" has to appear - which
 * is what says the choice reached the hold at all - and then the row has to become the tombstone.
 */
@RunWith(AndroidJUnit4::class)
class AppFlowTest {
    @get:Rule
    val rule = createComposeRule()

    private fun waitForText(text: String, timeout: Long = 30_000) {
        rule.waitUntil(timeout) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    @Test
    fun signingUpAndSendingAMessageOnTheScreen() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val name = "ui" + System.currentTimeMillis().toString().takeLast(7)
        val model = Model(app)
        rule.setContent {
            MaterialTheme(colorScheme = darkColorScheme(primary = Color(0xFF7C8CFF), background = Color(0xFF111214))) {
                KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                    Surface(Modifier.fillMaxSize().systemBarsPadding().imePadding(), color = Kokogram.colors.bg) {
                        Root(model)
                    }
                }
            }
        }

        waitForText("kokogram", 20_000)
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(name)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()

        // A new account sees its recovery phrase before anything else, and nothing opens until it says so.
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

        // The message actions are behind a long press: edit rewrites it, and the list says it was edited.
        val edited = "hello again from the screen"
        rule.onNodeWithText(text, substring = true).performTouchInput { longClick() }
        rule.onNodeWithText("edit").performClick()
        // The composer takes the message being edited from an effect that runs after the click; typing before it
        // lands means it overwrites what was typed. Wait until the field holds the message, then replace it.
        rule.waitUntil(20_000) {
            rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes()
                .any { it.config.getOrNull(SemanticsProperties.EditableText)?.text?.contains(text) == true }
        }
        rule.onNode(hasSetTextAction()).performTextReplacement(edited)
        rule.waitUntil(20_000) {
            rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes()
                .any { it.config.getOrNull(SemanticsProperties.EditableText)?.text == edited }
        }
        rule.onNodeWithContentDescription("save").performClick()
        // Substring: the row carries "edited" after the words, in the same text.
        rule.waitUntil(20_000) { rule.onAllNodesWithText(edited, substring = true).fetchSemanticsNodes().isNotEmpty() }

        // Replying from the same menu: the answer carries a quote of the message it answers, so the words of the
        // original appear twice - in its own row and inside the reply.
        val before = rule.onAllNodesWithText(edited, substring = true).fetchSemanticsNodes().size
        val reply = "answering my own message"
        rule.onNodeWithText(edited, substring = true).performTouchInput { longClick() }
        rule.onNodeWithText("reply").performClick()
        rule.onNode(hasSetTextAction()).performTextInput(reply)
        rule.onNodeWithContentDescription("send").performClick()
        waitForText(reply, 20_000)
        rule.waitUntil(20_000) {
            rule.onAllNodesWithText(edited, substring = true).fetchSemanticsNodes().size > before
        }

        // Deleting holds for five seconds with an undo beside it. The strip is the proof the choice reached the hold;
        // without it the tombstone wait below would say nothing about where the delete stopped.
        rule.onNodeWithText(reply, substring = true).performTouchInput { longClick() }
        rule.onNodeWithText("delete").performClick()
        val held = runCatching {
            rule.waitUntil(5_000) { rule.onAllNodesWithText("undo").fetchSemanticsNodes().isNotEmpty() }
        }.isSuccess
        if (!held) fail("the delete item did not reach the hold: no undo strip appeared")
        // Five seconds of wall clock, then the core deletes and the row becomes the tombstone.
        waitForText("message deleted", 30_000)

        // The chat options are behind the shield in the header. Pinning goes to the core and comes back in the
        // state, so the list row carries the pin marker afterwards - that round trip is the point of the check.
        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.onNodeWithContentDescription("pinned").performClick()
        rule.onNodeWithContentDescription("pinned").assertIsSelected()
        rule.onNodeWithContentDescription("dismiss").performClick()
        rule.onNodeWithContentDescription("back to chats").performClick()
        rule.waitUntil(20_000) {
            rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty()
        }
    }
}
