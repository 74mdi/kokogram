package app.kokogram

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType

@Composable
fun CopyButton(m: Model, value: String, chip: Boolean = false) {
    val ctx = LocalContext.current
    val copy = {
        (ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("kokogram", value))
        m.copied()
    }
    if (chip) Chip("copy", false, copy) else Action("copy", false, true, Modifier.widthIn(min = 88.dp), copy)
}

@Composable
fun CopiedToast(m: Model) {
    val c = Kokogram.colors
    m.copied?.let { label ->
        Box(Modifier.fillMaxSize().padding(12.dp), contentAlignment = Alignment.TopStart) {
            Row(Modifier.clip(RoundedCornerShape(Kokogram.shape.md.dp)).background(c.ink).padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                KIcon("check", null, tint = c.bg)
                Spacer(Modifier.width(8.dp))
                KText(label, KokogramType.base, c.bg)
                IconBtn("close", "close copied notice", { m.dismissCopied() }, tint = c.bg)
            }
        }
    }
}

@Composable
fun RecoveryScreen(m: Model) {
    val c = Kokogram.colors
    var saved by remember { mutableStateOf(false) }
    val phrase = m.phrase ?: ""
    Box(Modifier.fillMaxSize().background(c.bg), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 460.dp).verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            KText("save your recovery phrase", KokogramType.xl, c.ink)
            KText("If you forget your password, these 12 words get you back into your account. Keep them somewhere safe and private. The server cannot show them to you again.", KokogramType.sm, c.ink2)
            for ((r, words) in phrase.split(" ").chunked(3).withIndex()) Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for ((i, word) in words.withIndex()) Box(Modifier.weight(1f).background(c.surface2).padding(8.dp)) {
                    KText("${r * 3 + i + 1}. $word", KokogramType.sm, c.ink)
                }
            }
            CopyButton(m, phrase)
            KText("It restores access only. Your messages and keys stay on your devices, so a lost phone takes its history with it.", KokogramType.sm, c.ink2)
            Toggle("I saved my recovery phrase", saved) { saved = it }
            Action("continue", true, saved && phrase.isNotBlank(), Modifier.fillMaxWidth()) { m.confirmPhrase() }
        }
    }
}
