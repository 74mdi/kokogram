package app.kokogram

import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.activity.compose.BackHandler
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.core.app.NotificationManagerCompat
import app.kokogram.design.*

/** `#rrggbb` to a color, or null when it is not six hex digits. */
fun parseAccent(s: String): Color? {
    val h = s.trim().removePrefix("#")
    if (h.length != 6 || !h.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) return null
    return Color(0xFF000000L.toInt() or h.toInt(16))
}

fun accentHex(c: Color): String {
    val r = (c.red * 255f + 0.5f).toInt()
    val g = (c.green * 255f + 0.5f).toInt()
    val b = (c.blue * 255f + 0.5f).toInt()
    return "#%02x%02x%02x".format(r, g, b)
}

@Composable
internal fun Label(text: String, style: TextStyle = KokogramType.sm, color: Color = Kokogram.colors.ink2, modifier: Modifier = Modifier) =
    BasicText(text, modifier, style.copy(color = color))

@Composable
internal fun Chip(label: String, on: Boolean, onClick: () -> Unit) {
    val c = Kokogram.colors
    Box(Modifier.heightIn(min = COMPACT).semantics { selected = on }.clickable(role = Role.RadioButton, onClick = onClick)) {
        Box(Modifier.clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(if (on) c.accent else c.surface2).padding(horizontal = 12.dp, vertical = 10.dp)) {
            Label(label, KokogramType.sm, if (on) c.onAccent else c.ink)
        }
    }
}

@Composable
internal fun Swatch(color: Color, desc: String, on: Boolean, onClick: () -> Unit) {
    val c = Kokogram.colors
    Box(Modifier.size(COMPACT).semantics { contentDescription = desc; selected = on }.clickable(role = Role.RadioButton, onClick = onClick), contentAlignment = Alignment.Center) {
        Box(Modifier.size(24.dp).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(color).then(if (on) Modifier.border(2.dp, c.ink, RoundedCornerShape(Kokogram.shape.md.dp)) else Modifier))
    }
}

@Composable
internal fun Toggle(label: String, on: Boolean, onChange: (Boolean) -> Unit) {
    val c = Kokogram.colors
    // toggleable rather than clickable with hand-written state: clickable with a `selected` semantics beside it did not
    // report a tap at all (SheetUiTest.aSwitchInsideASheetReportsTheFlipWhenTapped failed on the JVM and the pin switch
    // did nothing on a device), and toggleable is the API for this control: it carries the tap, the switch role and the
    // on/off state a screen reader reads.
    Row(
        Modifier.fillMaxWidth().heightIn(min = COMPACT)
            .toggleable(value = on, role = Role.Switch, onValueChange = onChange)
            .semantics { contentDescription = label },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Label(label, KokogramType.base, c.ink, Modifier.weight(1f))
        Box(Modifier.width(40.dp).height(22.dp).clip(CircleShape).background(if (on) c.accent else c.surface2), contentAlignment = if (on) Alignment.CenterEnd else Alignment.CenterStart) {
            Box(Modifier.padding(3.dp).size(16.dp).clip(CircleShape).background(if (on) c.onAccent else c.ink3))
        }
    }
}

@Composable
internal fun Field(name: String, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
        Label(name, KokogramType.sm, Kokogram.colors.ink2, Modifier.padding(bottom = 2.dp))
        content()
    }
}

/** Appearance and notifications inside the settings tab. Changes apply at once. */
@Composable
fun AppearanceSheet(m: Model) {
    val c = Kokogram.colors
    val ctx = LocalContext.current
    val close = { m.settingsOpen = false }
    var hex by remember { mutableStateOf(m.accent) }
    // The OS can switch notifications off behind our back, so read it each time the sheet opens.
    val osAllowed = remember { NotificationManagerCompat.from(ctx).areNotificationsEnabled() }

    BackHandler(onBack = close)
    Column(Modifier.fillMaxSize().background(c.bg)) {
        Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 12.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Spacer(Modifier.width(8.dp))
            Label("settings", KokogramType.lg, c.ink, Modifier.weight(1f))
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp)) {
        Group("Display name", first = true)
        var name by remember { mutableStateOf(m.myDisplayName ?: "") }
        Row(verticalAlignment = Alignment.CenterVertically) {
            BasicTextField(
                name, { v -> if (v.length <= 32) name = v },
                Modifier.weight(1f).heightIn(min = COMPACT).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.surface2).padding(horizontal = 10.dp, vertical = 10.dp),
                textStyle = KokogramType.sm.copy(color = c.ink), cursorBrush = SolidColor(c.accent), singleLine = true,
                decorationBox = { inner -> Box { if (name.isEmpty()) Label("your name", KokogramType.sm, c.ink3); inner() } },
            )
            Spacer(Modifier.width(8.dp))
            Chip("save", false) { m.setDisplayName(name) }
        }
        Note("Shown to the people you chat with, and your other devices. Up to 32 characters. Leave it empty and they see your username.")
        Group("Profile picture")
        val pickAvatar = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.GetContent()) { uri -> if (uri != null) m.setAvatar(uri) }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Avatar(m, m.username, size = 40.dp)
            Chip("choose a picture", false) { pickAvatar.launch("image/*") }
            Chip("remove", false) { m.setAvatar(null) }
        }
        Note("Your chats get it, and your other devices. The middle square of the picture is used, at 128 pixels.")
        Group("Appearance")
        Field("Theme") {
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                for (t in listOf("system", "light", "dark", "amoled", "contrast")) Chip(t, m.theme == t) { m.setAppearance(t = t) }
            }
        }
        Field("Accent color") {
            Row(Modifier.horizontalScroll(rememberScrollState())) {
                val auto = Kokogram.colors.accent.takeIf { m.accent.isEmpty() } ?: paletteOf(ThemeName.Dark).accent
                Swatch(auto, "theme default", m.accent.isEmpty()) { hex = ""; m.setAppearance(ac = "") }
                for ((n, col) in KokogramTokens.ACCENTS) Swatch(col, n, m.accent.equals(accentHex(col), true)) { hex = accentHex(col); m.setAppearance(ac = accentHex(col)) }
            }
            val bad = hex.isNotEmpty() && parseAccent(hex) == null
            Row(verticalAlignment = Alignment.CenterVertically) {
                BasicTextField(
                    hex, { v -> hex = v; parseAccent(v)?.let { m.setAppearance(ac = accentHex(it)) } },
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
        Field("Button and panel shape") {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                for (s in listOf("rounded", "sharp", "pill")) Chip(s, m.shape == s) { m.setAppearance(sh = s) }
            }
        }
        Label("Theme, accent and shape are saved on your account so your other devices follow, never messages.", KokogramType.xs, c.ink3, Modifier.padding(bottom = 4.dp))

        Group("Notifications")
        Toggle("Notify me about new messages", m.notifyOn) { m.changeNotify(it) }
        Toggle("Hide the text and sender", m.hideText) { m.changeHideText(it) }
        if (!osAllowed) Box(Modifier.heightIn(min = COMPACT).clickable(role = Role.Button) {
            ctx.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }) { Label("Blocked in system settings. Tap to open them.", KokogramType.sm, c.warn) }
        Note(
            "Made on this device while Kokogram is connected, and only when you are not looking at that chat. " +
                "With the second switch on they say \"New message\" and nothing else.",
        )
        Group("Updates")
        Toggle("Download updates when I sign in", m.updateCheckOn) { m.changeUpdateCheck(it) }
        Note("A newer APK is downloaded and checked against its published checksum. Kokogram still asks before Android opens the installer.")
        Group("Recovery phrase")
        var shown by remember { mutableStateOf(false) }
        var password by remember { mutableStateOf("") }
        var making by remember { mutableStateOf(false) }
        Note("Your 12 words recover account access, not lost message history. The server never sees them. Only the device that made them can show them.")
        val phrase = m.phrase
        if (phrase != null) {
            if (shown) Label(phrase, KokogramType.base, c.ink, Modifier.background(c.surface2).padding(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Chip(if (shown) "hide" else "show", shown) { shown = !shown }
                CopyButton(m, phrase, chip = true)
            }
        } else Note("No phrase is stored on this device. Make one here with your password.")
        Chip("make a new phrase", making) { making = !making }
        if (making) {
            Note("This stops your old phrase working. Save the new one before you sign out.")
            Input("current password", password, { password = it }, androidx.compose.ui.text.input.KeyboardType.Password, androidx.compose.ui.text.input.PasswordVisualTransformation())
            Action("make phrase", false, password.length >= 8, Modifier.fillMaxWidth()) { m.newPhrase(password); password = ""; shown = true; making = false }
        }
        Group("Connection")
        Toggle("Stay connected after I close the app", m.stayConnected) { m.changeStayConnected(it) }
        Note("With this off, swiping Kokogram away disconnects you, so you show as offline and get no notifications until you open it again.")
        }
    }
}

/** A titled group in the settings sheet: a thin rule and a heading. */
@Composable
private fun Group(title: String, first: Boolean = false) {
    val c = Kokogram.colors
    if (!first) Box(Modifier.padding(top = 12.dp).fillMaxWidth().height(1.dp).background(c.line))
    Label(title, KokogramType.mdMedium, c.ink, Modifier.padding(top = 10.dp, bottom = 6.dp))
}

@Composable
private fun Note(text: String) = Label(text, KokogramType.xs, Kokogram.colors.ink3, Modifier.padding(top = 2.dp, bottom = 4.dp))
