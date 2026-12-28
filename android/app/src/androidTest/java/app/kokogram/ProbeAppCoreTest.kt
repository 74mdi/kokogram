package app.kokogram

import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * A probe, not a cell: does hosting the app's screens come up at all in a class of its own, over the app's own core?
 *
 * The peer case could not get a composition twice, and the two candidates are a core of its own and the class running
 * after another compose class. This answers the first half; `ProbeOwnCoreTest` answers the second. Both are deleted
 * once they have said what they have to say.
 */
@RunWith(AndroidJUnit4::class)
class ProbeAppCoreTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun theAppComesUpOverTheAppsOwnCore() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val model = Model(app)
        rule.setContent { KokogramApp(model) }
        rule.waitUntil(20_000) { rule.onAllNodesWithText("kokogram").fetchSemanticsNodes().isNotEmpty() }
    }
}
