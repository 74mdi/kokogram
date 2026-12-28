package app.kokogram

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType

/** A bottom sheet that is only as tall as its content (up to 92% of the screen): header with an X and a scrolling body. */
@Composable
fun Sheet(title: String, icon: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val c = Kokogram.colors
    BackHandler(onBack = onClose)
    // No entrance animation. The sheet used to fade in and rise on a graphicsLayer, and a tap aimed at a control in
    // its body reached the scrim behind instead: SheetUiTest shows the same switch taking a tap on its own and inside a
    // scrolling column, and losing it inside the sheet. A graphicsLayer between a control and the pointer is the one
    // thing the working cases do not have, so it is gone rather than worked around. The sheet appears; it does not rise.
    Box(Modifier.fillMaxSize().background(c.scrim).clickable(onClick = onClose), contentAlignment = Alignment.BottomCenter) {
        Column(
            Modifier.widthIn(max = 640.dp).fillMaxWidth().heightIn(max = (LocalConfiguration.current.screenHeightDp * 0.92f).dp).clip(RoundedCornerShape(Kokogram.shape.lg.dp, Kokogram.shape.lg.dp, 0.dp, 0.dp))
                // A tap on the sheet must not reach the scrim behind it. This used to be `clickable(enabled = false) {}`,
                // which keeps taps in but also declares a click action on the sheet's own node - a control that does
                // nothing, in the tree, for anything that resolves a node and invokes its action. A gesture detector
                // swallows the same taps and leaves no semantics behind, so nothing can mistake it for a control.
                .background(c.surface).pointerInput(Unit) { detectTapGestures { } },
        ) {
            Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                KIcon(icon, null)
                Spacer(Modifier.width(8.dp))
                Label(title, KokogramType.mdMedium, c.ink, Modifier.weight(1f))
                IconBtn("close", "close", onClose)
            }
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 8.dp).navigationBarsPadding(), content = content)
        }
    }
}

/** A one-line text box in the app's style. `error` turns the border red. */
@Composable
fun TextBox(value: String, onChange: (String) -> Unit, hint: String, modifier: Modifier = Modifier, error: Boolean = false, onDone: (() -> Unit)? = null) {
    val c = Kokogram.colors
    val shape = RoundedCornerShape(Kokogram.shape.md.dp)
    BasicTextField(
        value, onChange, singleLine = true,
        modifier = modifier.heightIn(min = COMPACT).clip(shape).background(c.surface2)
            .then(if (error) Modifier.border(2.dp, c.danger, shape) else Modifier).semantics { contentDescription = hint }.padding(horizontal = 12.dp),
        textStyle = KokogramType.base.copy(color = c.ink), cursorBrush = SolidColor(c.accent),
        keyboardActions = androidx.compose.foundation.text.KeyboardActions(onDone = { onDone?.invoke() }),
        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = if (onDone != null) androidx.compose.ui.text.input.ImeAction.Done else androidx.compose.ui.text.input.ImeAction.Default, autoCorrectEnabled = false),
        decorationBox = { inner -> Box(Modifier.heightIn(min = COMPACT), contentAlignment = Alignment.CenterStart) { if (value.isEmpty()) Label(hint, KokogramType.base, c.ink3); inner() } },
    )
}

/** A small text button. `danger` colors it for destructive actions. */
@Composable
fun TextAction(label: String, onClick: () -> Unit, danger: Boolean = false, enabled: Boolean = true, primary: Boolean = false) {
    val c = Kokogram.colors
    val bg = if (primary) c.accent else Color.Transparent
    Box(
        Modifier.heightIn(min = COMPACT).clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(bg)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick).padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) { Label(label, KokogramType.sm, if (!enabled) c.ink3 else if (primary) c.onAccent else if (danger) c.danger else c.accent) }
}
