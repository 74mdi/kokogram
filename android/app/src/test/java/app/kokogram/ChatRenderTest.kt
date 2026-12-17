package app.kokogram

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import app.kokogram.design.Kokogram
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
 * This is a render, not a capture from a device: Robolectric runs the actual composables with their
 * real layout, colours, markdown and text direction (the Rust core loads into the JVM here), and the
 * PNG lands in `app/build/renders` for CI to publish. The model is null because a Model needs the
 * app's App; with no model the row has no pictures to look up, which is the only thing it loses.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34], application = android.app.Application::class, qualifiers = "w411dp-h891dp-xhdpi")
class ChatRenderTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    private fun message(id: Long, author: String, content: String) = FfiMessage(
        id = id, chatId = 1, author = author, clientId = "client-$id", content = content,
        replyTo = null, created = 1_765_000_000L, edited = null, deleted = false,
    )

    private fun render(name: String, rows: List<MsgRow>, me: String, peerRead: Long?) {
        val clock = DateTimeFormatter.ofPattern("HH:mm").withZone(java.time.ZoneId.of("UTC"))
        rule.setContent {
            KokogramTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                Column(Modifier.fillMaxSize().background(Kokogram.colors.bg)) {
                    for (r in rows) {
                        MessageItem(null, peerRead, r, rows, me, null, false, 8f, 1f, clock, onQuote = {},
                            actions = MsgActions(r.msg, me, {}, {}, {}))
                    }
                }
            }
        }
        rule.waitForIdle()
        val view = rule.activity.window.decorView
        if (view.width == 0 || view.height == 0) {
            val w = View.MeasureSpec.makeMeasureSpec(822, View.MeasureSpec.EXACTLY)
            val h = View.MeasureSpec.makeMeasureSpec(1782, View.MeasureSpec.EXACTLY)
            view.measure(w, h)
            view.layout(0, 0, view.measuredWidth, view.measuredHeight)
        }
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(bitmap))
        // A blank bitmap would still write a PNG, so check it actually drew something.
        val seen = HashSet<Int>()
        for (x in 0 until bitmap.width step 7) for (y in 0 until bitmap.height step 7) {
            seen.add(bitmap.getPixel(x, y))
            if (seen.size > 4) break
        }
        assertTrue("$name drew nothing: ${seen.size} distinct colours", seen.size > 4)
        val dir = File(System.getProperty("kokogram.render.dir") ?: "build/renders").apply { mkdirs() }
        val out = File(dir, "$name.png")
        out.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        assertTrue("$name was not written", out.length() > 0L)
    }

    @Test fun yourOwnMessageReadByTheOtherPersonCarriesTheMarker() {
        val theirs = MsgRow(message(1, "sam", "did the notes land?"), null, false)
        val mine = MsgRow(message(2, "nadia", "they did, thank you"), null, false)
        render("chat-read", listOf(theirs, mine), "nadia", 2L)
    }
}
