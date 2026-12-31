package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.unit.dp
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramTheme
import app.kokogram.design.ShapeName
import app.kokogram.design.ThemeName
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * A message this phone is still holding, drawn the two ways it can be.
 *
 * The defect this covers: a message the server refused used to disappear from the chat after the composer had already
 * cleared, so the words were gone and only a banner that goes away said anything. The row now says "sending" while it
 * is on its way and "not sent - tap to try again" when the server refused it, and only the second is a control.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class PendingMessageTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    private fun draw(content: String, failed: Boolean, waiting: String? = null, onRetry: () -> Unit = {}, onDiscard: () -> Unit = {}, waitingForLink: Boolean = false) {
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxSize().background(Kokogram.colors.bg)) {
                    // A known colour, drawn by the same pipeline as everything else in the frame. The frame is refused
                    // unless it comes back exactly, because a capture path that shifts colour is the one failure that
                    // looks like a working picture: a decoder reading the pixel words in the wrong byte order turns a
                    // monochrome screen into a blue one and nothing about the image says so.
                    androidx.compose.foundation.layout.Box(Modifier.size(6.dp).background(KNOWN))
                    PendingItem(content, failed, waiting, onRetry, onDiscard, waitingForLink)
                }
            }
        }
        rule.waitForIdle()
    }

    private val KNOWN = androidx.compose.ui.graphics.Color(0xFF00FF00)

    /** Draws the row to a PNG for the update, the same way ChatRenderTest draws the chat row. */
    private fun frame(name: String, content: String, failed: Boolean, waiting: String? = null) {
        draw(content, failed, waiting)
        val view = rule.activity.window.decorView
        if (view.width == 0 || view.height == 0) {
            val w = android.view.View.MeasureSpec.makeMeasureSpec(822, android.view.View.MeasureSpec.EXACTLY)
            // Height unconstrained so the frame is the row and not a screen of black around it.
            val h = android.view.View.MeasureSpec.makeMeasureSpec(0, android.view.View.MeasureSpec.UNSPECIFIED)
            view.measure(w, h)
            view.layout(0, 0, view.measuredWidth, view.measuredHeight)
        }
        val bitmap = android.graphics.Bitmap.createBitmap(view.width, view.height, android.graphics.Bitmap.Config.ARGB_8888)
        view.draw(android.graphics.Canvas(bitmap))
        val dir = java.io.File(System.getProperty("kokogram.render.dir") ?: "build/renders").apply { mkdirs() }
        val out = java.io.File(dir, "$name.png")
        out.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }

        // Read the file back the way anything downstream will, and refuse it if the known colour did not survive.
        val back = android.graphics.BitmapFactory.decodeFile(out.path)
            ?: throw AssertionError("$name could not be decoded back, so it proves nothing")
        var found: Int? = null
        outer@ for (x in 0 until back.width step 2) for (y in 0 until back.height step 2) {
            if (back.getPixel(x, y) == 0xFF00FF00.toInt()) { found = 0xFF00FF00.toInt(); break@outer }
        }
        if (found == null) {
            // Report what the file actually holds where the known colour was drawn, so a shift is diagnosable.
            val at = back.getPixel(3, 3)
            throw AssertionError(
                "$name was written but the known colour did not survive the capture: at (3,3) the file says " +
                    "#%08X".format(at) + " and 00FF00 was drawn. Colour claims from this path are refused until it is fixed.",
            )
        }
    }

    // One frame per test: the rule hosts one composition, so a second setContent in the same test is an error rather
    // than a second picture.
    @Test
    fun aMessageOnItsWayIsDrawnForTheUpdate() {
        frame("message-sending", "the paragraph I wrote", failed = false)
    }

    @Test
    fun aRefusedMessageIsDrawnForTheUpdate() {
        frame("message-not-sent", "the paragraph I wrote", failed = true)
    }

    @Test
    fun aWaitingMessageIsDrawnForTheUpdate() {
        frame("message-waiting", "the paragraph I wrote", failed = false, waiting = "this will go when alice opens Kokogram on a device")
    }

    @Test
    fun aWaitingMessageSaysWhoItWaitsForAndIsNeitherSendingNorARetry() {
        var retried = 0
        var discarded = 0
        draw("waiting words", failed = false, waiting = "this will go when alice opens Kokogram on a device", onRetry = { retried++ }, onDiscard = { discarded++ })
        rule.onNodeWithText("waiting").assertExists()
        rule.onNodeWithText("this will go when alice opens Kokogram on a device").assertExists()
        assertTrue("a waiting message is not on its way anywhere yet", rule.onAllNodesWithText("sending").fetchSemanticsNodes().isEmpty())
        assertTrue("and nothing has failed, so it is not drawn as a failure", rule.onAllNodesWithText("not sent", substring = true).fetchSemanticsNodes().isEmpty())
        assertEquals("pressing cannot help until the reason stops being true, so there is nothing to retry", 0, retried)
        // A message that can neither go nor be retried has to be removable.
        rule.onNodeWithText("discard").performClick()
        assertEquals(1, discarded)
        rule.onNodeWithText("waiting words").assertExists()
    }

    /**
     * The web client says "waiting for the connection" on a queued row while the dot is not online, and the same
     * sentence belongs here: a dim row with the word "sending" on it is a claim the phone cannot back while it has no
     * link. It must not be confused with "waiting", which is a message blocked by a reason and carries a discard.
     */
    @Test
    fun aQueuedMessageWithNoLinkSaysWhatItWaitsForInsteadOfSending() {
        var retried = 0
        var discarded = 0
        draw("held words", failed = false, onRetry = { retried++ }, onDiscard = { discarded++ }, waitingForLink = true)
        rule.onNodeWithText("waiting for the connection").assertExists()
        assertTrue("nothing is on its way, so it must not say sending", rule.onAllNodesWithText("sending").fetchSemanticsNodes().isEmpty())
        assertTrue("it has not failed", rule.onAllNodesWithText("not sent", substring = true).fetchSemanticsNodes().isEmpty())
        assertTrue("and it is not the blocked-by-a-reason row, which carries a discard", rule.onAllNodesWithText("discard").fetchSemanticsNodes().isEmpty())
        assertEquals(0, retried)
        assertEquals(0, discarded)
    }

    @Test
    fun aMessageStillOnItsWaySaysSendingAndIsNotAControl() {
        var retried = 0
        draw("on its way", failed = false, onRetry = { retried++ })
        rule.onNodeWithText("sending").assertExists()
        assertTrue(
            "a message that is still going out has nothing to retry",
            rule.onAllNodesWithText("not sent", substring = true).fetchSemanticsNodes().isEmpty(),
        )
        assertEquals(0, retried)
        rule.onNodeWithText("on its way").assertExists()
    }

    @Test
    fun aRefusedMessageSaysSoAndTryingAgainCallsBack() {
        var retried = 0
        draw("refused words", failed = true, onRetry = { retried++ })
        rule.onNodeWithText("not sent", substring = true).assertExists()
        assertTrue(
            "a refused message is not still being sent",
            rule.onAllNodesWithText("sending").fetchSemanticsNodes().isEmpty(),
        )
        // The words are still on the screen, which is the whole point: they used to be gone.
        rule.onNodeWithText("refused words").assertExists()
        rule.onNodeWithText("not sent", substring = true).performClick()
        assertEquals(1, retried)
    }
}
