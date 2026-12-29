package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** A notice shown once per device, and never when there is nothing to be told about. */
class OtherDeviceNoticeTest {
    @Test
    fun aNewDeviceOnAnAccountWithAnotherOneIsToldOnce() {
        assertEquals(OTHER_DEVICE_NOTICE, otherDeviceNotice(others = 1, alreadyTold = false))
        assertEquals(OTHER_DEVICE_NOTICE, otherDeviceNotice(others = 3, alreadyTold = false))
        assertNull("told once is told once", otherDeviceNotice(others = 1, alreadyTold = true))
    }

    @Test
    fun aDeviceThatIsAloneIsToldNothing() {
        assertNull(otherDeviceNotice(others = 0, alreadyTold = false))
    }

    @Test
    fun theNoticeSaysWhatActuallyHappensToTheMessages() {
        assertEquals(true, OTHER_DEVICE_NOTICE.contains("not copied here"))
        assertEquals(false, OTHER_DEVICE_NOTICE.contains("lost"))
    }
}
