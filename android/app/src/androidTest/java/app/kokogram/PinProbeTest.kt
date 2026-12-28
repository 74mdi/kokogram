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
        val before = node.config.getOrNull(SemanticsProperties.ToggleableState)
        val sheetOpenBefore = model.chatSheetOpen

        rule.onNodeWithContentDescription("pinned").performClick()
        rule.waitForIdle()
        val rightAfter = rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
            .firstOrNull()?.config?.getOrNull(SemanticsProperties.ToggleableState)
        val sheetOpenAfter = model.chatSheetOpen

        val flipped = runCatching {
            rule.waitUntil(10_000) {
                rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
                    .any { it.config.getOrNull(SemanticsProperties.ToggleableState) == androidx.compose.ui.state.ToggleableState.On }
            }
        }.isSuccess
        val flags = model.core.state()?.chats?.firstOrNull { it.id == chat }

        // A second dispatch, this time through the semantics action directly rather than performClick, which is the same
        // thing performClick does - but if this one lands and the first did not, the first was not a click at all.
        if (!flipped) {
            rule.onNodeWithContentDescription("pinned").performSemanticsAction(SemanticsActions.OnClick)
            rule.waitForIdle()
        }
        val secondLanded = runCatching {
            rule.waitUntil(10_000) {
                rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes()
                    .any { it.config.getOrNull(SemanticsProperties.ToggleableState) == androidx.compose.ui.state.ToggleableState.On }
            }
        }.isSuccess
        val flagsAfterSecond = model.core.state()?.chats?.firstOrNull { it.id == chat }

        throw AssertionError(
            "PROBE RESULT: disabled=$disabled hasOnClick=$hasOnClick before=$before afterClick=$rightAfter " +
                "sheetOpenBefore=$sheetOpenBefore sheetOpenAfter=$sheetOpenAfter " +
                "flippedAfterWait=$flipped coreAfterFirst=${flags?.pinned} error=${model.error} " +
                "secondLanded=$secondLanded coreAfterSecond=${flagsAfterSecond?.pinned} " +
                "chat=$chat screen=${screenText()}",
        )
    }
}
