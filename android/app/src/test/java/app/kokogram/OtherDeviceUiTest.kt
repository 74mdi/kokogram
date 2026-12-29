package app.kokogram

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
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
import java.io.File

/**
 * Draws the new-device notice, and checks the chat list is where a person meets it.
 *
 * The first test is a render of the real line, with the real words, to a PNG in `app/build/renders`; the second is the
 * reason it exists at all: a device that has just signed in lands on the chat list, so a notice only drawn inside a chat
 * is a notice nobody reads.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class OtherDeviceUiTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    private fun shoot(name: String) {
        rule.waitForIdle()
        val view = rule.activity.window.decorView
        if (view.width == 0 || view.height == 0) {
            view.measure(
                View.MeasureSpec.makeMeasureSpec(822, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(1782, View.MeasureSpec.EXACTLY),
            )
            view.layout(0, 0, view.measuredWidth, view.measuredHeight)
        }
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(bitmap))
        val seen = HashSet<Int>()
        for (x in 0 until bitmap.width step 7) for (y in 0 until bitmap.height step 7) seen.add(bitmap.getPixel(x, y))
        assertTrue("$name drew nothing: ${seen.size} distinct colours", seen.size > 4)
        val dir = File("build/renders").apply { mkdirs() }
        File(dir, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test
    fun theNoticeDrawsTheRealWordsAndDismisses() {
        var closed = 0
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxSize().background(Kokogram.colors.surface).padding(top = 8.dp)) {
                    NoticeLine(OTHER_DEVICE_NOTICE) { closed++ }
                }
            }
        }
        rule.onNodeWithText(OTHER_DEVICE_NOTICE).assertIsDisplayed()
        shoot("other-device-notice")
        rule.onNodeWithContentDescription("dismiss").performClick()
        assertEquals("dismissing the notice must dismiss it", 1, closed)
    }

    @Test
    fun theChatListIsWhereTheNoticeIsShown() {
        var cleared = 0
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxSize().background(Kokogram.colors.surface)) {
                    ChatListNotice(OTHER_DEVICE_NOTICE, null) { cleared++ }
                }
            }
        }
        rule.onNodeWithText(OTHER_DEVICE_NOTICE).assertIsDisplayed()
        shoot("other-device-notice-chatlist")
        rule.onNodeWithContentDescription("dismiss").performClick()
        assertEquals("dismissing the chat list notice must clear it", 1, cleared)
    }
}
