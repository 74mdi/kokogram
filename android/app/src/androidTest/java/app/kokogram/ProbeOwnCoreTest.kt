package app.kokogram

import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import java.io.File

/**
 * The second half of the probe: the same hosted screens, but over a core the test opens itself.
 *
 * If `ProbeAppCoreTest` comes up and this one does not, a core of its own is what the peer case could not survive.
 */
@RunWith(AndroidJUnit4::class)
class ProbeOwnCoreTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun theAppComesUpOverACoreOfItsOwn() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val core = KokogramCore.open(File(app.cacheDir, "probe-own-core").apply { deleteRecursively(); mkdirs() }.path, false)
        try {
            val model = Model(app, core)
            rule.setContent { KokogramApp(model) }
            rule.waitUntil(20_000) { rule.onAllNodesWithText("kokogram").fetchSemanticsNodes().isNotEmpty() }
        } finally {
            core.close()
        }
    }
}
