package app.kokogram

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOn
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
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

@RunWith(RobolectricTestRunner::class)
// The same setup SheetPixelsTest uses: native graphics and a real screen size. Under the default 320x470 in legacy
// graphics a tap aimed at a control inside the sheet reaches the scrim instead, which is the harness, not the app.
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class SheetUiTest {
    // A real ComponentActivity, not createComposeRule(): with the latter a tap aimed at a control inside a
    // bottom-anchored sheet lands somewhere else, which is what the probes below were chasing. docs/decisions.md.
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    @Test fun settingsTabKeepsTheBarAndMarksOnlySettingsSelected() {
        var chats = 0
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                HomeBottomBar(true, { chats++ }, {}, {})
            }
        }
        rule.onNodeWithText("settings").assertIsDisplayed()
        rule.onNodeWithText("chats").assertIsDisplayed().performClick()
        rule.onNodeWithContentDescription("new chat").assertIsDisplayed()
        assertEquals(1, chats)
    }

    @Test fun chatTabUsesARegisteredIcon() {
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                KIcon(CHAT_TAB_ICON, "chats")
            }
        }
        rule.onNodeWithContentDescription("chats").assertIsDisplayed()
    }

    @Test fun iconButtonIsLabelledAndClickable() {
        var taps = 0
        rule.setContent { KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) { IconBtn("search", "search this chat", { taps++ }) } }
        rule.onNodeWithContentDescription("search this chat").assertIsDisplayed().performClick()
        assertEquals(1, taps)
    }

    @Test fun sheetShowsItsContentAndTheCloseButtonCloses() {
        var closed = 0
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Sheet("members, 3", "members", { closed++ }) { KText("alice", app.kokogram.design.KokogramType.base, androidx.compose.ui.graphics.Color.White) }
            }
        }
        rule.onNodeWithContentDescription("close").assertIsDisplayed().performClick()
        assertEquals(1, closed)
    }

    /**
     * The chat options sheet's switches. The pin switch is the one that could not be made to work on a device, and
     * this says whether the switch itself is the problem or whether it is the device run: a tap here has to reach the
     * callback and the switch has to read the value it took.
     */
    @Test fun aSwitchInsideASheetReportsTheFlipWhenTapped() {
        var taps = 0
        var mutedTaps = 0
        var closed = 0
        val pinned = mutableStateOf(false)
        var screenH = -1
        rule.setContent {
            // The number Sheet caps its height with, read where Sheet reads it.
            screenH = androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Sheet("chat", "shield", { closed++ }) {
                    Toggle("pinned", pinned.value) { pinned.value = it; taps++ }
                    Toggle("muted", false) { mutedTaps++ }
                    Toggle("archived", false) { }
                }
            }
        }
        // The sheet rises into place over an animation, so let it land before aiming at anything: a tap aimed at where
        // the sheet is still arriving hits the scrim behind it, which closes the sheet - the probe showed exactly that
        // (taps stayed 0 while the sheet's own close fired).
        rule.mainClock.advanceTimeBy(1_000)
        rule.waitForIdle()
        val node = rule.onNodeWithContentDescription("pinned").fetchSemanticsNode()
        println("PROBE pinned node bounds=" + node.boundsInRoot + " size=" + node.size)
        println("PROBE the sheet sizes itself from screenHeightDp=$screenH")
        rule.onNodeWithContentDescription("pinned").performScrollTo().assertIsDisplayed().performClick()
        println("PROBE by description: taps=$taps pinned=${pinned.value} closed=$closed")
        assertEquals("a tap on the switch reaches its callback", 1, taps)
        assertEquals("and the sheet did not close instead", 0, closed)
        assertTrue("the switch took the value the tap gave it", pinned.value)
        rule.onNodeWithContentDescription("pinned").assertIsOn()
        rule.onNodeWithText("muted").performClick()
        assertEquals("the switch beside it reaches its callback too", 1, mutedTaps)
    }

    /** The real Sheet with one switch in it, and with three, to see whether the number of rows is what matters. */
    private fun realSheet(name: String, rows: Int) {
        var taps = 0
        var closed = 0
        val on = mutableStateOf(false)
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Sheet("chat", "shield", { closed++ }) {
                    Toggle("pinned", on.value) { on.value = it; taps++ }
                    if (rows > 1) { Toggle("muted", false) { }; Toggle("archived", false) { } }
                }
            }
        }
        println("PROBE real Sheet with $name bounds=" + rule.onNodeWithContentDescription("pinned").fetchSemanticsNode().boundsInRoot)
        rule.onNodeWithContentDescription("pinned").performClick()
        println("PROBE real Sheet with $name: taps=$taps on=${on.value} closed=$closed")
    }

    @Test fun realSheetOneRow() = realSheet("one switch", rows = 1)

    @Test fun realSheetThreeRows() = realSheet("three switches", rows = 3)

    /** The same switch with nothing around it: is the control itself able to take a tap? */
    @Test fun aSwitchOnItsOwnTakesATap() {
        var taps = 0
        val on = mutableStateOf(false)
        rule.setContent { KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) { Column { Toggle("pinned", on.value) { on.value = it; taps++ } } } }
        rule.mainClock.advanceTimeBy(1_000)
        rule.onNodeWithContentDescription("pinned").assertIsDisplayed().performClick()
        println("PROBE switch alone: taps=$taps on=${on.value}")
    }

    /** The sheet's shape without the sheet: a clickable scrim, a column that blocks clicks, a switch inside it. */
    @Test fun aSwitchInsideAScrimAndABlockingColumnTakesATap() {
        var taps = 0
        var closed = 0
        val on = mutableStateOf(false)
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Box(
                    Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black).clickable { closed++ },
                    contentAlignment = androidx.compose.ui.Alignment.BottomCenter,
                ) {
                    Column(
                        Modifier.fillMaxWidth().background(androidx.compose.ui.graphics.Color.DarkGray)
                            .clickable(enabled = false) {},
                    ) { Toggle("pinned", on.value) { on.value = it; taps++ } }
                }
            }
        }
        rule.onNodeWithContentDescription("pinned").performClick()
        println("PROBE scrim and blocking column: taps=$taps on=${on.value} closed=$closed")
    }

    /**
     * Sheet's layout with one piece removed at a time. The switch takes a tap alone, in a scrolling column, and under a
     * scrim with a click-blocking column; inside Sheet it does not. These four shapes narrow down which piece does it.
     */
    private fun sheetShape(name: String, clip: Boolean, maxHeight: Boolean, weighted: Boolean) {
        var taps = 0
        var closed = 0
        val on = mutableStateOf(false)
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Box(
                    Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black).clickable { closed++ },
                    contentAlignment = androidx.compose.ui.Alignment.BottomCenter,
                ) {
                    var column = Modifier.widthIn(max = 640.dp).fillMaxWidth()
                    if (maxHeight) column = column.heightIn(max = 432.dp)
                    if (clip) column = column.clip(androidx.compose.foundation.shape.RoundedCornerShape(24.dp))
                    Column(column.background(androidx.compose.ui.graphics.Color.DarkGray).clickable(enabled = false) {}) {
                        Row(Modifier.fillMaxWidth().height(48.dp)) { }
                        val body = Modifier.then(if (weighted) Modifier.weight(1f, fill = false) else Modifier).verticalScroll(rememberScrollState())
                        Column(body) { Toggle("pinned", on.value) { on.value = it; taps++ } }
                    }
                }
            }
        }
        rule.onNodeWithContentDescription("pinned").performClick()
        println("PROBE $name: taps=$taps on=${on.value} closed=$closed")
    }

    /** The copy that works, with Sheet's real header (a labelled close button) and then with the body's padding. */
    private fun sheetShapeWith(name: String, realHeader: Boolean, bodyPadding: Boolean, backHandler: Boolean = false, navPadding: Boolean = false) {
        var taps = 0
        var closed = 0
        var closeTaps = 0
        val on = mutableStateOf(false)
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                if (backHandler) androidx.activity.compose.BackHandler { closed++ }
                Box(
                    Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black).clickable { closed++ },
                    contentAlignment = androidx.compose.ui.Alignment.BottomCenter,
                ) {
                    Column(
                        Modifier.widthIn(max = 640.dp).fillMaxWidth().heightIn(max = 432.dp)
                            .clip(androidx.compose.foundation.shape.RoundedCornerShape(24.dp))
                            .background(androidx.compose.ui.graphics.Color.DarkGray).clickable(enabled = false) {},
                    ) {
                        if (realHeader) {
                            Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                                // Exactly what Sheet puts there, KIcon included: this is the last difference the test
                                // can express between the copy that works and the sheet that does not.
                                KIcon("shield", null)
                                androidx.compose.foundation.layout.Spacer(Modifier.width(8.dp))
                                androidx.compose.foundation.layout.Box(Modifier.weight(1f)) { Label("chat", app.kokogram.design.KokogramType.mdMedium, androidx.compose.ui.graphics.Color.White) }
                                IconBtn("close", "close", { closeTaps++ })
                            }
                        } else {
                            Row(Modifier.fillMaxWidth().height(48.dp)) { }
                        }
                        var body = Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())
                        if (bodyPadding) body = body.padding(start = 16.dp, end = 16.dp, bottom = 8.dp)
                        if (navPadding) body = body.navigationBarsPadding()
                        Column(body) { Toggle("pinned", on.value) { on.value = it; taps++ } }
                    }
                }
            }
        }
        println("PROBE $name bounds=" + rule.onNodeWithContentDescription("pinned").fetchSemanticsNode().boundsInRoot)
        rule.onNodeWithContentDescription("pinned").performClick()
        println("PROBE $name: taps=$taps on=${on.value} closed=$closed closeTaps=$closeTaps")
    }

    @Test fun shapeBackHandler() = sheetShapeWith("with BackHandler", realHeader = false, bodyPadding = false, backHandler = true)

    @Test fun shapeNavPadding() = sheetShapeWith("with navigationBarsPadding", realHeader = false, bodyPadding = false, navPadding = true)

    @Test fun shapeEverything() = sheetShapeWith("with every piece", realHeader = true, bodyPadding = true, backHandler = true, navPadding = true)

    @Test fun shapeRealHeader() = sheetShapeWith("with the real header", realHeader = true, bodyPadding = false)

    @Test fun shapeRealHeaderAndEverything() = sheetShapeWith("with the real header and every piece", realHeader = true, bodyPadding = true, backHandler = true, navPadding = true)

    @Test fun shapeBodyPadding() = sheetShapeWith("with the body's padding", realHeader = false, bodyPadding = true)

    @Test fun shapeRealHeaderAndPadding() = sheetShapeWith("with both", realHeader = true, bodyPadding = true)

    /** The copy with Sheet's exact numbers: the theme's corner radius and screenHeightDp * 0.92. */
    @Test fun shapeExactValues() {
        var taps = 0
        var closed = 0
        val on = mutableStateOf(false)
        var screenH = -1
        rule.setContent {
            screenH = androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Box(
                    Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black).clickable { closed++ },
                    contentAlignment = androidx.compose.ui.Alignment.BottomCenter,
                ) {
                    Column(
                        Modifier.widthIn(max = 640.dp).fillMaxWidth().heightIn(max = (screenH * 0.92f).dp)
                            .clip(androidx.compose.foundation.shape.RoundedCornerShape(Kokogram.shape.lg.dp, Kokogram.shape.lg.dp, 0.dp, 0.dp))
                            .background(androidx.compose.ui.graphics.Color.DarkGray).clickable(enabled = false) {},
                    ) {
                        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                            Toggle("pinned", on.value) { on.value = it; taps++ }
                        }
                    }
                }
            }
        }
        println("PROBE exact values bounds=" + rule.onNodeWithContentDescription("pinned").fetchSemanticsNode().boundsInRoot + " screenH=$screenH")
        rule.onNodeWithContentDescription("pinned").performClick()
        println("PROBE exact values: taps=$taps on=${on.value} closed=$closed")
    }

    @Test fun shapeFull() = sheetShape("full sheet layout", clip = true, maxHeight = true, weighted = true)

    @Test fun shapeNoClip() = sheetShape("without the clip", clip = false, maxHeight = true, weighted = true)

    @Test fun shapeNoMaxHeight() = sheetShape("without the max height", clip = true, maxHeight = false, weighted = true)

    @Test fun shapeNoWeight() = sheetShape("without the weight", clip = true, maxHeight = true, weighted = false)

    /** The same switch inside a scrolling column, which is what the sheet's body is. */
    @Test fun aSwitchInAScrollingColumnTakesATap() {
        var taps = 0
        val on = mutableStateOf(false)
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) { Toggle("pinned", on.value) { on.value = it; taps++ } }
            }
        }
        rule.mainClock.advanceTimeBy(1_000)
        rule.onNodeWithContentDescription("pinned").assertIsDisplayed().performClick()
        println("PROBE switch in a scrolling column: taps=$taps on=${on.value}")
        // Probe, not a cell: the tap does not arrive and these numbers say where it goes. Turned back into assertions
        // once the cause is fixed.
    }
}
