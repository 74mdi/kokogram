package app.kokogram

import androidx.activity.ComponentActivity
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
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
import uniffi.kokogram_ffi.FfiSafetyNumber

/**
 * The chat sheet's body, drawn inside the real `Sheet` and read off the screen: the safety numbers, the warning when a
 * person's key changed, and the block action.
 *
 * These are the cells that used to be `compile` on Android - a control a person could touch, and nothing more. They are
 * here rather than in `PinScreenTest` because this half needs no `Model`: `App` cannot come up under Robolectric (its
 * preferences are encrypted with a key from `AndroidKeyStore`, which Robolectric does not have), so anything that needs
 * the app stays on the emulator and anything that only draws and calls back can be proved here in seconds.
 *
 * What it proves: the block of the sheet is drawn from the state it is given and the controls reach their callbacks.
 * What it does not prove: that the numbers come from a real device (`web/e2e/chat.mjs` drives that against two real
 * accounts), that `Model.setBlocked` reaches the core and the server, or that any of it looks right on a phone.
 */
@RunWith(RobolectricTestRunner::class)
// The same setup SheetUiTest and SheetPixelsTest use, for the same reason: under the default 320x470dp in legacy
// graphics a tap aimed at a control inside a bottom-anchored sheet reaches the scrim, which is the harness and not the
// app. docs/decisions.md has the evidence.
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class SheetBodyTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    /** The sheet is bottom-anchored and rises; let it land before aiming at anything inside it. */
    private fun settle() {
        rule.mainClock.advanceTimeBy(1_000)
        rule.waitForIdle()
    }

    private fun draw(title: String = "alice", body: @androidx.compose.runtime.Composable () -> Unit) {
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Sheet(title, "shield", {}) { body() }
            }
        }
        settle()
    }

    @Test
    fun theNumbersAreDrawnOneLinePerDeviceInGroupsOfFive() {
        draw {
            SafetyNumbers(
                "alice",
                listOf(FfiSafetyNumber(1, "0123456789abcde"), FfiSafetyNumber(2, "fedcba987654321")),
                keyChanged = false,
            ) {}
        }
        rule.onNodeWithText("safety numbers").assertIsDisplayed()
        // The line that tells a person what to do with them, with the name of the person they are comparing with.
        rule.onNodeWithText("Compare these with alice, in person or on a call. If they match, nobody is in between.", substring = true)
            .assertIsDisplayed()
        rule.onNodeWithText("device 1").assertIsDisplayed()
        rule.onNodeWithText("01234 56789 abcde").assertIsDisplayed()
        rule.onNodeWithText("device 2").assertIsDisplayed()
        rule.onNodeWithText("fedcb a9876 54321").assertIsDisplayed()
        // Nothing changed, so nothing warns: a warning that is always there is one nobody reads.
        assertTrue(
            "no key-change warning when the key has not changed",
            rule.onAllNodesWithText("key changed", substring = true).fetchSemanticsNodes().isEmpty(),
        )
        assertTrue(
            "and no accept action to take",
            rule.onAllNodesWithText("accept the new number").fetchSemanticsNodes().isEmpty(),
        )
    }

    @Test
    fun aPersonWithNoKnownDevicesSaysSoRatherThanShowingNothing() {
        draw { SafetyNumbers("alice", emptyList(), keyChanged = false) {} }
        // "no devices known yet" sat under a header that said "online", which reads as the panel contradicting itself:
        // presence is one fact and the keys to compare are another, and the line now says which is missing and when it
        // arrives.
        rule.onNodeWithText("nothing to compare yet: their keys arrive with the first message").assertIsDisplayed()
    }

    @Test
    fun aChangedKeySaysMessagesAreHeldAndAcceptingCallsBack() {
        var accepted = 0
        draw {
            SafetyNumbers("alice", listOf(FfiSafetyNumber(7, "aaaabbbbccccdddd")), keyChanged = true) { accepted++ }
        }
        rule.onNodeWithText(
            "alice's key changed. Messages to them are held until you accept the new number.",
            substring = true,
        ).assertIsDisplayed()
        rule.onNodeWithText("accept the new number").performScrollTo().assertIsDisplayed().performClick()
        assertEquals("the accept action reaches its callback once", 1, accepted)
    }

    @Test
    fun theBlockActionSaysWhatTheTapWillDoAndReportsTheNewValue() {
        val seen = mutableListOf<Boolean>()
        val blocked = mutableStateOf(false)
        draw {
            BlockAction("alice", blocked.value) { seen += it; blocked.value = it }
        }
        // The label is the action, not the state: someone who is not blocked is offered "block".
        rule.onNodeWithText("block alice").performScrollTo().assertIsDisplayed().performClick()
        assertEquals("a tap on block asks for blocked", listOf(true), seen)
        rule.waitForIdle()
        // And the label follows the state, so the next tap offers the way back.
        rule.onNodeWithText("unblock alice").performScrollTo().assertIsDisplayed().performClick()
        assertEquals("a tap on unblock asks for not blocked", listOf(true, false), seen)
    }

    @Test
    fun theOwnerOfAGroupCannotBeRemovedByAnyone() {
        var removed = mutableListOf<String>()
        draw("group") {
            GroupMemberRow("alice", owner = "alice", me = "alice") { removed += it }
        }
        // The owner's own row carries no control at all: not leave, not remove. Only that row is drawn here, because a
        // second row belonging to someone else would put its own leave control on the same screen.
        rule.onNodeWithText("alice (owner)").assertIsDisplayed()
        assertTrue("no leave control on the owner's own row", rule.onAllNodesWithText("leave").fetchSemanticsNodes().isEmpty())
        assertTrue("no remove control on the owner's row", rule.onAllNodesWithText("remove").fetchSemanticsNodes().isEmpty())
    }

    @Test
    fun aMemberCanLeaveAndTheRowSaysLeaveRatherThanRemove() {
        var removed = mutableListOf<String>()
        draw("group") {
            GroupMemberRow("alice", owner = "alice", me = "bob") { removed += it }
            GroupMemberRow("bob", owner = "alice", me = "bob") { removed += it }
        }
        // bob is not the owner, so the only control he has is the one that takes himself out, and it says so.
        rule.onNodeWithText("leave").performScrollTo().assertIsDisplayed().performClick()
        assertEquals("leaving reports the person who left", listOf("bob"), removed)
        assertTrue("and a plain member gets no remove control for anyone else", rule.onAllNodesWithText("remove").fetchSemanticsNodes().isEmpty())
    }

    @Test
    fun theOwnerCanRemoveAMemberAndTheRowNamesThem() {
        var removed = mutableListOf<String>()
        draw("group") {
            GroupMemberRow("alice", owner = "alice", me = "alice") { removed += it }
            GroupMemberRow("bob", owner = "alice", me = "alice") { removed += it }
        }
        rule.onNodeWithText("remove").performScrollTo().assertIsDisplayed().performClick()
        assertEquals("removing reports the member it was aimed at", listOf("bob"), removed)
        assertTrue("the owner is not offered leave on their own row", rule.onAllNodesWithText("leave").fetchSemanticsNodes().isEmpty())
    }

    @Test
    fun aMemberWithNoSayOverAnyoneElseSeesNoControl() {
        var removed = mutableListOf<String>()
        draw("group") {
            GroupMemberRow("alice", owner = "alice", me = "carol") { removed += it }
            GroupMemberRow("bob", owner = "alice", me = "carol") { removed += it }
        }
        rule.onNodeWithText("alice (owner)").assertIsDisplayed()
        rule.onNodeWithText("bob").assertIsDisplayed()
        assertTrue("a member who owns nothing and is not in these rows gets no controls", rule.onAllNodesWithText("remove").fetchSemanticsNodes().isEmpty())
        assertTrue("and no leave either, because carol is not on the list", rule.onAllNodesWithText("leave").fetchSemanticsNodes().isEmpty())
    }
}
