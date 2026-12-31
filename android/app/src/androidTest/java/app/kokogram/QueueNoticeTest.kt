package app.kokogram

import android.database.sqlite.SQLiteDatabase
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The line a device shows when it cannot confirm its queue is sealed at rest.
 *
 * The state is built, not assumed: a queued message written the way a build before the seal wrote it, and a trigger that
 * refuses the rewrite, so the open cannot do its work. That is the one condition the notice exists for - the person is
 * holding message text in a file anything on the device can read, and before this line nothing on the screen said so.
 *
 * The line is reached the way a person reaches it: the model signs in, and the model's own sign-in path asks the core.
 * No hook was added to the app to make this pass; the fixture is written into the app's own database file from the test,
 * which is what the app's own migration would have found on a real device that came from an older build.
 *
 * What it does not prove: that the line is drawn on a screen. That is the notice bar's job and it is the same bar the
 * other notices use; this proves the app decides to say it, and says the words the other clients say.
 */
@RunWith(AndroidJUnit4::class)
class QueueNoticeTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun aQueueTheAppCannotSealSaysSo() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val name = "qn" + System.currentTimeMillis().toString().takeLast(7)
        val db = File(app.filesDir, "kokogram/kokogram-cache.db")
        assertTrue("the app has no database at $db, so there is nothing to make unsealed", db.exists())

        // What an older build left behind, and a disk that will not take the rewrite.
        SQLiteDatabase.openDatabase(db.path, null, SQLiteDatabase.OPEN_READWRITE).use { d ->
            d.execSQL(
                "INSERT INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created,failed,waiting) " +
                    "VALUES('notice-fixture',1,'msg','the words that never got sealed',NULL," +
                    "'{\"text\":\"the words that never got sealed\"}',NULL,1,0,NULL)",
            )
            d.execSQL("CREATE TRIGGER IF NOT EXISTS seal_refused BEFORE UPDATE ON outbox BEGIN SELECT RAISE(ABORT,'refused'); END")
            d.execSQL("DELETE FROM kv WHERE k='queue-sealed'")
        }
        assertFalse("the core must not vouch for a file holding text in the clear", app.core.queueSealed())

        // The path a person takes: sign in. The model asks the core as part of that, with no help from this test.
        val model = Model(app)
        rule.setContent { KokogramApp(model) }
        model.signIn(server, name, "password123", register = true)
        rule.waitUntil(30_000) { model.loggedIn }
        rule.waitForIdle()

        assertEquals("the line the person sees is the one every client says", QUEUE_UNSEALED_NOTICE, model.notice)

        // And the answer stays no when the fixture is taken away without the file being reopened: a file that cannot
        // vouch for itself is not vouched for by the absence of rows. This is the half that made the desktop drive find
        // a free page with the words still in it.
        SQLiteDatabase.openDatabase(db.path, null, SQLiteDatabase.OPEN_READWRITE).use { d ->
            d.execSQL("DROP TRIGGER IF EXISTS seal_refused")
            d.execSQL("DELETE FROM outbox WHERE client_id='notice-fixture'")
        }
        assertFalse("no reopen, no compaction, so the answer is still no", app.core.queueSealed())
    }
}
