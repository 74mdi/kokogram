package app.kokogram

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType

@Composable
fun Login(m: Model) {
    val c = Kokogram.colors
    var server by remember { mutableStateOf("http://10.0.2.2:8080") }
    var user by remember { mutableStateOf("") }
    var pass by remember { mutableStateOf("") }
    var recover by remember { mutableStateOf(false) }
    var phrase by remember { mutableStateOf("") }
    Box(Modifier.fillMaxSize().background(c.bg), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 420.dp).verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            KText("kokogram", KokogramType.xl, c.ink)
            Spacer(Modifier.height(8.dp))
            Input("server", server, { server = it }, KeyboardType.Uri)
            Input("username", user, { user = it }, KeyboardType.Ascii)
            if (recover) Input("recovery phrase, 12 words", phrase, { phrase = it }, KeyboardType.Text)
            Input(if (recover) "new password" else "password", pass, { pass = it }, KeyboardType.Password, PasswordVisualTransformation())
            m.error?.let { KText(it, KokogramType.sm, c.danger) }
            if (recover) {
                KText("Recovery signs other devices out. It restores access, not the message history on a lost device.", KokogramType.sm, c.ink2)
                Action("recover account", true, !m.busy, Modifier.fillMaxWidth()) { m.recover(server, user, phrase, pass) }
            } else Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("sign in", true, !m.busy, Modifier.weight(1f)) { m.signIn(server, user, pass, false) }
                Action("register", false, !m.busy, Modifier.weight(1f)) { m.signIn(server, user, pass, true) }
            }
            Action(if (recover) "back to sign in" else "forgot password? use your recovery phrase", false, !m.busy, Modifier.fillMaxWidth()) { recover = !recover; m.error = null }
        }
    }
}

@Composable
internal fun Input(label: String, value: String, onChange: (String) -> Unit, type: KeyboardType, visual: VisualTransformation = VisualTransformation.None) {
    val c = Kokogram.colors
    val shape = RoundedCornerShape(Kokogram.shape.md.dp)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        KText(label, KokogramType.sm, c.ink2)
        BasicTextField(
            value, onChange, singleLine = true, visualTransformation = visual,
            keyboardOptions = KeyboardOptions(keyboardType = type, autoCorrectEnabled = false),
            textStyle = KokogramType.base.copy(color = c.ink), cursorBrush = SolidColor(c.accent),
            modifier = Modifier.fillMaxWidth().heightIn(min = COMPACT).semantics { contentDescription = label },
            decorationBox = { inner -> Box(Modifier.fillMaxWidth().heightIn(min = COMPACT).clip(shape).background(c.surface).border(1.dp, c.line, shape).padding(horizontal = 12.dp), contentAlignment = Alignment.CenterStart) { inner() } },
        )
    }
}

@Composable
internal fun Action(label: String, primary: Boolean, enabled: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = Kokogram.colors
    val shape = RoundedCornerShape(Kokogram.shape.md.dp)
    Box(
        modifier.heightIn(min = COMPACT).clip(shape).background(if (primary) c.accent else c.surface2)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { KText(label, KokogramType.mdMedium, if (!enabled) c.ink3 else if (primary) c.onAccent else c.ink) }
}
