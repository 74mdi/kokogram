package app.kokogram

import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType
import app.kokogram.design.KokogramTokens
import app.kokogram.design.kokogramIcon
import java.util.concurrent.ConcurrentHashMap

private val icons = ConcurrentHashMap<String, ImageVector>()

/** Row, field and button height on this client. The user asked for a compact layout, so it is below the 48dp guideline. */
val COMPACT = 40.dp

/** The shared line icons from design/icons, built once per name. */
fun icon(name: String): ImageVector = icons.getOrPut(name) { kokogramIcon(name) }

@Composable
fun KIcon(name: String, desc: String?, modifier: Modifier = Modifier, tint: Color = Kokogram.colors.ink2, size: Dp = KokogramTokens.SIZE_ICON.dp) {
    Image(icon(name), desc, modifier.size(size), colorFilter = ColorFilter.tint(tint))
}

/** An icon button with a 44dp hit area around the 18dp icon. Always has a description for TalkBack. */
@Composable
fun IconBtn(name: String, desc: String, onClick: () -> Unit, modifier: Modifier = Modifier, tint: Color = Kokogram.colors.ink2, enabled: Boolean = true) {
    Box(
        modifier.size(44.dp).clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { KIcon(name, desc, tint = tint) }
}

@Composable
fun KText(text: String, style: androidx.compose.ui.text.TextStyle, color: Color, modifier: Modifier = Modifier, maxLines: Int = Int.MAX_VALUE) {
    androidx.compose.foundation.text.BasicText(text, modifier, style.copy(color = color), maxLines = maxLines, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
}

/** A small dot: green when the user is online, grey when not. Not the connection state, that is the dot in the drawer footer. */
@Composable
fun PresenceDot(online: Boolean) {
    val c = Kokogram.colors
    Box(Modifier.size(8.dp).clip(CircleShape).background(if (online) c.ok else c.ink3).semantics { contentDescription = if (online) "online" else "offline" })
}

/**
 * One dismissible line above a screen: what the app has to say that is not a chat.
 *
 * It is drawn here rather than in either screen because both the chat and the chat list show it, and a notice a person
 * can only find on a screen they have not opened yet is a notice they will not read.
 */
@Composable
fun NoticeLine(text: String, onClose: () -> Unit) {
    val c = Kokogram.colors
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 8.dp).clip(RoundedCornerShape(Kokogram.shape.md.dp))
            .background(c.surface2).padding(start = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KText(text, KokogramType.sm, c.ink, Modifier.weight(1f).padding(vertical = 8.dp))
        IconBtn("close", "dismiss", onClose)
    }
}
