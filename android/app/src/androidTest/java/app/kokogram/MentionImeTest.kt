package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The mention picker through a device's real text input, which is the one thing a Robolectric test cannot answer:
 * it types through the same synthetic door a unit test uses, so it would pass whatever a phone's keyboard does.
 *
 * This hosts the composer's own rules (`mentionHits` and `completeMention`, the functions `Composer` calls) with a
 * plain text field on an emulator, and asserts the text in the field rather than the row appearing. It is the rules
 * and the input path, not the whole chat screen: that needs a signed-in session and a server, which is a different
 * test.
 */
@RunWith(AndroidJUnit4::class)
class MentionImeTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    private val members = listOf("ann", "bob", "bea", "me")

    private fun host() {
        rule.setContent {
            // The composer keeps a TextFieldValue with the caret at the end, not a bare string: the string
            // overload keeps whatever selection the field had, so typing after a pick landed in the middle of the
            // name. The second run of this test failed exactly there, and the harness was the thing that was wrong.
            var field by remember { mutableStateOf(TextFieldValue("")) }
            val text = field.text
            fun setText(v: String) { field = TextFieldValue(v, TextRange(v.length)) }
            val focus = remember { FocusRequester() }
            val hits = mentionHits(text, members, "me", editing = false, group = true)
            Column {
                if (hits.isNotEmpty()) Row {
                    for (who in hits) Text(
                        "@$who",
                        Modifier.testTag("chip-$who").clickable {
                            setText(completeMention(text, who))
                            // The composer asks for the keyboard back after a pick; the tap moves focus to the
                            // chip, so without this the rest of the sentence goes nowhere. The first run of this
                            // test failed exactly here, which is the bug the test exists to catch.
                            focus.requestFocus()
                        },
                    )
                }
                BasicTextField(field, { field = it }, Modifier.testTag("field").focusRequester(focus))
            }
        }
        rule.onNodeWithTag("field").performClick()
    }

    @Test fun typingAnAtSignKeepsTheTextAndOffersTheMembers() {
        host()
        rule.onNodeWithTag("field").performTextInput("@b")
        rule.onNodeWithTag("field").assertTextEquals("@b")
        rule.onNodeWithTag("chip-bob").assertExists()
        rule.onNodeWithTag("chip-bea").assertExists()
    }

    @Test fun tappingANameWritesItAndASpaceAndTheFieldKeepsTyping() {
        host()
        rule.onNodeWithTag("field").performTextInput("hi @bo")
        rule.onNodeWithTag("field").assertTextEquals("hi @bo")
        rule.onNodeWithTag("chip-bob").performClick()
        rule.onNodeWithTag("field").assertTextEquals("hi @bob ")
        rule.onNodeWithTag("field").performTextInput("there")
        rule.onNodeWithTag("field").assertTextEquals("hi @bob there")
    }

    @Test fun theRowGoesAwayOnceTheWordIsFinished() {
        host()
        rule.onNodeWithTag("field").performTextInput("@bo ")
        rule.onNodeWithText("@bob").assertDoesNotExist()
    }
}
