package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CrashGuardTest {
    private class Mem : GuardStore { override var strikes = 0; override var pending = false }

    @Test fun healthyLaunchesNeverRecover() {
        val m = Mem()
        repeat(5) { assertEquals(Recovery.NONE, CrashGuard(m).begin()); CrashGuard(m).stable() }
        assertEquals(Recovery.NONE, CrashGuard(m).begin())
    }

    @Test fun repeatedStartupCrashesEscalate() {
        val m = Mem()
        assertEquals(Recovery.NONE, CrashGuard(m).begin())
        assertEquals(Recovery.NONE, CrashGuard(m).begin())
        assertEquals(Recovery.CACHE, CrashGuard(m).begin())
        assertEquals(Recovery.CACHE, CrashGuard(m).begin())
        assertEquals(Recovery.SESSION, CrashGuard(m).begin())
    }

    @Test fun stableLaunchClearsTheCount() {
        val m = Mem()
        CrashGuard(m).begin(); CrashGuard(m).begin()
        CrashGuard(m).stable()
        assertEquals(Recovery.NONE, CrashGuard(m).begin())
        assertEquals(0, m.strikes)
    }

    @Test fun sessionRecoveryStartsTheCountOver() {
        val m = Mem()
        repeat(5) { CrashGuard(m).begin() }
        assertEquals(0, m.strikes)
        assertNull(CrashGuard.message(Recovery.NONE))
    }
}
