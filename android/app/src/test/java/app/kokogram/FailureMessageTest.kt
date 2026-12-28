package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What the app says when a call fails.
 *
 * This exists because a failure was stored as `e.message`, which is null for an exception thrown without one - so a
 * model call could fail, write nothing, and leave the app's `error` reading null, which is exactly what a success looks
 * like. That cost a day of probes on the pin switch, and the shape of it is worth a test of its own: a failure that
 * cannot be told apart from a success is worse than a failure with a bad message.
 */
class FailureMessageTest {
    @Test
    fun aMessageIsUsedAsItIs() {
        assertEquals("the server is down", describeFailure(RuntimeException("the server is down")))
    }

    @Test
    fun theServersReasonPrefixIsDropped() {
        // The core hands back the server's own wording, prefixed; the prefix is noise on a screen.
        assertEquals("not your chat", describeFailure(RuntimeException("reason=not your chat")))
    }

    @Test
    fun anExceptionWithNoMessageStillSaysSomething() {
        val described = describeFailure(RuntimeException())
        assertFalse("a failure never describes itself as nothing", described.isBlank())
        assertEquals("and it names the kind of failure", "RuntimeException with no message", described)
    }

    @Test
    fun anEmptyMessageIsTreatedAsNoMessage() {
        val described = describeFailure(IllegalStateException(""))
        assertTrue("an empty message is not a message", described.endsWith("with no message"))
    }
}
