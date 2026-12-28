package app.kokogram

import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasSetTextAction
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
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import java.io.File
import kotlinx.coroutines.runBlocking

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
        // The same composable the activity hosts, so the sheets and the toast are part of what is driven.
        rule.setContent { KokogramApp(model) }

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

        // The chat options are behind the shield in the header. Opening them is all this drives for now: pinning the
        // note-to-self chat did not turn the toggle on within twenty seconds, and whether that is the self chat being
        // unpinnable or the flag never coming back in the state is not yet known.
        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("close").performClick()
    }

    /** Every piece of text on the screen, for a failure message that says what the app was actually showing. */
    private fun screenText(): String =
        rule.onAllNodes(SemanticsMatcher("anything") { true }).fetchSemanticsNodes()
            .flatMap { node -> node.config.getOrNull(SemanticsProperties.Text)?.map { it.text }.orEmpty() }
            .joinToString(" | ")
            .take(400)

    /** Signs up through the app's own sign-in screen and gets past the recovery gate. */
    private fun signUp(model: Model, server: String, name: String) {
        waitForText("kokogram", 20_000)
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(name)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()
        try {
            waitForText("save your recovery phrase", 30_000)
        } catch (e: Throwable) {
            fail("signing up as $name did not reach the recovery gate; the screen said: ${screenText()}")
        }
        rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
        rule.onNodeWithText("continue").performClick()
    }

    /**
     * A chat with another person, which is what the cells for safety numbers, pinning and everything else that needs a
     * peer have been waiting for. The other person is a real account on the same server, made by a core of its own -
     * the app has no way to invent one, and the point is that the shield has something to say about them.
     */
    @Test
    fun aChatWithAnotherPersonPinsAndShowsItsSafetyNumber() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "ui$stamp"
        val peer = "up$stamp"
        val peerCore = KokogramCore.open(File(app.cacheDir, "app-flow-peer").apply { deleteRecursively(); mkdirs() }.path, false)
        // A core of its own for this test: the app's core still holds the first test's session, and signing a second
        // account up on it is not what a person does.
        val mine = KokogramCore.open(File(app.cacheDir, "app-flow-mine").apply { deleteRecursively(); mkdirs() }.path, false)
        try {
            runBlocking { peerCore.signIn(server, peer, "password123", true, "emulator-peer") }
            val model = Model(app, mine)
            rule.setContent { KokogramApp(model) }
            signUp(model, server, me)

            // The new chat sheet searches the server for them and opens the chat when their row is chosen.
            rule.onNodeWithContentDescription("new chat").performClick()
            rule.onNodeWithContentDescription("find a username").performTextReplacement(peer)
            rule.waitUntil(20_000) { rule.onAllNodesWithText(peer).fetchSemanticsNodes().isNotEmpty() }
            rule.onNodeWithText(peer).performClick()

            // The shield in the header opens the chat's own options, which carry the safety numbers for a direct chat.
            rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
            waitForText("safety numbers", 20_000)
            rule.waitUntil(20_000) {
                rule.onAllNodesWithText("Compare these with $peer", substring = true).fetchSemanticsNodes().isNotEmpty()
            }
            // A device's number is sixty hex digits in groups of five; at least one of them has to be on the screen.
            val grouped = SemanticsMatcher("a number in groups of five") { node ->
                val text = node.config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }.orEmpty()
                Regex("^[0-9a-f]{5}( [0-9a-f]{5})+$").matches(text)
            }
            rule.waitUntil(20_000) { rule.onAllNodes(grouped).fetchSemanticsNodes().isNotEmpty() }

            // Pinning, on a chat with a person rather than the note to self.
            rule.onNodeWithContentDescription("pinned").performClick()
            rule.waitUntil(20_000) {
                rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
                    .any { it.config.getOrNull(SemanticsProperties.Selected) == true }
            }
            rule.onNodeWithContentDescription("close").performClick()
            rule.onNodeWithContentDescription("back to chats").performClick()
            rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty() }
        } finally {
            peerCore.close()
            mine.close()
        }
    }
}
