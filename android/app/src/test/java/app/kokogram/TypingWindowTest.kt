package app.kokogram

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * How long "someone is typing" stays on screen, and the defect this covers: Android cleared it after three seconds,
 * which is exactly the spacing the core puts between typing frames. A person typing continuously sends a frame at most
 * every three seconds, so the line expired just before the next frame arrived and dropped out while they were still
 * typing - the screen saying nobody is typing when somebody is. The web, the desktop and iOS used five seconds all along.
 */
class TypingWindowTest {
    @Test
    fun aLineSurvivesTheGapBetweenFrames() {
        assertTrue(
            "the core spaces typing frames three seconds apart, so a line 3.2s old is still true",
            typingShown(lastFrameMs = 1_000, nowMs = 4_200),
        )
    }

    @Test
    fun aLineGoesAwayOnceTheWindowHasPassed() {
        assertFalse(typingShown(lastFrameMs = 1_000, nowMs = 6_000))
        assertFalse(typingShown(lastFrameMs = 1_000, nowMs = 20_000))
    }

    @Test
    fun theWindowOutlivesTheFrameSpacing() {
        assertTrue("a window of three seconds or less would blink the line off between frames", TYPING_WINDOW_MS > 3_000L)
    }
}
