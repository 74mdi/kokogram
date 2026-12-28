package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Column
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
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
 * The settings screen's appearance controls, drawn and read on the JVM: the theme chips, the accent swatches with the
 * custom colour field, and the shape chips.
 *
 * This is the cell that used to say `compile` on Android. The controls lived inside `SettingsSheet`, which needs a
 * `Model`, and `App` cannot come up under Robolectric - so the drawing moved out into `Appearance.kt` with a value and a
 * callback each, and this drives what a person actually touches.
 *
 * What it proves: each control says which value is on, reports the value it was given, and the colour field keeps a bad
 * value visible and calls nothing until it is a colour. What it does not prove: that `Model.setAppearance` reaches the
 * core and the server, or that the theme then applies everywhere - that is the screen's own work, and it needs a phone.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class AppearanceTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun theThemeChipsShowTheCurrentThemeAndReportTheOneTapped() {
        var chosen: String? = null
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { ThemeChips("dark") { chosen = it } }
            }
        }
        // Every theme the app offers is reachable, and the current one is the one marked.
        for (t in THEMES) rule.onNodeWithText(t).assertIsDisplayed()
        rule.onNodeWithText("dark").assertIsSelected()
        rule.onNodeWithText("light").performClick()
        assertEquals("the chip reports the theme that was tapped", "light", chosen)
    }

    @Test
    fun theShapeChipsShowTheCurrentShapeAndReportTheOneTapped() {
        var chosen: String? = null
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { ShapeChips("rounded") { chosen = it } }
            }
        }
        for (s in SHAPES) rule.onNodeWithText(s).assertIsDisplayed()
        rule.onNodeWithText("rounded").assertIsSelected()
        rule.onNodeWithText("pill").performClick()
        assertEquals("the chip reports the shape that was tapped", "pill", chosen)
    }

    @Test
    fun theAccentSwatchesShowWhichOneIsOnAndTheThemeDefaultIsOneOfThem() {
        var chosen: String? = null
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { AccentPicker("") { chosen = it } }
            }
        }
        // With no accent saved, the theme's own colour is what is marked, so the row always shows what is in force.
        rule.onNodeWithContentDescription("theme default").assertIsSelected()
        // A named accent is marked when it is the saved one, and tapping another reports its hex.
        rule.onNodeWithContentDescription("theme default").performClick()
        assertEquals("the default reports an empty accent, which is how the app stores it", "", chosen)
        val first = app.kokogram.design.KokogramTokens.ACCENTS.first()
        rule.onNodeWithContentDescription(first.first).performClick()
        assertEquals("a swatch reports its own colour", accentHex(first.second), chosen)
    }

    @Test
    fun aSavedAccentMarksItsSwatchAndAHandTypedOneIsReported() {
        var chosen: String? = null
        val first = app.kokogram.design.KokogramTokens.ACCENTS.first()
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { AccentPicker(accentHex(first.second)) { chosen = it } }
            }
        }
        rule.onNodeWithContentDescription(first.first).assertIsSelected()
        rule.onNodeWithContentDescription("theme default").performClick()
        assertEquals("tapping the default clears the accent", "", chosen)

        // A full six digits is a colour, and it is reported in the form the app stores.
        rule.onNode(hasSetTextAction()).performTextReplacement("#00FF00")
        assertEquals("a typed colour is reported as its hex", "#00ff00", chosen)
        rule.onNodeWithText("custom color").assertIsDisplayed()
    }

    @Test
    fun aHalfTypedColourIsCalledOutAndNothingIsSaved() {
        var chosen: String? = null
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { AccentPicker("") { chosen = it } }
            }
        }
        rule.onNode(hasSetTextAction()).performTextReplacement("#00f")
        rule.onNodeWithText("use six hex digits").assertIsDisplayed()
        assertTrue("a value that is not a colour saves nothing", chosen == null)
    }

    @Test
    fun clearingTheFieldSaysNothingIsWrong() {
        var chosen: String? = null
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { AccentPicker("") { chosen = it } }
            }
        }
        // Empty is not an error: it means the theme's own colour, which is what the default swatch is for.
        rule.onNode(hasSetTextAction()).performTextReplacement("")
        rule.onNodeWithText("custom color").assertIsDisplayed()
        assertTrue("an empty field saves nothing", chosen == null)
        assertEquals(0, rule.onAllNodesWithText("use six hex digits").fetchSemanticsNodes().size)
    }
}
