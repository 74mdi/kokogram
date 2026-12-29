package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The ongoing notification is a claim about the connection, so the words have to change when the connection does. This
 * covers the words; that the service swaps them on the core's events is wiring no JVM test here reaches.
 */
class ConnectionTextTest {
    @Test
    fun theConnectedTextSaysSo() {
        assertEquals("Connected for messages", connectionText(true))
    }

    @Test
    fun theDisconnectedTextDoesNotClaimAConnection() {
        val text = connectionText(false)
        assertFalse("a phone with no socket must not say it is connected: $text", text.contains("Connected for messages"))
        assertTrue("it should say what happens to messages: $text", text.contains("messages arrive", ignoreCase = true))
    }
}
