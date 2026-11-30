package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdaterTest {
    @Test fun versionsCompareNumerically() {
        assertTrue(Updater.newer("v4.2.5", "4.2.4"))
        assertTrue(Updater.newer("v4.10.0", "4.9.9"))
        assertTrue(Updater.newer("v5", "4.9.9"))
        assertFalse(Updater.newer("v4.2.4", "4.2.4"))
        assertFalse(Updater.newer("v4.2.3", "4.2.4"))
        assertFalse(Updater.newer("v4.2", "4.2.0"))
    }

    @Test fun hashIsReadFromTheSumsFile() {
        val sums = "AAA111  kokogram-4.2.5.deb\nbbb222 *app-release.apk\nccc333  other\n"
        assertEquals("bbb222", Updater.hashFor(sums, "app-release.apk"))
        assertNull(Updater.hashFor(sums, "missing.apk"))
    }
}
