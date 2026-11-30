package app.kokogram.design

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import app.kokogram.R

enum class ThemeName(val id: String) {
    Light("light"), Dark("dark"), Amoled("amoled"), Contrast("contrast");

    companion object {
        fun from(id: String?) = entries.firstOrNull { it.id == id } ?: Dark
    }
}

enum class ShapeName(val id: String) {
    Rounded("rounded"), Sharp("sharp"), Pill("pill");

    companion object {
        fun from(id: String?) = entries.firstOrNull { it.id == id } ?: Sharp
    }
}

fun paletteOf(theme: ThemeName): KokogramPalette = when (theme) {
    ThemeName.Light -> KokogramTokens.light
    ThemeName.Dark -> KokogramTokens.dark
    ThemeName.Amoled -> KokogramTokens.amoled
    ThemeName.Contrast -> KokogramTokens.contrast
}

fun shapeOf(shape: ShapeName): KokogramShape = when (shape) {
    ShapeName.Rounded -> KokogramShapes.rounded
    ShapeName.Sharp -> KokogramShapes.sharp
    ShapeName.Pill -> KokogramShapes.pill
}

private fun lin(v: Float) = if (v <= 0.04045f) v / 12.92f else Math.pow(((v + 0.055f) / 1.055f).toDouble(), 2.4).toFloat()

/** Near-black on light accents, white on dark ones. Same rule as the desktop client. */
fun onAccent(c: Color): Color {
    val l = 0.2126f * lin(c.red) + 0.7152f * lin(c.green) + 0.0722f * lin(c.blue)
    return if (l > 0.179f) Color(0xFF0B0B0B) else Color.White
}

/** A palette with the user's accent swapped in, or the theme's own accent when `accent` is null. */
fun withAccent(p: KokogramPalette, accent: Color?): KokogramPalette =
    if (accent == null) p else KokogramPalette(
        p.bg, p.surface, p.surface2, p.highlight, p.ink, p.ink2, p.ink3, p.line,
        accent, onAccent(accent), p.ok, p.warn, p.danger, p.mention, p.scrim, p.users,
    )

val MonoFamily = FontFamily(
    Font(R.font.paper_mono_regular, FontWeight.Normal),
    Font(R.font.paper_mono_medium, FontWeight.Medium),
)

private fun style(size: Int, weight: FontWeight = FontWeight.Normal, line: Float = KokogramTokens.LINE_BASE) =
    TextStyle(fontFamily = MonoFamily, fontSize = size.sp, lineHeight = (size * line).sp, fontWeight = weight)

/** Type scale from tokens.json. Sizes are sp, so they follow the system font size. */
object KokogramType {
    val xs = style(KokogramTokens.TEXT_XS)
    val sm = style(KokogramTokens.TEXT_SM)
    val base = style(KokogramTokens.TEXT_BASE)
    val md = style(KokogramTokens.TEXT_MD)
    val mdMedium = style(KokogramTokens.TEXT_MD, FontWeight.Medium)
    val lg = style(KokogramTokens.TEXT_LG, FontWeight.Medium, KokogramTokens.LINE_TIGHT)
    val xl = style(KokogramTokens.TEXT_XL, FontWeight.Medium, KokogramTokens.LINE_TIGHT)
}

private val LocalPalette = staticCompositionLocalOf { KokogramTokens.dark }
private val LocalShape = staticCompositionLocalOf { KokogramShapes.sharp }

object Kokogram {
    val colors: KokogramPalette @Composable @ReadOnlyComposable get() = LocalPalette.current
    val shape: KokogramShape @Composable @ReadOnlyComposable get() = LocalShape.current
}

@Composable
fun KokogramTheme(theme: ThemeName, shape: ShapeName, accent: Color?, content: @Composable () -> Unit) {
    CompositionLocalProvider(
        LocalPalette provides withAccent(paletteOf(theme), accent),
        LocalShape provides shapeOf(shape),
        content = content,
    )
}
