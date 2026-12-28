package app.kokogram

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramTheme
import app.kokogram.design.ShapeName
import app.kokogram.design.ThemeName
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Where the sheet actually draws its switch, against where it says the switch is.
 *
 * The switch in the options sheet takes no tap while a copy of the sheet's layout takes one at the same bounds, so the
 * next question is not structural: it is whether the control is drawn where its bounds claim. This draws the real sheet
 * with Robolectric's native graphics, finds the accent-coloured pill of a switch that is on, and prints its pixel
 * rectangle beside the row's semantics bounds. If they disagree, the defect is a draw/layout mismatch. If they agree,
 * something above the control is eating the pointer.
 *
 * It prints rather than asserts while the defect is open, and writes the picture to `app/build/renders` so it can be
 * looked at.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class SheetPixelsTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun whereTheSheetDrawsItsSwitch() {
        var taps = 0
        var closed = 0
        var accent = 0
        var outerView: View? = null
        var innerView: View? = null
        // On, so the pill is accent coloured and can be found in the pixels.
        val on = mutableStateOf(true)
        rule.setContent {
            outerView = androidx.compose.ui.platform.LocalView.current
            accent = Kokogram.colors.accent.toArgb()
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Sheet("chat", "shield", { closed++ }) {
                    // The view the switch is composed in. If this is not the same view the tap is injected into, the
                    // sheet is in its own window and that is the whole defect.
                    innerView = androidx.compose.ui.platform.LocalView.current
                    Toggle("pinned", on.value) { on.value = it; taps++ }
                }
            }
        }
        rule.waitForIdle()

        val bounds = rule.onNodeWithContentDescription("pinned").fetchSemanticsNode().boundsInRoot
        println(
            "PROBE windows: outer=${outerView?.let { it.javaClass.simpleName + "@" + Integer.toHexString(System.identityHashCode(it)) }} " +
                "inner=${innerView?.let { it.javaClass.simpleName + "@" + Integer.toHexString(System.identityHashCode(it)) }} " +
                "same=${outerView === innerView} innerAttached=${innerView?.isAttachedToWindow} " +
                "innerRoot=${innerView?.rootView?.javaClass?.simpleName}",
        )

        val view = rule.activity.window.decorView
        if (view.width == 0 || view.height == 0) {
            val w = View.MeasureSpec.makeMeasureSpec(822, View.MeasureSpec.EXACTLY)
            val h = View.MeasureSpec.makeMeasureSpec(1782, View.MeasureSpec.EXACTLY)
            view.measure(w, h)
            view.layout(0, 0, view.measuredWidth, view.measuredHeight)
        }
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(bitmap))
        val dir = File(System.getProperty("kokogram.render.dir") ?: "build/renders").apply { mkdirs() }
        File(dir, "sheet-pixels.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }

        var minX = Int.MAX_VALUE
        var minY = Int.MAX_VALUE
        var maxX = -1
        var maxY = -1
        var count = 0
        for (y in 0 until bitmap.height) {
            for (x in 0 until bitmap.width) {
                if (bitmap.getPixel(x, y) == accent) {
                    count++
                    if (x < minX) minX = x
                    if (y < minY) minY = y
                    if (x > maxX) maxX = x
                    if (y > maxY) maxY = y
                }
            }
        }
        println(
            "PROBE sheet switch: bounds=$bounds accentPixels=$count " +
                "drawn=Rect($minX, $minY, $maxX, $maxY) view=${view.width}x${view.height} accent=#${Integer.toHexString(accent)}",
        )

        rule.onNodeWithContentDescription("pinned").performClick()
        println("PROBE sheet switch after the tap: taps=$taps on=${on.value} closed=$closed")
    }
}
