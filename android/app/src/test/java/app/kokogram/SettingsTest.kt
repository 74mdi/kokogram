package app.kokogram

import androidx.compose.ui.graphics.Color
import org.junit.Assert.*
import org.junit.Test

class SettingsTest {
    @Test fun accentRoundTrip() {
        assertEquals(Color(0xFFD897B8), parseAccent("#d897b8"))
        assertEquals("#d897b8", accentHex(Color(0xFFD897B8)))
        assertEquals("#8fb4e8", accentHex(parseAccent("8FB4E8")!!))
    }

    @Test fun rejectsJunk() {
        for (bad in listOf("", "#12345", "zzzzzz", "#1234567")) assertNull(bad, parseAccent(bad))
    }
}
