package app.kokogram.design

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class IdentityTest {
    // Vectors computed with identity::slot in kokogram-ui (identity.rs), which the web client matches.
    private val golden = mapOf(
        "koko hq" to Pair(0, 6),
        "alice" to Pair(7, 6),
        "bob" to Pair(4, 4),
        "carol" to Pair(2, 7),
        "koko" to Pair(1, 1),
        "a" to Pair(4, 10),
        "zed_99" to Pair(3, 2),
        "hamdi" to Pair(6, 2),
        "x.y-z" to Pair(1, 4),
    )

    @Test fun matchesDesktop() {
        for ((name, want) in golden) assertEquals(name, want, identitySlot(name))
    }

    @Test fun caseBlind() {
        assertEquals(identitySlot("Alice"), identitySlot("alice"))
        assertEquals(identitySlot("Koko HQ"), identitySlot("koko hq"))
    }

    @Test fun inRange() {
        for (n in listOf("", "x", "unicode é", "a".repeat(200))) {
            val (g, c) = identitySlot(n)
            assertTrue(g in 0..7 && c in 0..11)
        }
    }

    @Test fun accentTextReadable() {
        assertEquals(androidx.compose.ui.graphics.Color(0xFF0B0B0B), onAccent(androidx.compose.ui.graphics.Color(0xFFE6C274)))
        assertEquals(androidx.compose.ui.graphics.Color.White, onAccent(androidx.compose.ui.graphics.Color(0xFF102060)))
    }

    @Test fun everyThemeHasTwelveUserColors() {
        for (t in ThemeName.entries) assertEquals(12, paletteOf(t).users.size)
    }
}
