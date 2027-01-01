package app.kokogram

import android.content.ContentValues
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Environment
import android.provider.MediaStore
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.kokogram_ffi.KokogramCore
import java.io.ByteArrayOutputStream

/**
 * A picture sent from this app and drawn in the thread, with the other account receiving it.
 *
 * `docs/features.md` called this "compile" on Android: the composer offers a picture button, `Model.sendPicture` reads the
 * picked file and hands it to the core, and the message row asks the core for the picture to draw. Nothing had ever driven
 * the three of them together. This does, with a real PNG this test makes rather than a fixture on disk: the file goes into
 * the device's Pictures collection, the app's own send path reads it back through its content uri, and the picture has to
 * arrive in the other account's core as well - a picture that only appears on the phone that sent it is a local echo.
 *
 * The system picker itself is not driven: it is Android's own file chooser, and what a person's choice does is call
 * `Model.sendPicture` with a content uri, which is exactly what this does. That limit is in the features row rather than
 * implied away.
 */
@RunWith(AndroidJUnit4::class)
class PictureRowTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun aPictureIsSentDrawnAndReceived() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "pi$stamp"
        val other = "px$stamp"
        val caption = "a picture $stamp"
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
        val alice = KokogramCore.open(null, false)
        val aliceChat = runBlocking {
            alice.signIn(server, other, "password123", false, "second")
            alice.`openChat`(me)
        }

        model.startChat(other)
        rule.waitUntil(20_000) { model.chatId != null }
        rule.waitUntil(20_000) { rule.onAllNodesWithText(other).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(other)[0].performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().isNotEmpty() }

        val uri = aPictureOnTheDevice("kokogram-picture-$stamp")
        model.sendPicture(uri, caption)

        // The row, the caption, and the picture the row draws - three facts, not one: a message that exists with no picture
        // behind it would pass a check that only looked for the words.
        val deadline = System.currentTimeMillis() + 60_000
        var drawn = false
        while (System.currentTimeMillis() < deadline && !drawn) {
            val row = model.messages.firstOrNull { it.content.contains(caption) }
            drawn = row != null && row.id > 0 && model.picture(row.id) != null
            if (!drawn) Thread.sleep(500)
        }
        assertTrue("the picture never reached the thread with its caption", drawn)
        rule.waitForIdle()
        rule.shot("picture-sent-$stamp", "kokogram-shot-picture")

        // And the other account has it: the same bytes, in a core on a different device.
        var received = false
        val until = System.currentTimeMillis() + 60_000
        while (System.currentTimeMillis() < until && !received) {
            received = alice.`cached`(aliceChat, null, 50u).any { it.content.contains(caption) && alice.picture(it.id) != null }
            if (!received) Thread.sleep(500)
        }
        assertTrue("the other account never received the picture; a picture only this phone can see is a local echo", received)
        alice.close()
    }

    /** A real PNG in the Pictures collection, so the app reads it back through a content uri the way a picked file is read. */
    private fun aPictureOnTheDevice(name: String): android.net.Uri {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val bmp = Bitmap.createBitmap(96, 96, Bitmap.Config.ARGB_8888)
        bmp.eraseColor(Color.rgb(32, 96, 160))
        val bytes = ByteArrayOutputStream().use { out ->
            bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            out.toByteArray()
        }
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "$name.png")
            put(MediaStore.Images.Media.MIME_TYPE, "image/png")
            put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/kokogram-shots")
        }
        val uri = ctx.contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            ?: throw AssertionError("the device refused to hold a test picture, so there was nothing to send")
        ctx.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
        return uri
    }
}
