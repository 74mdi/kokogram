package app.kokogram

import android.Manifest
import android.content.ContentValues
import android.content.Context
import android.graphics.BitmapFactory
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType
import uniffi.kokogram_ffi.FfiPicture

/** What the web client puts in a message that is only a picture. */
const val IMAGE_PLACEHOLDER = "[image]"

private fun decode(p: FfiPicture): ImageBitmap? = BitmapFactory.decodeByteArray(p.bytes, 0, p.bytes.size)?.asImageBitmap()

/** The picture of a message, decoded for a small square in the chat list. Null when it has none. */
fun pictureThumb(m: Model, messageId: Long): ImageBitmap? = m.picture(messageId)?.let(::decode)

private fun savePicture(ctx: Context, picture: FfiPicture): String {
    val values = ContentValues().apply {
        put(MediaStore.Images.Media.DISPLAY_NAME, "kokogram-${System.currentTimeMillis()}.jpg")
        put(MediaStore.Images.Media.MIME_TYPE, picture.mime)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/Kokogram")
    }
    val uri = ctx.contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: error("Could not create an image in Photos")
    try {
        ctx.contentResolver.openOutputStream(uri)?.use { it.write(picture.bytes) } ?: error("Could not open the image in Photos")
        return "saved to Photos"
    } catch (e: Exception) {
        ctx.contentResolver.delete(uri, null, null)
        throw e
    }
}

/**
 * Fit a preview to the message column. The box is a cap, not a fill: a picture is never drawn larger than its own size.
 *
 * `density` is the screen's, and it is what turns a bitmap's pixels into the dp this returns. A PNG with no density metadata
 * decodes at the device's density, so 96 pixels on a 3x screen is 32 dp and is drawn at 32 dp - the same 96 pixels, one to
 * one. Without that division a 96 pixel picture would be drawn 96 dp, which is 288 pixels on that screen: an upscale dressed
 * up as the picture's own size.
 *
 * The old rule scaled small pictures up to fill the box, so a 24 pixel thumbnail was drawn 28 times its own pixels. That is
 * slop with a straight face, and it is the same rule on all three clients now: the smaller of its own size and the box.
 */
internal fun picturePreviewSize(width: Int, height: Int, available: Float, density: Float = 1f): Pair<Float, Float> {
    val d = if (density > 0f) density else 1f
    val w = width.coerceAtLeast(1).toFloat() / d
    val h = height.coerceAtLeast(1).toFloat() / d
    val scale = minOf(available.coerceAtLeast(1f).coerceAtMost(320f) / w, 280f / h, 1f)
    return w * scale to h * scale
}

/** The picture sent with a message, drawn under its caption. A caption that is only the "[image]" placeholder is not shown by the caller. */
@Composable
fun MessagePicture(picture: FfiPicture, author: String) {
    val bitmap = remember(picture) { decode(picture) } ?: return
    val ctx = androidx.compose.ui.platform.LocalContext.current
    var open by remember { mutableStateOf(false) }
    var saved by remember { mutableStateOf<String?>(null) }
    val save = {
        try { saved = savePicture(ctx, picture) }
        catch (e: Exception) { saved = e.message ?: "could not save image" }
    }
    val requestWrite = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted -> if (granted) save() else saved = "allow photo access to save images" }
    BoxWithConstraints(Modifier.fillMaxWidth().padding(top = 2.dp)) {
        val (width, height) = picturePreviewSize(
            bitmap.width, bitmap.height, maxWidth.value,
            androidx.compose.ui.platform.LocalDensity.current.density,
        )
        Image(
            bitmap, "open picture from $author",
            Modifier.size(width.dp, height.dp).clip(RoundedCornerShape(Kokogram.shape.sm.dp))
                .clickable(role = Role.Button, onClick = { open = true }),
            contentScale = ContentScale.Fit,
        )
    }
    if (open) androidx.compose.ui.window.Dialog(onDismissRequest = { open = false }, properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
        val c = Kokogram.colors
        Column(Modifier.fillMaxSize().background(c.scrim).padding(16.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { IconBtn("close", "close image", { open = false }) }
            Image(bitmap, "full-size picture from $author", Modifier.weight(1f).fillMaxWidth(), contentScale = ContentScale.Fit)
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.End, verticalAlignment = Alignment.CenterVertically) {
                saved?.let { KText(it, KokogramType.xs, c.ink2, Modifier.weight(1f)) }
                TextAction("download", {
                    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q && androidx.core.content.ContextCompat.checkSelfPermission(ctx, Manifest.permission.WRITE_EXTERNAL_STORAGE) != android.content.pm.PackageManager.PERMISSION_GRANTED) requestWrite.launch(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                    else save()
                }, primary = true)
            }
        }
    }
}

/** A round profile picture, with a quiet initial fallback so the profile row never collapses. */
@Composable
fun Avatar(m: Model, name: String, size: Dp = 20.dp) {
    // Keyed on the avatar tick, not on the account state: a profile picture arrives as a message, and a screen that only
    // looked at the state kept drawing the initial letter after the picture had arrived.
    val bitmap = remember(name, m.avatarTick) { m.avatar(name)?.let(::decode) }
    if (bitmap != null) {
        Image(bitmap, null, Modifier.size(size).clip(CircleShape).semantics { contentDescription = "$name's picture" }, contentScale = ContentScale.Crop)
    } else {
        Box(
            Modifier.size(size).clip(CircleShape).background(Kokogram.colors.surface2).semantics { contentDescription = "$name's picture" },
            contentAlignment = Alignment.Center,
        ) {
            KText(name.firstOrNull()?.uppercase() ?: "?", KokogramType.xs, Kokogram.colors.ink2)
        }
    }
}
