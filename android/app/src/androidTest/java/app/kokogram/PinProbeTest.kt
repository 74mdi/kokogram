package app.kokogram

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import java.io.File
import kotlinx.coroutines.runBlocking

/**
 * PROBE, on a branch and not on main: the pin switch, tapped under the rule shape every other device test that works
 * uses - `createComposeRule()`, the one `AppFlowTest` drives sign-up, send, edit, reply and delete through.
 *
 * `PinScreenTest` uses `createAndroidComposeRule<ComponentActivity>()` and its tap does not land; the switch's bounds
 * are inside the window (run 52281111391 proved that), focus is taken and waited for, and the same control takes the
 * same tap on the JVM. What is left is the harness, and the one thing that differs between the tests that work and the
 * test that does not is the rule. This asks that question once.
 *
 * It is a probe, so a red run is an answer and not a regression: it lives on a branch so the nightly stays meaningful.
 */
@RunWith(AndroidJUnit4::class)
class PinProbeTest {
    @get:Rule val rule = createComposeRule()

    private fun screenText(): String =
        rule.onAllNodes(SemanticsMatcher("anything") { true }).fetchSemanticsNodes()
            .flatMap { node -> node.config.getOrNull(SemanticsProperties.Text)?.map { it.text }.orEmpty() }
            .joinToString(" | ")
            .take(400)

    @Test
    fun theSwitchTakesATapUnderTheRuleTheOtherDeviceTestsUse() {
        val instr = InstrumentationRegistry.getInstrumentation()
        val app = instr.targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "probe$stamp"
        val peer = "probep$stamp"

        val dir = File(instr.targetContext.filesDir, "pin-probe-peer").apply { deleteRecursively(); mkdirs() }
        val peerCore = KokogramCore.open(dir.path, false)
        runBlocking { peerCore.signIn(server, peer, "password123", true, "emulator-peer") }

        val model = Model(app)
        rule.setContent { KokogramApp(model) }

        rule.waitUntil(20_000) { rule.onAllNodesWithText("kokogram").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(me)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()
        rule.waitUntil(30_000) { rule.onAllNodesWithText("save your recovery phrase").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
        rule.onNodeWithText("continue").performClick()
        rule.waitUntil(30_000) { rule.onAllNodesWithText("notes to self").fetchSemanticsNodes().isNotEmpty() }

        rule.runOnIdle { model.startChat(peer) }
        rule.waitUntil(30_000) {
            rule.onAllNodesWithContentDescription("safety numbers and chat options").fetchSemanticsNodes().isNotEmpty()
        }
        val chat = model.chatId ?: throw AssertionError("the conversation with $peer never opened; the screen said: ${screenText()}")

        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty() }

        val node = rule.onNodeWithContentDescription("pinned").performScrollTo().fetchSemanticsNode()
        val disabled = node.config.getOrNull(SemanticsProperties.Disabled) != null
        val hasOnClick = node.config.getOrNull(SemanticsActions.OnClick) != null

        // The row beside it, built by the same Toggle with the same wiring: if this one lands, the fault is pin's own
        // and not the sheet's, which decides whether the fix is one cell or three.
        rule.onNodeWithContentDescription("muted").performScrollTo().performClick()
        val mutedLanded = runCatching {
            rule.waitUntil(10_000) {
                rule.onAllNodesWithContentDescription("muted").fetchSemanticsNodes()
                    .any { it.config.getOrNull(SemanticsProperties.ToggleableState) == androidx.compose.ui.state.ToggleableState.On }
            }
        }.isSuccess
        val coreMuted = model.core.state()?.chats?.firstOrNull { it.id == chat }?.muted

        rule.onNodeWithContentDescription("pinned").performClick()
        val clicked = runCatching {
            rule.waitUntil(10_000) {
                rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
                    .any { it.config.getOrNull(SemanticsProperties.ToggleableState) == androidx.compose.ui.state.ToggleableState.On }
            }
        }.isSuccess
        val coreAfterClick = model.core.state()?.chats?.firstOrNull { it.id == chat }?.pinned

        // A different model call that also goes over the network, from the same sheet and the same click path: if this
        // one returns and the flags one does not, the hang is inside set_chat_flags. If both hang, it is how the app
        // drives the FFI from a click.
        val blockLanded = runCatching {
            rule.onNodeWithContentDescription("block $peer").performScrollTo().performClick()
            rule.waitUntil(15_000) { model.blocked.contains(peer) }
        }.isSuccess

        // Is the app still alive while the flags call is hanging? Closing the sheet needs the UI thread, so this says
        // whether a thread is blocked or a coroutine is waiting for a completion that never arrives.
        val uiAlive = runCatching {
            rule.onNodeWithContentDescription("close").performClick()
            rule.waitUntil(10_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isEmpty() }
        }.isSuccess

        // The driver question, asked the way a person would notice it: while the flags call is hanging, have the other
        // account send a message and see whether it arrives on this screen. A message arriving means the runtime is
        // driving and the websocket is being polled, so the flags task is being dropped between spawn and poll rather
        // than never scheduled. Nothing arriving means the driver itself is dead.
        val peerChat = runBlocking { peerCore.openChat(me) }
        val arrived = runCatching {
            runBlocking { peerCore.send(peerChat, "are you alive", null) }
            rule.waitUntil(25_000) { rule.onAllNodesWithText("are you alive", substring = true).fetchSemanticsNodes().isNotEmpty() }
        }.isSuccess

        // And the model's own call, with the control out of the way.
        rule.runOnIdle { model.setFlag(chat, pinned = true) }
        val direct = runCatching {
            rule.waitUntil(60_000) {
                rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
                    .any { it.config.getOrNull(SemanticsProperties.ToggleableState) == androidx.compose.ui.state.ToggleableState.On }
            }
        }.isSuccess
        val coreAfterDirect = model.core.state()?.chats?.firstOrNull { it.id == chat }?.pinned
        val nodeAfter = rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
            .firstOrNull()?.config?.getOrNull(SemanticsProperties.ToggleableState)

        throw AssertionError(
            "PROBE RESULT: disabled=$disabled hasOnClick=$hasOnClick " +
                "mutedLanded=$mutedLanded coreMuted=$coreMuted " +
                "pinnedClickedLanded=$clicked corePinnedAfterClick=$coreAfterClick " +
                "directLanded=$direct corePinnedAfterDirect=$coreAfterDirect toggleAfter=$nodeAfter " +
                "error=${model.error} chat=$chat blockLanded=$blockLanded uiAlive=$uiAlive messageArrived=$arrived blocked=${model.blocked} trace=${model.trace}",
        )
    }
}
