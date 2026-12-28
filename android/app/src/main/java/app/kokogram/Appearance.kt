package app.kokogram

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramTokens
import app.kokogram.design.KokogramType
import app.kokogram.design.ThemeName
import app.kokogram.design.paletteOf

/**
 * The three appearance controls of the settings screen, kept out of `SettingsSheet` and given only the value they draw
 * and the callback they call.
 *
 * The reason is the same one behind `SheetBody.kt`: `SettingsSheet` takes a `Model`, `App` cannot come up under
 * Robolectric because its preferences are encrypted with an `AndroidKeyStore` key Robolectric does not have, so nothing
 * that lives inside that sheet can be proved on the JVM. `AppearanceTest` draws these three and reads the screen.
 */

/** The themes the app offers, in the order the settings screen shows them. */
val THEMES = listOf("system", "light", "dark", "amoled", "contrast")

/** The shapes the app offers, in the order the settings screen shows them. */
val SHAPES = listOf("rounded", "sharp", "pill")

@Composable
fun ThemeChips(theme: String, onTheme: (String) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        for (t in THEMES) Chip(t, theme == t) { onTheme(t) }
    }
}

@Composable
fun ShapeChips(shape: String, onShape: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        for (s in SHAPES) Chip(s, shape == s) { onShape(s) }
    }
}

/**
 * The accent swatches and the custom colour field.
 *
 * The field keeps its own text rather than reading it back from the accent: a half-typed `#00f` is not a colour, and
 * deriving the field from the saved value would erase what the person is typing on the next recomposition.
 */
@Composable
fun AccentPicker(accent: String, onAccent: (String) -> Unit) {
    val c = Kokogram.colors
    var hex by remember { mutableStateOf(accent) }
    Row(Modifier.horizontalScroll(rememberScrollState())) {
        // With no accent saved, the swatch shows what the theme itself gives, so the row is never missing its own default.
        val auto = Kokogram.colors.accent.takeIf { accent.isEmpty() } ?: paletteOf(ThemeName.Dark).accent
        Swatch(auto, "theme default", accent.isEmpty()) { hex = ""; onAccent("") }
        for ((n, col) in KokogramTokens.ACCENTS) {
            Swatch(col, n, accent.equals(accentHex(col), true)) { hex = accentHex(col); onAccent(accentHex(col)) }
        }
    }
    val bad = hex.isNotEmpty() && parseAccent(hex) == null
    Row(verticalAlignment = Alignment.CenterVertically) {
        BasicTextField(
            hex, { v -> hex = v; parseAccent(v)?.let { onAccent(accentHex(it)) } },
            Modifier.width(120.dp).heightIn(min = COMPACT).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.surface2)
                .then(if (bad) Modifier.border(2.dp, c.danger, RoundedCornerShape(Kokogram.shape.md.dp)) else Modifier)
                .padding(horizontal = 10.dp, vertical = 10.dp),
            textStyle = KokogramType.sm.copy(color = c.ink), cursorBrush = SolidColor(c.accent), singleLine = true,
            decorationBox = { inner -> Box { if (hex.isEmpty()) Label("#rrggbb", KokogramType.sm, c.ink3); inner() } },
        )
        Spacer(Modifier.width(8.dp))
        Label(if (bad) "use six hex digits" else "custom color", KokogramType.xs, if (bad) c.danger else c.ink3)
    }
}
