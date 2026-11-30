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

/** Fit a preview to the message column without depending on the bitmap's density. */
internal fun picturePreviewSize(width: Int, height: Int, available: Float): Pair<Float, Float> {
    val w = width.coerceAtLeast(1).toFloat()
    val h = height.coerceAtLeast(1).toFloat()
    val scale = minOf(available.coerceAtLeast(1f).coerceAtMost(320f) / w, 280f / h)
    return w * scale to h * scale
}

/** The picture sent with a message, drawn under its caption. A caption that is only the "[image]" placeholder is not shown by the caller. */
@Composable
fun MessagePicture(m: Model, messageId: Long, author: String) {
    val picture = remember(messageId) { if (messageId > 0) m.picture(messageId) else null } ?: return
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
        val (width, height) = picturePreviewSize(bitmap.width, bitmap.height, maxWidth.value)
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

/** Whether a message carries a picture, so the placeholder caption can be dropped. */
fun hasPicture(m: Model, messageId: Long): Boolean = messageId > 0 && m.picture(messageId) != null

/** A round profile picture, with a quiet initial fallback so the profile row never collapses. */
@Composable
fun Avatar(m: Model, name: String, size: Dp = 20.dp) {
    val bitmap = remember(name, m.state) { m.avatar(name)?.let(::decode) }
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
