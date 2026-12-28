package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The dot in a chat header, which used to be this phone's own connection drawn beside the other person's name.
 *
 * That is the defect this covers: a direct message with someone whose app was closed read "online", because the header
 * asked whether this device had a connection rather than whether the other person was there. The core knows the peer's
 * presence, so the header asks it now, and says nothing when nothing is known.
 */
class PresenceDotTest {
    @Test
    fun aPeerWhoIsNotThereGetsNoDotEvenWhenThisPhoneIsConnected() {
        assertNull(
            "the phone being connected says nothing about the other person",
            presenceDot(localOnline = true, isDm = true, peerOnline = false),
        )
    }

    @Test
    fun aPeerWhoIsThereReadsOnline() {
        val dot = presenceDot(localOnline = true, isDm = true, peerOnline = true)
        assertEquals(Presence.Here, dot)
        assertEquals("online", dot?.description)
        assertTrue("a peer who is there is the good case", dot?.ok == true)
    }

    @Test
    fun beingOfflineIsSaidAsThisPhonesOwnState() {
        val dot = presenceDot(localOnline = false, isDm = true, peerOnline = false)
        assertEquals(Presence.Offline, dot)
        // The words matter: "offline" beside someone's name is a claim about them. This one says whose it is.
        assertTrue(dot?.description?.contains("you are offline") == true)
        assertEquals(false, dot?.ok)
    }

    @Test
    fun aGroupHasNoPresenceDotToGive() {
        assertNull("a group is not one person who can be online", presenceDot(localOnline = true, isDm = false, peerOnline = true))
        assertNull(presenceDot(localOnline = true, isDm = null, peerOnline = true))
    }

    @Test
    fun beingOfflineOutranksAnythingKnownAboutThePeer() {
        // Offline is the state a person has to act on - their message is waiting - so it is the one shown.
        assertEquals(Presence.Offline, presenceDot(localOnline = false, isDm = true, peerOnline = true))
    }
}
