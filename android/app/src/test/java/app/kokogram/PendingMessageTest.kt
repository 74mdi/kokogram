package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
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

    private fun draw(content: String, failed: Boolean, onRetry: () -> Unit = {}) {
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxSize().background(Kokogram.colors.bg)) {
                    PendingItem(content, failed, onRetry)
                }
            }
        }
        rule.waitForIdle()
    }

    /** Draws the row to a PNG for the update, the same way ChatRenderTest draws the chat row. */
    private fun frame(name: String, content: String, failed: Boolean) {
        draw(content, failed)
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
        java.io.File(dir, "$name.png").outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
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
    fun aMessageStillOnItsWaySaysSendingAndIsNotAControl() {
        var retried = 0
        draw("on its way", failed = false) { retried++ }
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
        draw("refused words", failed = true) { retried++ }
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
