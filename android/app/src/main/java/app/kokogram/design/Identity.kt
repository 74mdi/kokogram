package app.kokogram.design

import androidx.compose.ui.graphics.Color

/** Same hash as `slot()` in kokogram-ui/src/identity.rs and the web client, so a name looks the same everywhere. */
private fun fnv(s: String): Int {
    var h = 2166136261L.toInt()
    for (c in s) {
        h = h xor c.code
        h *= 16777619
    }
    return h
}

/** Glyph index (0..7) and username color index (0..11) for a name, case-insensitive. */
fun identitySlot(name: String): Pair<Int, Int> {
    val h = fnv(name.lowercase())
    val mixed = ((h xor (h ushr 15)) * 2246822519L.toInt()) ushr 16
    return Pair(Integer.remainderUnsigned(h, 8), Integer.remainderUnsigned(mixed, 12))
}

fun userColor(p: KokogramPalette, name: String): Color = p.users[identitySlot(name).second]
