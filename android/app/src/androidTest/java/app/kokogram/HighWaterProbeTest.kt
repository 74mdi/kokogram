package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.createAndroidComposeRule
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
 * PROBE, branch only. How many blocking threads does ordinary use actually hold?
 *
 * The phone stalled once with three settings calls in flight against a pool of four, which should not have been possible.
 * The core now keeps a high-water mark of calls on blocking threads and writes it to <data dir>/blocking-high-water. This
 * does what a person does - sign in, open a conversation, send a message, receive one, flip a flag - and then reports the
 * mark. It always fails, because the number is the answer and a passing test would carry no number off this emulator.
 */
@RunWith(AndroidJUnit4::class)
class HighWaterProbeTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private fun waitForText(text: String, timeout: Long = 30_000) {
        rule.waitUntil(timeout) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun screenText(): String =
        rule.onAllNodes(SemanticsMatcher("anything") { true }).fetchSemanticsNodes()
            .flatMap { node -> node.config.getOrNull(SemanticsProperties.Text)?.map { it.text }.orEmpty() }
            .joinToString(" | ")
            .take(300)

    @Test
    fun howManyBlockingThreadsOrdinaryUseHolds() {
        val instr = InstrumentationRegistry.getInstrumentation()
        val app = instr.targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "hw$stamp"
        val peer = "hwp$stamp"
        val dir = File(instr.targetContext.filesDir, "high-water-peer-$stamp").apply { deleteRecursively(); mkdirs() }
        val peerCore = KokogramCore.open(dir.path, false)
        runBlocking { peerCore.signIn(server, peer, "password123", true, "emulator-peer") }

        val model = Model(app)
        rule.setContent { KokogramApp(model) }
        rule.runOnUiThread { rule.activity.window.decorView.requestFocus() }
        rule.waitUntil(15_000) { rule.activity.window.decorView.hasWindowFocus() }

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
        try {
            rule.waitUntil(30_000) {
                rule.onAllNodesWithContentDescription("safety numbers and chat options").fetchSemanticsNodes().isNotEmpty()
            }
        } catch (e: Throwable) {
            fail("the conversation with $peer never opened: chatId=${model.chatId} online=${model.online} error=${model.error}; the screen said: ${screenText()}")
        }
        val chat = model.chatId ?: throw AssertionError("no chat id; the screen said: ${screenText()}")

        // Ordinary work, in the order a person does it: send something, receive something, then flip a flag.
        rule.runOnIdle { model.send("high water") }
        rule.waitUntil(30_000) { rule.onAllNodesWithText("high water", substring = true).fetchSemanticsNodes().isNotEmpty() }
        val peerChat = runBlocking { peerCore.openChat(me) }
        runBlocking { peerCore.send(peerChat, "and back", null) }
        rule.waitUntil(30_000) { rule.onAllNodesWithText("and back", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.runOnIdle { model.setFlag(chat, pinned = true) }
        rule.waitUntil(20_000) {
            model.core.state()?.chats?.firstOrNull { it.id == chat }?.pinned == true
        }

        // An absent file means no blocking thread was ever held, which is a number too - zero. A probe that opened it
        // unconditionally would report a missing file as an error instead of as the answer.
        val file = File(File(instr.targetContext.filesDir, "kokogram"), "blocking-high-water")
        val mark = if (file.exists()) file.readText().trim().toIntOrNull() ?: -1 else 0
        peerCore.close()
        val reading = if (mark < 0) {
            "the file says something that is not a number: ${file.readText().take(40)}"
        } else if (mark < 4) {
            "under the old pool size of four: ordinary use never came near it, so the old starvation was something else"
        } else {
            "at or over the old pool size of four: this is the mechanism, ordinary use fills the pool by itself"
        }
        throw AssertionError(
            "HIGH WATER: $mark ($reading) - file=${file.path} exists=${file.exists()}, in a session that signed in, " +
                "sent, received and pinned",
        )
    }
}
