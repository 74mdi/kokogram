package app.kokogram

import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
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
 * The typing line, driven by the other account rather than seeded.
 *
 * `docs/features.md` called this "compile" on Android because nothing had ever driven it: the code sends a typing frame
 * from the composer (`Chat.kt`, the text field's change handler) and draws the line (`Chat.kt`, `Typing`). This test is the
 * missing half - a second core signs in on a device of its own, says it is typing in this chat, and the screen has to show
 * the line and then lose it by itself, because the server never says "stopped".
 *
 * Two frames, because the claim has two halves: the line is there, and the line goes.
 */
@RunWith(AndroidJUnit4::class)
class TypingRowTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun theOtherPersonsTypingShowsAndThenClearsItself() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "ty$stamp"
        val other = "tx$stamp"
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

        // The other person on a device of their own, in a chat with this account.
        registerOnly(server, other)
        val alice = KokogramCore.open(null, false)
        val aliceChat = runBlocking {
            alice.signIn(server, other, "password123", false, "second")
            alice.`openChat`(me)
        }

        model.startChat(other)
        rule.waitUntil(20_000) { model.chatId != null }
        rule.waitUntil(20_000) { rule.onAllNodesWithText(other).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(other)[0].performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().isNotEmpty() }

        // They type. Nothing on this phone is touched from here, and the signal is repeated rather than sent once: the core
        // keeps one typing frame per chat every three seconds, the line clears five seconds after the last one, and a single
        // frame that arrived while the connection was still settling would leave this scene waiting on nothing.
        val typed = System.currentTimeMillis() + 30_000
        while (System.currentTimeMillis() < typed &&
            rule.onAllNodesWithText("$other is typing").fetchSemanticsNodes().isEmpty()) {
            runBlocking { alice.`typing`(aliceChat) }
            Thread.sleep(1_000)
        }
        rule.waitForText("$other is typing", 10_000)
        rule.waitForIdle()
        rule.shot("typing-shown-$stamp", "kokogram-shot-typing")

        // And the line goes by itself: the server says "typing" and never "stopped", so the app owns the window. Five
        // seconds is that window, and the wait is generous enough that a slow emulator is not read as a line that stays.
        val deadline = System.currentTimeMillis() + 20_000
        while (System.currentTimeMillis() < deadline &&
            rule.onAllNodesWithText("$other is typing").fetchSemanticsNodes().isNotEmpty()) {
            Thread.sleep(200)
        }
        assertTrue(
            "the typing line has to clear itself; it was still there twenty seconds after the last signal",
            rule.onAllNodesWithText("$other is typing").fetchSemanticsNodes().isEmpty(),
        )
        rule.waitForIdle()
        rule.shot("typing-cleared-$stamp", "kokogram-shot-typing-cleared")
        alice.close()
    }
}
