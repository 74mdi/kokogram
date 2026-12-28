package app.kokogram

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType

/** The most a display name may hold. The server and the other clients use the same number. */
const val DISPLAY_NAME_MAX = 32

/**
 * The display name field and its save control, out of `SettingsSheet` for the same reason as `Appearance.kt`: the sheet
 * needs a `Model`, and `App` cannot come up under Robolectric, so nothing inside it can be proved on the JVM.
 *
 * The field keeps no state of its own - `name` is the value and `onName` the change - so the caller owns what is typed
 * and the field owns only what a field owns: the hint when it is empty, and the limit. A paste longer than the limit is
 * cut to it rather than refused, because refusing loses the whole paste and the note under the field already promises
 * "up to 32 characters".
 */
@Composable
fun DisplayNameField(name: String, onName: (String) -> Unit, onSave: () -> Unit) {
    val c = Kokogram.colors
    Row(verticalAlignment = Alignment.CenterVertically) {
        BasicTextField(
            name, { v -> onName(v.take(DISPLAY_NAME_MAX)) },
            Modifier.weight(1f).heightIn(min = COMPACT).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.surface2)
                .padding(horizontal = 10.dp, vertical = 10.dp),
            textStyle = KokogramType.sm.copy(color = c.ink), cursorBrush = SolidColor(c.accent), singleLine = true,
            decorationBox = { inner -> Box { if (name.isEmpty()) Label("your name", KokogramType.sm, c.ink3); inner() } },
        )
        Spacer(Modifier.width(8.dp))
        Chip("save", false) { onSave() }
    }
}
