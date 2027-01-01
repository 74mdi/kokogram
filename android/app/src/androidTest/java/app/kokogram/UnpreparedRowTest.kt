package app.kokogram

import android.app.Application
import android.database.sqlite.SQLiteDatabase
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * The row for a message this file has no record of preparing, on a real emulator: it says so, it offers a discard, and the
 * discard takes it away.
 *
 * The state is written into the app's own cache database, which is the file the core reads - not into a copy, and not into
 * the model's list. What it cannot do while the app is online is stay there: the queue retries a row it could not prepare,
 * and a retry records the reason the row is waiting for, which outranks this state. So the scene takes the emulator's network
 * away first, through the instrumentation's own shell, and puts it back at the end. That is the same lever the browser scene
 * pulls by stopping its server, and for the same reason: a state that only exists while nothing is flushing has to be held
 * still to be photographed.
 *
 * A row from an older file - one that says nothing about a preparation - is not photographed here, and the reason is worth
 * writing down: online, the queue prepares and sends it within the same tick, and offline it reads "waiting for the
 * connection", which is a different true sentence. That mapping is asserted without a screen in PendingRowTest, and it is
 * photographed on iOS, where the fixture can hold the row still.
 */
@RunWith(AndroidJUnit4::class)
class UnpreparedRowTest {
    @get:Rule
    val rule = createComposeRule()

    private fun setRowState(app: Application, prep: String) {
        // The path App.kt gives the core: filesDir/kokogram. The core holds its own connection, so the write waits for it.
        val path = File(app.filesDir, "kokogram/kokogram-cache.db").path
        val db = SQLiteDatabase.openDatabase(path, null, SQLiteDatabase.OPEN_READWRITE)
        try {
            // A pragma is a query, not a statement: execSQL refuses it ("Queries can be performed using SQLiteDatabase query
            // or rawQuery methods only"), which is how the first run that compiled failed.
            db.rawQuery("PRAGMA busy_timeout = 5000", null).use { it.moveToFirst() }
            // The waiting reason goes with it: a reason outranks this state on every client, so a row that keeps one is not
            // in the state this scene is about.
            db.execSQL("UPDATE outbox SET prep=?, waiting=NULL WHERE kind='msg'", arrayOf(prep))
            val c = db.rawQuery("SELECT count(*) FROM outbox WHERE kind='msg' AND prep=?", arrayOf(prep))
            val n = if (c.moveToFirst()) c.getInt(0) else -1
            c.close()
            check(n > 0) { "the row was not written: $n rows say prep=$prep, so this scene would photograph nothing" }
        } finally {
            db.close()
        }
    }

    @Test
    fun aRowThisFileCouldNotConfirmSaysSoAndTheDiscardTakesItAway() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "ur$stamp"
        val other = "ud$stamp"
        val model = Model(app)
        rule.setContent { KokogramApp(model) }

        rule.waitForText("kokogram", 20_000)
        rule.onNodeWithContentDescription("server").performTextReplacement(server)
        rule.onNodeWithContentDescription("username").performTextReplacement(me)
        rule.onNodeWithContentDescription("password").performTextReplacement("password123")
        rule.onNodeWithText("register").performClick()
        rule.waitForText("save your recovery phrase")
        rule.onNodeWithContentDescription("I saved my recovery phrase").performClick()
        rule.onNodeWithText("continue").performClick()
        rule.waitForText("notes to self")

        registerOnly(server, other)
        model.startChat(other)
        rule.waitUntil(20_000) { model.chatId != null }
        rule.waitUntil(20_000) { rule.onAllNodesWithText(other).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(other)[0].performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().isNotEmpty() }

        rule.onNode(hasSetTextAction()).performTextInput("queued before the seal $stamp")
        rule.waitForIdle()
        rule.onNodeWithContentDescription("send").performClick()
        rule.waitForIdle()
        // The state first: the core has to have decided there is nothing to send to before anything is written.
        rule.waitUntil(120_000) { model.waiting(model.chatId ?: 0L).isNotEmpty() }

        // Nothing may flush while the row is on screen, or the retry records a reason and this state is gone.
        val ui = InstrumentationRegistry.getInstrumentation().uiAutomation
        ui.executeShellCommand("svc wifi disable").close()
        ui.executeShellCommand("svc data disable").close()
        try {
            rule.waitUntil(60_000) { !model.online }
            setRowState(app, "unprepared")
            rule.runOnIdle { model.open(model.chatId) }
            rule.waitForText(PendingRow.unprepared, 30_000)
            assertTrue("the row offered no discard", rule.onAllNodesWithText("discard").fetchSemanticsNodes().isNotEmpty())
            rule.shot("unprepared-row-shown-$stamp", "kokogram-shot-unprepared")

            rule.onAllNodesWithText("discard")[0].performClick()
            rule.waitForIdle()
            rule.waitUntil(30_000) { rule.onAllNodesWithText(PendingRow.unprepared).fetchSemanticsNodes().isEmpty() }
            assertFalse(
                "the row was still there after discard",
                rule.onAllNodesWithText(PendingRow.unprepared).fetchSemanticsNodes().isNotEmpty(),
            )
            rule.shot("unprepared-row-discarded-$stamp", "kokogram-shot-unprepared-done")
        } finally {
            ui.executeShellCommand("svc wifi enable").close()
            ui.executeShellCommand("svc data enable").close()
        }
    }
}
