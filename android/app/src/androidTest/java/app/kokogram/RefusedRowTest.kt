package app.kokogram

import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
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

/**
 * A message the server actually refused, on a real emulator.
 *
 * Every other scene here builds the state it photographs. This one does not: the other account signs in on a device, blocks
 * this one, and the send comes back "forbidden" from the server. Nobody seeded a refusal and no switch threw one - blocking
 * someone is something a person does, and the composer stays open afterwards, which is the path this frame is of.
 *
 * The words on the screen are the core's mapping of the server's code, not the app's own string, and the assertion is on the
 * whole sentence rather than on "not sent": the row says "not sent" for every refusal, so a run that checked only that would
 * pass whatever the reason had been.
 */
@RunWith(AndroidJUnit4::class)
class RefusedRowTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun aRefusedSendShowsTheCoresSentenceAndTheRowSaysItWasNotSent() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "rf$stamp"
        val other = "rb$stamp"
        val model = Model(app)
        rule.setContent { KokogramApp(model) }

        rule.waitForText("kokogram", 20_000)
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(me)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()
        rule.waitForText("save your recovery phrase")
        rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
        rule.onNodeWithText("continue").performClick()
        rule.waitForText("notes to self")

        // The other account on a device of its own, so the queue has somewhere to send this message and the server is the
        // thing that refuses it. A peer with no device would be held by the queue and the server would never be asked.
        registerOnly(server, other)
        val alice = KokogramCore.open(null, false)
        runBlocking { alice.signIn(server, other, "password123", false, "second") }

        model.startChat(other)
        try {
            rule.waitUntil(20_000) { model.chatId != null }
        } catch (e: Throwable) {
            // The wait on its own said only "condition still not satisfied": opening a chat can fail with a sentence of its
            // own, and that sentence is the thing worth knowing when it does.
            throw AssertionError("opening a chat with $other never gave a chat id; the model held \"${model.error}\"", e)
        }
        rule.waitUntil(20_000) { rule.onAllNodesWithText(other).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(other)[0].performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().isNotEmpty() }

        // The block lands here, with the chat already open, because that is the path a person takes: the conversation
        // exists, the other person blocks them, and they send into it. Blocking first and then opening the chat is a
        // different sequence, and one the server refuses at the door.
        runBlocking { alice.`block`(me) }

        val text = "refused on purpose $stamp"
        rule.onNode(hasSetTextAction()).performTextInput(text)
        rule.waitForIdle()
        rule.onNodeWithContentDescription("send").performClick()

        // The sentence a refused send produces, whole. It is the server's own, and that is the point: the refusal happens
        // while the queue is fetching the peer's devices, before any envelope is sent, so the message that reaches the row
        // is the server's own sentence for a block rather than the core's mapping of a refused send. The core passes it
        // through because it is written for a person; a database string on the same path would not be (see `prep_sentence`).
        // Asserting "not sent" alone would pass whatever the reason had been.
        rule.waitForText("you cannot message this person", 90_000)
        // The whole sentence, not "not sent": `waitForText` matches a node's text exactly, and the row reads the full line. A
        // wait on the short form passed its own check and failed here, which is the same shape as a prefix assertion.
        rule.waitForText("not sent, tap to try again", 30_000)
        assertTrue(
            "the refused row has to be a failure, not a wait",
            rule.onAllNodesWithText("waiting").fetchSemanticsNodes().isEmpty(),
        )
        // One frame, because there is one state: the sentence and the row are on the same screen, and two pictures of it
        // arrived as the same bytes - a second frame that shows no change cannot show that anything happened. The picture is
        // taken with both facts asserted above, and after the screen has settled, so the notice is painted when it is read.
        rule.waitForIdle()
        // The notice the sentence is drawn in was in the semantics tree at the assertion and is not in the frame. Two things
        // could explain that, and the model's own field at the moment of the capture tells them apart: a null here means the
        // notice was cleared before the picture, a sentence here means it is drawn somewhere the capture cannot reach.
        // Log, not println: an instrumentation run's stdout does not reach the job's log, which is the same reason the
        // pictures travel by logcat. A diagnostic that only exists on the machine that ran the test is not a diagnostic.
        android.util.Log.i("kokogram-refusal", "error-at-capture=${model.error}")
        rule.shot("refused-send-$stamp", "kokogram-shot-refused")
        android.util.Log.i("kokogram-refusal", "error-after-capture=${model.error}")
        alice.close()
    }
}
