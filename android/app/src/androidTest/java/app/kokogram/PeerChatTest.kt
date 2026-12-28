package app.kokogram

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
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
 * A chat with another person, on the app's own screens: the safety numbers the shield shows, and pinning.
 *
 * It is a class of its own because two compose rules in one class share the process's compose environment and the second
 * composition never came up - the test beside it had just driven the same screens, so the app was not what failed.
 * `docs/decisions.md` records that.
 *
 * The other person is a real account on the same server, made by a core of its own, because the app has no way to invent
 * one and the point of the check is what the app says about a person who is actually there. Each core gets its own
 * directory so neither test shares a session with the other.
 */
@RunWith(AndroidJUnit4::class)
class PeerChatTest {
    @get:Rule
    val rule = createComposeRule()

    private fun waitForText(text: String, timeout: Long = 30_000) {
        rule.waitUntil(timeout) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    /** Every piece of text on the screen, for a failure message that says what the app was actually showing. */
    private fun screenText(): String =
        rule.onAllNodes(SemanticsMatcher("anything") { true }).fetchSemanticsNodes()
            .flatMap { node -> node.config.getOrNull(SemanticsProperties.Text)?.map { it.text }.orEmpty() }
            .joinToString(" | ")
            .take(400)

    private fun signUp(server: String, name: String) {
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

    @Test
    fun aChatWithAnotherPersonShowsItsSafetyNumbersAndPins() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "ui$stamp"
        val peer = "up$stamp"
        val peerCore = KokogramCore.open(File(app.cacheDir, "peer-chat-peer").apply { deleteRecursively(); mkdirs() }.path, false)
        val mine = KokogramCore.open(File(app.cacheDir, "peer-chat-mine").apply { deleteRecursively(); mkdirs() }.path, false)
        try {
            runBlocking { peerCore.signIn(server, peer, "password123", true, "emulator-peer") }
            val model = Model(app, mine)
            rule.setContent { KokogramApp(model) }
            signUp(server, me)

            // The new chat sheet searches the server for them and opens the chat when their row is chosen.
            rule.onNodeWithContentDescription("new chat").performClick()
            rule.onNodeWithContentDescription("find a username").performTextReplacement(peer)
            try {
                rule.waitUntil(20_000) { rule.onAllNodesWithText(peer).fetchSemanticsNodes().isNotEmpty() }
            } catch (e: Throwable) {
                fail("the new chat sheet did not find $peer; the screen said: ${screenText()}")
            }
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
