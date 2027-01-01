package app.kokogram

import android.graphics.Bitmap
import android.graphics.Color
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
 * A profile picture set by the other account, drawn here, and one set here that the other account holds.
 *
 * `docs/features.md` called this "compile" on Android: `Model.setAvatar` reads a picked file and hands it to the core, and
 * `Avatar` asks the core for a name's picture. Nothing had ever driven either direction. Both directions are driven here,
 * because a client that draws someone else's picture and cannot publish its own is half a feature, and each direction fails
 * differently.
 *
 * The three assertions are the same shape as the picture scene: the bytes in the core, the picture drawn on the screen (a
 * frame, measured), and the other account holding what this one published.
 */
@RunWith(AndroidJUnit4::class)
class AvatarRowTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun aProfilePictureArrivesAndOneIsPublished() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as App
        val server = InstrumentationRegistry.getArguments().getString("serverUrl") ?: "http://10.0.2.2:18090"
        val stamp = System.currentTimeMillis().toString().takeLast(7)
        val me = "av$stamp"
        val other = "ax$stamp"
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
        runBlocking {
            alice.signIn(server, other, "password123", false, "second")
            alice.`openChat`(me)
        }

        // The chat exists before any picture is published: a profile picture travels to the people this account has a
        // conversation with, and the first version of this scene published into an account with no chats and then waited
        // ninety seconds for a picture that had nowhere to go. The failure was the scene's, not the app's.
        model.startChat(other)
        rule.waitUntil(20_000) { model.chatId != null }
        rule.waitUntil(20_000) { rule.onAllNodesWithText(other).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(other)[0].performClick()
        rule.waitUntil(20_000) { rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().isNotEmpty() }

        // They publish a picture of their own. Its colour is the marker the frame is measured with.
        val theirs = aPicture(64, 64, Color.rgb(200, 70, 30))
        runBlocking { alice.`setAvatar`(theirs) }

        // This account has to end up holding it, without being told to go and look.
        val deadline = System.currentTimeMillis() + 90_000
        var held: ByteArray? = null
        while (System.currentTimeMillis() < deadline && held == null) {
            held = model.avatar(other)?.bytes
            if (held == null) Thread.sleep(500)
        }
        assertTrue("the other account's profile picture never reached this one", held != null)

        // And it is drawn. The chat is already open; the question is whether the screen redraws when a picture lands, which
        // is why the frame comes after the bytes rather than instead of them.
        rule.waitForIdle()
        rule.shot("avatar-received-$stamp", "kokogram-shot-avatar")

        // The other direction: this account publishes one, and their core holds it.
        val mine = aPicture(64, 64, Color.rgb(40, 120, 200))
        val uri = aPictureOnTheDevice("kokogram-avatar-$stamp", mine)
        model.setAvatar(uri)
        var theirsHeld: ByteArray? = null
        val until = System.currentTimeMillis() + 90_000
        while (System.currentTimeMillis() < until && theirsHeld == null) {
            theirsHeld = alice.`avatar`(me)?.bytes
            if (theirsHeld == null) Thread.sleep(500)
        }
        assertTrue("this account's profile picture never reached the other one", theirsHeld != null)
        alice.close()
    }

    private fun aPicture(w: Int, h: Int, colour: Int): ByteArray {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        bmp.eraseColor(colour)
        return ByteArrayOutputStream().use { out ->
            bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            out.toByteArray()
        }
    }

    /** A real picture in the device's Pictures collection, so `Model.setAvatar` reads it through a content uri. */
    private fun aPictureOnTheDevice(name: String, bytes: ByteArray): android.net.Uri {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val values = android.content.ContentValues().apply {
            put(android.provider.MediaStore.Images.Media.DISPLAY_NAME, "$name.png")
            put(android.provider.MediaStore.Images.Media.MIME_TYPE, "image/png")
            put(android.provider.MediaStore.Images.Media.RELATIVE_PATH, "${android.os.Environment.DIRECTORY_PICTURES}/kokogram-shots")
        }
        val uri = ctx.contentResolver.insert(android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            ?: throw AssertionError("the device refused to hold a test picture")
        ctx.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
        return uri
    }
}
