package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import app.kokogram.design.KokogramTheme
import app.kokogram.design.ShapeName
import app.kokogram.design.ThemeName
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The appearance controls in the app's settings, driven on the JVM: tap a theme and the theme changes.
 *
 * The Android cell for theme, shape and accent said compile - there was a control and it built. This drives it through
 * the app's own `AppearanceSheet` over the app's own `Model` and `App`, so the cell can say what the screen does rather
 * than that it exists. It runs with native graphics and a real screen size for the reason `SheetUiTest` records: under
 * the default setup a tap aimed at a control by its bounds is not delivered to those bounds.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = App::class, qualifiers = "w411dp-h891dp-xhdpi")
class AppearanceUiTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    // Expected failure, and it is a finding rather than a bug: `App` cannot come up under Robolectric because `Store`
    // is an EncryptedSharedPreferences over the AndroidKeyStore, which Robolectric does not provide
    // (KeyStoreException / NoSuchAlgorithmException in App.onCreate). Giving the app a plain-preference fallback would
    // make this test pass and would also store a session token unencrypted on any device whose keystore fails, which is
    // not a trade this repo makes for a test. Kept with the message so the next person does not try the same door.
    @org.junit.Ignore("App needs the AndroidKeyStore, which Robolectric does not have - docs/decisions.md")
    @Test(timeout = 180_000)
    fun tappingAThemeChangesTheTheme() {
        val app = ApplicationProvider.getApplicationContext<App>()
        val model = Model(app)
        rule.setContent { KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) { AppearanceSheet(model) } }
        rule.waitForIdle()

        val before = model.theme
        println("PROBE appearance: theme before=$before")
        // The chips sit inside the sheet's scrolling body; scroll the one that is not the current theme into view.
        val target = listOf("system", "light", "dark", "amoled", "contrast").first { it != before }
        rule.onNodeWithText(target).performScrollTo().performClick()
        rule.waitForIdle()

        assertEquals("the theme the screen holds is the one that was tapped", target, model.theme)
        rule.onNodeWithText(target).assertIsSelected()
        println("PROBE appearance: theme after=${model.theme}")
    }
}
