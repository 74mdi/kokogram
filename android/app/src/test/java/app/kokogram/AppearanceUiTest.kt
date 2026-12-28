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
 * The appearance controls driven through the app's own `AppearanceSheet` over the app's own `Model`: tap a theme and
 * `model.theme` changes.
 *
 * This is the half `AppearanceTest` cannot reach. That test proves the drawing - what the chips and swatches say and
 * what they hand back - because `Appearance.kt` takes a value and a callback and no `Model`. What it cannot prove is
 * that the value a chip hands back reaches the app's state, and that is what this drives. It is blocked on the same
 * door as every other test that needs `App`, so the features cell says harness and names both tests rather than
 * claiming the whole path. It runs with native graphics and a real screen size for the reason `SheetUiTest` records:
 * under the default setup a tap aimed at a control by its bounds is not delivered to those bounds.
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
