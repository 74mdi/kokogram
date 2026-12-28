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
