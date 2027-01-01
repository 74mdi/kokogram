package app.kokogram

import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.captureToImage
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
import androidx.compose.ui.semantics.Role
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

    /** The sheet's pin switch: the description it carries, and the role the chat list's pin icon does not have. */
    private val theSheetSwitch = SemanticsMatcher("the sheet's pin switch") { node ->
        node.config.getOrNull(SemanticsProperties.ContentDescription)?.any { it == "pinned" } == true &&
            node.config.getOrNull(SemanticsProperties.Role) == Role.Switch
    }

    /** Every piece of text on the screen, for a failure message that says what the app was actually showing. */
    private fun screenText(): String =
        rule.onAllNodes(SemanticsMatcher("anything") { true }).fetchSemanticsNodes()
            .flatMap { node -> node.config.getOrNull(SemanticsProperties.Text)?.map { it.text }.orEmpty() }
            .joinToString(" | ")
            .take(400)

    // This was ignored for a day as a defect with no cause. The cause was the core's blocking pool: with four blocking
    // threads and one worker, three settings calls queued behind a task that never started, so the flags call never
    // returned and no flag ever reached the server - while the switch, the sheet and the model were all fine. The
    // switch tap and the model path were both correct the whole time, which is why every harness test passed while the
    // device did nothing. Three device runs now agree: every call returns, the switch reads On within a quarter second,
    // and the server logs the POST. docs/decisions.md records the reading.
    @Test
    fun pinningAChatFromTheOptionsSheet() {
        val (model, chat, peerCore) = openTheOptionsSheetForAPeer()

        // The switch itself. Scrolled into view first: the sheet's body scrolls, and a tap aimed at a row that is out of
        // view lands nowhere.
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
        // The sheet's switch is picked out by its role: once the chat is pinned the chat list draws its own "pinned"
        // icon, so the description alone matches two nodes and waiting for that description to disappear would wait
        // forever. The list icon has no role, which is what tells them apart.
        rule.onNodeWithContentDescription("close").performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(theSheetSwitch).fetchSemanticsNodes().isEmpty() }
        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(theSheetSwitch).fetchSemanticsNodes().isNotEmpty() }
        rule.onNode(theSheetSwitch).assertIsOn()

        // A picture of the thing working, written where the workflow can pull it: an update that says a switch works on a
        // phone should show the switch. The sheet is its own window, so the last root is the one to take, and a capture
        // that fails must not turn a green test red.
        // The app's own files directory, not the external one: on Android 11+ adb cannot read /sdcard/Android/data, so a
        // picture written there exists and cannot be pulled, which reads as "no picture was taken". A capture that fails
        // writes why, because a swallowed exception here reads exactly like a missing file.
        val shotDir = InstrumentationRegistry.getInstrumentation().targetContext.filesDir
        val shotError = File(shotDir, "pin-sheet-error.txt")
        // Not runCatching: a capture that fails used to be written to pin-sheet-error.txt and swallowed, so the test
        // stayed green while the job reported "no picture was taken" - a capture step that lied by omission, the same
        // shape as the frame step that never produced a file. A missing picture fails the test now, and the reason goes
        // in the file the job pulls.
        try {
            val roots = rule.onAllNodes(androidx.compose.ui.test.isRoot()).fetchSemanticsNodes()
            check(roots.isNotEmpty()) { "no compose root was found to capture" }
            val image = rule.onAllNodes(androidx.compose.ui.test.isRoot())[roots.size - 1]
                .captureToImage().asAndroidBitmap()
            File(shotDir, "pin-sheet.png").outputStream().use { image.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
            shotError.delete()
            val png = File(shotDir, "pin-sheet.png").readBytes()
            android.util.Log.i("kokogram-shot", "wrote pin-sheet.png, ${png.size} bytes, roots=${roots.size}")
            // Nothing can pull that file off the device on Android 11+, but logcat travels with the results, so the picture
            // goes out the same way the result does: bounded base64 lines with an index and a total, reassembled by
            // android/ci/reassemble-shot.py. Chunks stay well under logcat's per-line limit.
            // The file the job can pull, in the collection that survives the orchestrator's wipe.
            publishToPictures("pin-sheet", png)
            val b64 = android.util.Base64.encodeToString(png, android.util.Base64.NO_WRAP)
            val chunk = 3000
            val parts = (b64.length + chunk - 1) / chunk
            android.util.Log.i("kokogram-shot", "b64 begin $parts ${png.size}")
            for (i in 0 until parts) {
                val piece = b64.substring(i * chunk, minOf(b64.length, (i + 1) * chunk))
                android.util.Log.i("kokogram-shot", "b64 $i/$parts $piece")
            }
            android.util.Log.i("kokogram-shot", "b64 end")
            // The file has to be a PNG, not merely present: an empty or truncated file would satisfy "the file exists"
            // and still be a picture nobody can look at.
            check(png.size > 8 && png[0] == 0x89.toByte() && png[1] == 'P'.code.toByte() &&
                png[2] == 'N'.code.toByte() && png[3] == 'G'.code.toByte()) { "pin-sheet.png is not a PNG (${png.size} bytes)" }
        } catch (e: Throwable) {
            shotError.writeText("$e\n\n${e.stackTraceToString().take(2000)}")
            // Logcat too: the device test runner uploads a per-test logcat file with the results, so this survives even
            // when nothing can be pulled off the device.
            android.util.Log.e("kokogram-shot", "the sheet picture failed: $e", e)
            throw AssertionError("the sheet picture was not written: $e", e)
        }

        peerCore.close()
    }

    /**
     * The measurement the tap defect needs: where the switch says it is, against the window it is in.
     *
     * A touch injected at a node's own coordinates does nothing while everything else about the screen works, and the
     * cheapest explanation is a node whose reported rect is somewhere the window is not - behind the navigation bar, or
     * below the bottom of the window. This asserts the opposite and puts every number in the failure message, so a run
     * either kills that explanation or hands over the numbers that prove it. It taps nothing, so it runs in the nightly
     * job rather than waiting to be re-enabled, and it drives no flag, so a defect in the tap cannot make it pass.
     */
    @Test
    fun theSwitchInsideTheSheetSitsInsideTheWindow() {
        val (_, _, peerCore) = openTheOptionsSheetForAPeer()
        val node = rule.onNodeWithContentDescription("pinned").performScrollTo().fetchSemanticsNode()
        val decor = rule.activity.window.decorView
        val inWindow = node.boundsInWindow
        val measured = "the pinned switch reports boundsInWindow=$inWindow, boundsInRoot=${node.boundsInRoot}, " +
            "size=${node.size}, inside a decor view of ${decor.width}x${decor.height} with window focus=${decor.hasWindowFocus()}"
        assertTrue(
            measured,
            !inWindow.isEmpty && inWindow.left >= 0f && inWindow.top >= 0f &&
                inWindow.right <= decor.width.toFloat() && inWindow.bottom <= decor.height.toFloat(),
        )
        peerCore.close()
    }

    /**
     * Everything up to the options sheet being open on a conversation with another person: a second account made with the
     * core, the app signed up through its own screen, the conversation opened the way the new-chat sheet opens one, and
     * the sheet open with the switch in it. Shared so the measurement and the tap test drive the same screen.
     */
    private fun openTheOptionsSheetForAPeer(): Triple<Model, Long, KokogramCore> {
        val instr = InstrumentationRegistry.getInstrumentation()
        val app = instr.targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "pin$stamp"
        val peer = "pinp$stamp"

        // The person on the other side, made with the core: a conversation with someone else is what a person pins,
        // and the note to self would answer a different question.
        // A directory of its own per run: two tests in this class each sign up an account, and a shared directory name is
        // one more thing that can make the second one slow for a reason nobody can see in the failure.
        val dir = File(instr.targetContext.filesDir, "pin-screen-peer-$stamp").apply { deleteRecursively(); mkdirs() }
        val peerCore = KokogramCore.open(dir.path, false)
        runBlocking { peerCore.signIn(server, peer, "password123", true, "emulator-peer") }

        val model = Model(app)
        rule.setContent { KokogramApp(model) }
        // The window has to have focus before anything is driven. On this emulator it did not, and with no focus an
        // injected touch does not land at all (probe line: byAction=false byModel=false focus=false). Taking it was not
        // enough on its own - the tap still does not land - but it removes focus as a cause.
        rule.runOnUiThread { rule.activity.window.decorView.requestFocus() }
        // 60 seconds, not 15: this waits for the window manager, not for the app. On the two-core emulator of run
        // 52766699792 a system "Pixel Launcher isn't responding" dialog held the focus, and the 15-second version
        // failed both tests in this class before either had drawn anything. Nothing else about the wait changed.
        rule.waitUntil(60_000) { rule.activity.window.decorView.hasWindowFocus() }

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
        // A bare waitUntil here fails with a ComposeTimeoutException that says nothing about the app, which is how this
        // helper failed once and cost a run. The screen and the app's own error go in the message instead.
        try {
            rule.waitUntil(30_000) {
                rule.onAllNodesWithContentDescription("safety numbers and chat options").fetchSemanticsNodes().isNotEmpty()
            }
        } catch (e: Throwable) {
            fail(
                "the conversation with $peer never opened: chatId=${model.chatId} online=${model.online} " +
                    "error=${model.error}; the screen said: ${screenText()}",
            )
        }
        val chat = model.chatId ?: throw AssertionError("the conversation with $peer never opened; the screen said: ${screenText()}")

        rule.onNodeWithContentDescription("safety numbers and chat options").performClick()
        rule.waitUntil(20_000) { rule.onAllNodesWithContentDescription("pinned").fetchSemanticsNodes().isNotEmpty() }
        return Triple(model, chat, peerCore)
    }
}
