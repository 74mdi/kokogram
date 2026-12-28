package app.kokogram

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOn
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import java.io.File
import kotlinx.coroutines.runBlocking

/**
 * The pin switch on the app's own options sheet, driven as a person drives it.
 *
 * This is the cell that could not be proved on the screen before. Opening the sheet worked, but the switch never came
 * back selected, and the two probes that would have said why both failed: hosting `KokogramApp` a second time in one
 * process gives no composition at all. The emulator now runs one process per test (AndroidX Test Orchestrator), so this
 * class gets a composition of its own, and the question can be answered on the screen rather than through the core.
 *
 * It keeps `CoreDeviceTest.pinningAChatIsKeptByTheServer` beside it on purpose: that one proves the flag and that the
 * server keeps it, this one proves the control. A chat with another person is used rather than the note to self,
 * because whether the note to self can be pinned at all is a separate question and this test should not depend on it.
 */
@RunWith(AndroidJUnit4::class)
class PinScreenTest {
    // createAndroidComposeRule over a real ComponentActivity, not createComposeRule: the latter mis-maps the
    // coordinates of a tap aimed at a control inside a bottom-anchored sheet, so the tap lands somewhere else - on the
    // scrim on the JVM and on the chat behind the sheet on a device. docs/decisions.md has the evidence.
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private fun waitForText(text: String, timeout: Long = 30_000) {
        rule.waitUntil(timeout) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    /**
     * Writes a line to a file the emulator job dumps after the run. A device's stdout does not reach the report, so a
     * probe on a device has to leave its numbers somewhere the job can read without the test failing.
     */
    private fun probe(line: String) {
        // The test app's own files directory, not the app's: the orchestrator clears the app's data between tests, so a
        // line written by an earlier test is gone before the job reads it. The test package is not cleared.
        val f = File(InstrumentationRegistry.getInstrumentation().context.filesDir, "probe.txt")
        // The test package's files directory does not exist until something creates it.
        f.parentFile?.mkdirs()
        f.appendText("PROBE $line\n")
    }

    /** Every piece of text on the screen, for a failure message that says what the app was actually showing. */
    private fun screenText(): String =
        rule.onAllNodes(SemanticsMatcher("anything") { true }).fetchSemanticsNodes()
            .flatMap { node -> node.config.getOrNull(SemanticsProperties.Text)?.map { it.text }.orEmpty() }
            .joinToString(" | ")
            .take(400)

    /**
     * The same switch, driven through its own click action rather than through an injected touch.
     *
     * A tap on this switch does not arrive on the emulator (see the test below and docs/decisions.md) while it arrives on
     * the JVM, so this asks the question the device can answer: does the control's action reach the model and the core.
     * It is weaker evidence than a tap - it does not prove a finger lands on the control - and the features table says so.
     */
    @Test
    fun thePinSwitchActionReachesTheCore() {
        val model = openChatWithThePeerAndItsSheet()
        val chat = model.chatId ?: throw AssertionError("the conversation never opened; the screen said: ${screenText()}")

        // Probe, not a cell: two questions in one run. Does the switch's own click action reach the model, and does the
        // model's flag call reach the core at all in this harness. The second one separates "the control is not wired"
        // from "the model cannot talk to the core here".
        rule.onNodeWithContentDescription("pinned").performSemanticsAction(SemanticsActions.OnClick)
        val byAction = runCatching {
            rule.waitUntil(10_000) { model.core.state()?.chats?.firstOrNull { it.id == chat }?.pinned == true }
        }.isSuccess
        val afterAction = model.core.state()?.chats?.firstOrNull { it.id == chat }
        probe("by action: reached=$byAction pinned=${afterAction?.pinned} error=${model.error}")

        rule.runOnIdle { model.setFlag(chat, pinned = true) }
        val byModel = runCatching {
            rule.waitUntil(20_000) { model.core.state()?.chats?.firstOrNull { it.id == chat }?.pinned == true }
        }.isSuccess
        val afterModel = model.core.state()?.chats?.firstOrNull { it.id == chat }
        probe("by model: reached=$byModel pinned=${afterModel?.pinned} error=${model.error}")
        probe("screen: ${screenText()}")
    }

    /** Signs up, opens a conversation with a fresh account on the other side, and opens its options sheet. */
    private fun openChatWithThePeerAndItsSheet(): Model {
        val instr = InstrumentationRegistry.getInstrumentation()
        val app = instr.targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "pin$stamp"
        val peer = "pinp$stamp"
        val dir = File(instr.targetContext.filesDir, "pin-screen-peer").apply { deleteRecursively(); mkdirs() }
        val peerCore = KokogramCore.open(dir.path, false)
        runBlocking { peerCore.signIn(server, peer, "password123", true, "emulator-peer") }

        val model = Model(app)
        rule.setContent { KokogramApp(model) }
        waitForText("kokogram", 20_000)
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(me)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()
        waitForText("save your recovery phrase", 30_000)
        rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
        rule.onNodeWithText("continue").performClick()
        waitForText("notes to self", 30_000)
        rule.runOnIdle { model.startChat(peer) }
        rule.waitUntil(30_000) {
            rule.onAllNodesWithContentDescription("safety numbers and chat options").fetchSemanticsNodes().isNotEmpty()
        }
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty() }
        return model
    }

    // Expected failure. The switch itself is fine - SheetPixelsTest and SheetUiTest both take the tap on the JVM with a
    // real screen and native graphics, and the pill is drawn inside its reported bounds - but on a device the tap still
    // changes nothing, with the keyboard closed and a real ComponentActivity hosting it. docs/decisions.md records what
    // is ruled out. Named so it cannot be read as a pass; docs/features.md keeps the cell open.
    @org.junit.Ignore("open: a tap on a switch in the options sheet does not reach it on a device - docs/decisions.md")
    @Test
    fun pinningAChatFromTheOptionsSheet() {
        val instr = InstrumentationRegistry.getInstrumentation()
        val app = instr.targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "pin$stamp"
        val peer = "pinp$stamp"

        // The person on the other side, made with the core: a conversation with someone else is what a person pins,
        // and the note to self would answer a different question.
        val dir = File(instr.targetContext.filesDir, "pin-screen-peer").apply { deleteRecursively(); mkdirs() }
        val peerCore = KokogramCore.open(dir.path, false)
        runBlocking { peerCore.signIn(server, peer, "password123", true, "emulator-peer") }

        val model = Model(app)
        rule.setContent { KokogramApp(model) }

        waitForText("kokogram", 20_000)
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(me)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()
        waitForText("save your recovery phrase", 30_000)
        rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
        rule.onNodeWithText("continue").performClick()
        waitForText("notes to self", 30_000)

        // The conversation is opened the way the app opens one: the new-chat sheet's row calls exactly this. The search
        // sheet is a cell of its own; this test is about the switch.
        rule.runOnIdle { model.startChat(peer) }
        rule.waitUntil(30_000) {
            rule.onAllNodesWithContentDescription("safety numbers and chat options").fetchSemanticsNodes().isNotEmpty()
        }
        val chat = model.chatId ?: throw AssertionError("the conversation with $peer never opened; the screen said: ${screenText()}")

        // The keyboard goes away before the sheet opens. Opening a chat focuses the composer, and a sheet drawn under
        // a raised keyboard has its lower rows behind the keyboard window: the row reports itself displayed, the tap
        // goes to the keyboard, and nothing happens - which is exactly what two runs showed on this emulator.
        androidx.test.espresso.Espresso.closeSoftKeyboard()
        rule.waitForIdle()

        // The switch itself, from the header's shield. Scrolled into view first: the sheet's body scrolls, and a tap
        // aimed at a row that is out of view lands nowhere.
        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("pinned").performScrollTo().assertIsDisplayed().performClick()

        // The switch has to read selected, which is the thing no run could see before this one.
        val flipped = runCatching {
            rule.waitUntil(20_000) {
                rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
                    .any { it.config.getOrNull(SemanticsProperties.ToggleableState) == androidx.compose.ui.state.ToggleableState.On }
            }
        }.isSuccess
        if (!flipped) {
            val flags = model.core.state()?.chats?.firstOrNull { it.id == chat }
            fail(
                "the pinned switch was tapped and never read selected. The core says pinned=${flags?.pinned} " +
                    "muted=${flags?.muted} archived=${flags?.archived}; the app's error is ${model.error}; " +
                    "the screen said: ${screenText()}",
            )
        }

        // And the core agrees, which is the half the switch cannot fake on its own.
        assertTrue(
            "the core's chat state says pinned after the switch was tapped",
            model.core.state()?.chats?.firstOrNull { it.id == chat }?.pinned == true,
        )

        // Reopening the sheet draws it again from the state, so the selection is the state's and not a leftover of the tap.
        rule.onNodeWithContentDescription("close").performClick()
        rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isEmpty() }
        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("pinned").assertIsOn()

        peerCore.close()
    }
}
