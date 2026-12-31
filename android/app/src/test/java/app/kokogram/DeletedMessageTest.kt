package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramTheme
import app.kokogram.design.ShapeName
import app.kokogram.design.ThemeName
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * A deleted message, drawn the two ways it can be.
 *
 * The defect this covers: a delete that is still in the outbox used to draw as simply gone, while the other devices
 * still showed the message. The row now says "still going out" beside "message deleted" until the queue drains - the
 * same words as the web, the desktop and iOS - and says nothing extra once it has gone.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class DeletedMessageTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    private val KNOWN = androidx.compose.ui.graphics.Color(0xFF00FF00)

    private fun draw(pending: Boolean) {
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxSize().background(Kokogram.colors.bg)) {
                    // A known colour through the same pipeline as the row: a frame whose colour shifted is refused,
                    // because a capture path that turns green into something else makes every other colour a guess.
                    androidx.compose.foundation.layout.Box(Modifier.size(6.dp).background(KNOWN))
                    Column(Modifier.padding(12.dp)) { DeletedBody(pending) }
                }
            }
        }
        rule.waitForIdle()
    }

    /** Draws the row to a PNG for the update, the same way the pending-message test draws its rows. */
    private fun frame(name: String, pending: Boolean) {
        draw(pending)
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

        val back = android.graphics.BitmapFactory.decodeFile(out.path)
            ?: throw AssertionError("$name could not be decoded back, so it proves nothing")
        var found = false
        outer@ for (x in 0 until back.width step 2) for (y in 0 until back.height step 2) {
            if (back.getPixel(x, y) == 0xFF00FF00.toInt()) { found = true; break@outer }
        }
        if (!found) {
            val at = back.getPixel(3, 3)
            throw AssertionError(
                "$name was written but the known colour did not survive the capture: at (3,3) the file says " +
                    "#%08X".format(at) + " and 00FF00 was drawn. Colour claims from this path are refused until it is fixed.",
            )
        }
    }

    @Test
    fun aDeleteStillInTheOutboxIsDrawnForTheUpdate() {
        frame("delete-still-going-out", pending = true)
    }

    @Test
    fun aDeleteThatHasGoneIsDrawnForTheUpdate() {
        frame("delete-gone", pending = false)
    }

    @Test
    fun aDeleteStillInTheOutboxSaysSo() {
        draw(pending = true)
        rule.onNodeWithText("message deleted").assertExists()
        rule.onNodeWithText("still going out").assertExists()
    }

    @Test
    fun aDeleteThatHasGoneSaysNothingElse() {
        draw(pending = false)
        rule.onNodeWithText("message deleted").assertExists()
        assertTrue(
            "a delete that has gone has nothing left to say",
            rule.onAllNodesWithText("still going out").fetchSemanticsNodes().isEmpty(),
        )
    }
}
