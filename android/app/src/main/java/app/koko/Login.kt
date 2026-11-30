package app.koko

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
import app.koko.design.Koko
import app.koko.design.KokoType

@Composable
fun Login(m: Model) {
    val c = Koko.colors
    var server by remember { mutableStateOf("http://10.0.2.2:8080") }
    var user by remember { mutableStateOf("") }
    var pass by remember { mutableStateOf("") }
    Box(Modifier.fillMaxSize().background(c.bg), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 420.dp).verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            KText("koko", KokoType.xl, c.ink)
            Spacer(Modifier.height(8.dp))
            Input("server", server, { server = it }, KeyboardType.Uri)
            Input("username", user, { user = it }, KeyboardType.Ascii)
            Input("password", pass, { pass = it }, KeyboardType.Password, PasswordVisualTransformation())
            m.error?.let { KText(it, KokoType.sm, c.danger) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("sign in", true, !m.busy, Modifier.weight(1f)) { m.signIn(server, user, pass, false) }
                Action("register", false, !m.busy, Modifier.weight(1f)) { m.signIn(server, user, pass, true) }
            }
        }
    }
}

@Composable
private fun Input(label: String, value: String, onChange: (String) -> Unit, type: KeyboardType, visual: VisualTransformation = VisualTransformation.None) {
    val c = Koko.colors
    val shape = RoundedCornerShape(Koko.shape.md.dp)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        KText(label, KokoType.sm, c.ink2)
        BasicTextField(
            value, onChange, singleLine = true, visualTransformation = visual,
            keyboardOptions = KeyboardOptions(keyboardType = type, autoCorrectEnabled = false),
            textStyle = KokoType.base.copy(color = c.ink), cursorBrush = SolidColor(c.accent),
            modifier = Modifier.fillMaxWidth().heightIn(min = COMPACT).semantics { contentDescription = label },
            decorationBox = { inner -> Box(Modifier.fillMaxWidth().heightIn(min = COMPACT).clip(shape).background(c.surface).border(1.dp, c.line, shape).padding(horizontal = 12.dp), contentAlignment = Alignment.CenterStart) { inner() } },
        )
    }
}

@Composable
private fun Action(label: String, primary: Boolean, enabled: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = Koko.colors
    val shape = RoundedCornerShape(Koko.shape.md.dp)
    Box(
        modifier.heightIn(min = COMPACT).clip(shape).background(if (primary) c.accent else c.surface2)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { KText(label, KokoType.mdMedium, if (!enabled) c.ink3 else if (primary) c.onAccent else c.ink) }
}
