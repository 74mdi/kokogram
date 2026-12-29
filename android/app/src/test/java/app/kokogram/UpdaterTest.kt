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

    // The sums a release actually publishes, copied in shape from v0.12.9's own file.
    private val realSums = """
        8883d1ca  kokogram-0.12.9-1.x86_64.rpm
        a8e99c36  kokogram-0.12.9-android-arm64.apk
        380a6d23  kokogram-0.12.9-x86_64.AppImage
        0cb72586  kokogram_0.12.9_amd64.deb
    """.trimIndent()

    @Test fun theApkIsFoundByNameInTheReleaseRatherThanAssumed() {
        // The defect this covers: the app looked for "app-release.apk", which no release has ever shipped, so the check
        // always failed and the app could never update itself. The name carries the version and has to be read.
        assertEquals("kokogram-0.12.9-android-arm64.apk", Updater.apkIn(realSums))
        assertEquals(
            "and the hash found for it is the apk's own",
            "a8e99c36",
            Updater.hashFor(realSums, Updater.apkIn(realSums)!!),
        )
        assertNull("a release with no Android build says so rather than guessing", Updater.apkIn("1111  kokogram-1.0-x86_64.AppImage"))
        assertNull(
            "and the constant the app used to look for is in no release at all, which is why updating never worked",
            Updater.hashFor(realSums, "app-release.apk"),
        )
    }

    @Test fun aFailureSaysWhatAPersonCanActOnAndOffersRetryOnlyWhenItCanHelp() {
        val none = Updater.failure(java.io.IOException("this release has no Android build"))
        assertEquals("this release has no Android app to install yet", none.text)
        assertFalse("trying again cannot conjure a build that is not there", none.retryable)
        val mismatch = Updater.failure(java.io.IOException("checksum mismatch, file discarded"))
        assertTrue("a download that went wrong can be tried again", mismatch.retryable)
        val offline = Updater.failure(java.net.UnknownHostException("github.com"))
        assertTrue(offline.retryable)
        assertEquals("could not reach the update server", offline.text)
    }

    @Test fun hashIsReadFromTheSumsFile() {
        val sums = "AAA111  kokogram-4.2.5.deb\nbbb222 *app-release.apk\nccc333  other\n"
        assertEquals("bbb222", Updater.hashFor(sums, "app-release.apk"))
        assertNull(Updater.hashFor(sums, "missing.apk"))
    }
}
