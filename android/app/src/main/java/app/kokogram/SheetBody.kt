package app.kokogram

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType
import app.kokogram.design.userColor
import uniffi.kokogram_ffi.FfiSafetyNumber

/**
 * The safety numbers for one person's devices, and the warning when their key changed.
 *
 * Kept out of `ChatSheet` and given only what it draws so that a test can drive it without a `Model`: the sheet around
 * it needs the app, the app needs the keystore, and the keystore is not there on the JVM. `SheetBodyTest` draws this
 * inside the real `Sheet` and reads the numbers, the warning and the accept action off the screen.
 *
 * @param peer the person on the other side, named in the line that asks you to compare.
 * @param numbers one entry per device, as the core reports them.
 * @param keyChanged their key changed and messages are held until this is accepted.
 * @param onAccept the person accepted the new number.
 */
@Composable
fun SafetyNumbers(peer: String, numbers: List<FfiSafetyNumber>, keyChanged: Boolean, onAccept: () -> Unit) {
    val c = Kokogram.colors
    Label("safety numbers", KokogramType.mdMedium, c.ink)
    Label(
        "Compare these with $peer, in person or on a call. If they match, nobody is in between.",
        KokogramType.xs, c.ink3, Modifier.padding(top = 2.dp, bottom = 6.dp),
    )
    // "no devices known yet" beside a header that says "online" reads as a contradiction: presence is one fact, and the
    // keys to compare are another, and they arrive with the first message rather than with a connection.
    if (numbers.isEmpty()) Label("nothing to compare yet: their keys arrive with the first message", KokogramType.sm, c.ink3)
    for (n in numbers) {
        Label("device ${n.device}", KokogramType.xs, c.ink3, Modifier.padding(top = 6.dp))
        // Grouped in fives, because the numbers are read out loud and compared by eye.
        Label(n.number.chunked(5).joinToString(" "), KokogramType.base.copy(fontFamily = FontFamily.Monospace), c.ink)
    }
    if (keyChanged) {
        Label(
            "$peer's key changed. Messages to them are held until you accept the new number.",
            KokogramType.sm, c.danger, Modifier.padding(top = 8.dp),
        )
        TextAction("accept the new number", onAccept, primary = true)
    }
}

/**
 * The block action for a direct chat. The label says what the tap will do, not what the state is, and the callback gets
 * the value the person asked for rather than the one on screen, so a stale state cannot turn a block into an unblock.
 */
@Composable
fun BlockAction(peer: String, blocked: Boolean, onSet: (Boolean) -> Unit) {
    TextAction(if (blocked) "unblock $peer" else "block $peer", { onSet(!blocked) }, danger = !blocked)
}

/**
 * One row of a group's member list, and the only control on it.
 *
 * The rule the row carries is the one worth having a test for: the owner cannot be removed by anybody, a person can
 * always leave, and a member can be removed by the owner. Getting that wrong does not look wrong on a screen - it looks
 * like a control that does nothing when the server refuses it.
 */
@Composable
fun GroupMemberRow(name: String, owner: String, me: String?, onRemove: (String) -> Unit) {
    val c = Kokogram.colors
    val isOwner = name == owner
    val canRemove = !isOwner && (me == owner || name == me)
    Row(Modifier.fillMaxWidth().heightIn(min = COMPACT), verticalAlignment = Alignment.CenterVertically) {
        Label(if (isOwner) "$name (owner)" else name, KokogramType.base, userColor(c, name), Modifier.weight(1f))
        if (canRemove) TextAction(if (name == me) "leave" else "remove", { onRemove(name) }, danger = true)
    }
}
