package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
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
 * The display name field on the JVM: the hint while it is empty, the limit, and the save control.
 *
 * The cell used to say `compile` on Android because the field lived inside `SettingsSheet`, which needs a `Model`.
 * `DisplayNameField` takes the value, the change and the save, so it can be driven here.
 *
 * What it proves: what the field shows and what it hands back. What it does not prove: that `Model.setDisplayName`
 * reaches the core and the other devices, or that the name appears where the note says it does - those need a phone.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class ProfileFieldsTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    private fun field(name: String, onName: (String) -> Unit = {}, onSave: () -> Unit = {}) {
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { DisplayNameField(name, onName, onSave) }
            }
        }
    }

    @Test
    fun anEmptyFieldSaysWhatItIsFor() {
        field("")
        rule.onNodeWithText("your name").assertIsDisplayed()
        rule.onNodeWithText("save").assertIsDisplayed()
    }

    @Test
    fun whatIsTypedIsHandedBackAsItIs() {
        val typed = mutableStateOf("")
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { DisplayNameField(typed.value, { typed.value = it }, {}) }
            }
        }
        rule.onNode(hasSetTextAction()).performTextReplacement("hamdi")
        assertEquals("the field hands back exactly what was typed", "hamdi", typed.value)
        // And the hint is gone once there is something to show.
        assertTrue(rule.onAllNodesWithText("your name").fetchSemanticsNodes().isEmpty())
    }

    @Test
    fun aNameLongerThanTheLimitIsCutToItRatherThanRefused() {
        val typed = mutableStateOf("")
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column { DisplayNameField(typed.value, { typed.value = it }, {}) }
            }
        }
        // A paste of a long name keeps its first 32 characters instead of vanishing, which is what refusing the whole
        // value would do - and the note under the field already promises "up to 32 characters".
        val long = "abcdefghijklmnopqrstuvwxyz0123456789"
        rule.onNode(hasSetTextAction()).performTextReplacement(long)
        assertEquals("the field keeps the limit", DISPLAY_NAME_MAX, typed.value.length)
        assertEquals("and keeps the beginning of what was pasted", long.take(DISPLAY_NAME_MAX), typed.value)
    }

    @Test
    fun theSaveControlIsThereAndCallsBack() {
        var saved = 0
        field("hamdi", onSave = { saved++ })
        rule.onNodeWithText("save").performClick()
        assertEquals("the save control reaches its callback", 1, saved)
    }
}
