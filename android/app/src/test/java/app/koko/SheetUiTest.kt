package app.koko

import androidx.compose.foundation.layout.Column
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import app.koko.design.KokoTheme
import app.koko.design.ShapeName
import app.koko.design.ThemeName
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class SheetUiTest {
    @get:Rule val rule = createComposeRule()

    @Test fun iconButtonIsLabelledAndClickable() {
        var taps = 0
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { IconBtn("search", "search this channel", { taps++ }) } }
        rule.onNodeWithContentDescription("search this channel").assertIsDisplayed().performClick()
        assertEquals(1, taps)
    }

    @Test fun sheetShowsItsContentAndTheCloseButtonCloses() {
        var closed = 0
        rule.setContent {
            KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Sheet("members, 3", "members", { closed++ }) { KText("alice", app.koko.design.KokoType.base, androidx.compose.ui.graphics.Color.White) }
            }
        }
        rule.onNodeWithContentDescription("close").assertIsDisplayed().performClick()
        assertEquals(1, closed)
    }
}
