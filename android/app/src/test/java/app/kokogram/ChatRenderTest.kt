package app.kokogram

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import app.kokogram.design.KokogramTheme
import app.kokogram.design.ShapeName
import app.kokogram.design.ThemeName
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.kokogram_ffi.FfiMessage
import java.io.File
import java.time.format.DateTimeFormatter

/**
 * Draws the real chat row, with the read marker set, to a PNG.
 *
 * This is a render, not a capture from a device: Robolectric draws the actual composable with its
 * real layout and colours on the JVM, and the PNG lands in `app/build/renders` for CI to publish.
 * The model is null because a Model needs the app's App and the native core, which cannot load
 * here; with no model the row simply has no pictures to look up.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class ChatRenderTest {
    @get:Rule val rule = createComposeRule()

    private fun message(id: Long, author: String, content: String) = FfiMessage(
        id = id, chatId = 1, author = author, clientId = "client-$id", content = content,
        replyTo = null, created = 1_765_000_000L, edited = null, deleted = false,
    )

    private fun render(name: String, rows: List<MsgRow>, me: String, peerRead: Long?) {
        val clock = DateTimeFormatter.ofPattern("HH:mm").withZone(java.time.ZoneId.of("UTC"))
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxWidth()) {
                    for (r in rows) {
                        MessageItem(null, peerRead, r, rows, me, null, false, 8f, 1f, clock, onQuote = {},
                            actions = MsgActions(r.msg, me, {}, {}, {}))
                    }
                }
            }
        }
        // Nothing here animates, but the test clock must not wait on frames it will never see settle.
        rule.mainClock.autoAdvance = false
        val bitmap = rule.onRoot().captureToImage().asAndroidBitmap()
        val dir = File(System.getProperty("kokogram.render.dir") ?: "build/renders").apply { mkdirs() }
        val out = File(dir, "$name.png")
        out.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
        assertTrue("$name was not written", out.length() > 0L)
    }

    @Test fun yourOwnMessageReadByTheOtherPersonCarriesTheMarker() {
        val theirs = MsgRow(message(1, "sam", "did the notes land?"), null, false)
        val mine = MsgRow(message(2, "nadia", "they did, thank you"), null, false)
        render("chat-read", listOf(theirs, mine), "nadia", 2L)
    }
}
