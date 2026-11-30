package app.kokogram

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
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

/** The picture sent with a message, drawn under its caption. A caption that is only the "[image]" placeholder is not shown by the caller. */
@Composable
fun MessagePicture(m: Model, messageId: Long, author: String) {
    val bitmap = remember(messageId) { if (messageId > 0) m.picture(messageId)?.let(::decode) else null } ?: return
    Image(
        bitmap, "picture from $author", Modifier.padding(top = 2.dp).widthIn(max = 280.dp).heightIn(max = 360.dp).clip(RoundedCornerShape(Kokogram.shape.sm.dp)),
        contentScale = ContentScale.Fit,
    )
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
