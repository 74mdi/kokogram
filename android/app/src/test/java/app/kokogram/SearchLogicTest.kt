package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The search result rules: the marked word and the window around it. Asserted by shape - the parts rebuild the
 * original, the marks are exactly the occurrences - so a change of wording or length in the copy cannot break them.
 */
class SearchLogicTest {
    @Test fun thePartsRebuildTheWholeMessage() {
        val text = "did the notification ask? Notification again"
        assertEquals(text, searchParts(text, "notification").joinToString("") { it.text })
    }

    @Test fun everyOccurrenceIsMarkedWhateverTheCase() {
        val marks = searchParts("Notification, notification and NOTIFICATION", "notification").filter { it.hit }
        assertEquals(3, marks.size)
        assertTrue(marks.all { it.text.equals("notification", ignoreCase = true) })
    }

    @Test fun anEmptyQueryMarksNothing() {
        val parts = searchParts("hello", "   ")
        assertEquals(1, parts.size)
        assertEquals(false, parts.single().hit)
    }

    @Test fun aLongMessageIsWindowedAroundTheMatch() {
        val long = "x".repeat(400) + " needle " + "y".repeat(400)
        val cut = searchWindow(long, "needle", 60)
        assertTrue(cut.contains("needle"))
        assertTrue("the window is shorter than the message", cut.length < long.length)
        assertTrue("a cut at the front is marked as cut", cut.startsWith("..."))
    }

    @Test fun aShortMessageIsLeftWhole() {
        assertEquals("a needle here", searchWindow("a needle here", "needle", 60))
    }
}
