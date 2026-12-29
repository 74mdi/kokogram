package app.kokogram

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramType

/** Where the in-app update is. Shown by [UpdateBar]. */
sealed interface UpdateUi {
    data object Idle : UpdateUi
    data class Available(val tag: String) : UpdateUi
    data class Downloading(val tag: String, val progress: Float) : UpdateUi
    data class Ready(val tag: String, val apk: java.io.File) : UpdateUi
    /** [retryable] is false when trying again cannot change the answer, so no retry is offered. */
    data class Failed(val tag: String, val reason: String, val retryable: Boolean) : UpdateUi
    data class Installing(val tag: String) : UpdateUi
}

/**
 * The update's state: what is available, how far a download is, or why it did not happen, with the action that makes
 * sense. It lives in Settings with the switch that turns updates on - an update check has no business drawn over the
 * person's conversations, and a strip there can cover the thing the app is for.
 */
@Composable
fun UpdateBar(m: Model) {
    val c = Kokogram.colors
    val u = m.update
    if (u is UpdateUi.Idle) return
    Column(Modifier.fillMaxWidth().background(c.surface2)) {
        Row(Modifier.fillMaxWidth().heightIn(min = COMPACT).padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            val text = when (u) {
                is UpdateUi.Available -> "update ${u.tag} is out"
                is UpdateUi.Downloading -> "downloading ${u.tag}, ${(u.progress * 100).toInt()}%"
                is UpdateUi.Ready -> "update ${u.tag} is ready to install"
                is UpdateUi.Failed -> u.reason
                is UpdateUi.Installing -> "installing ${u.tag}"
                UpdateUi.Idle -> ""
            }
            Label(text, KokogramType.sm, if (u is UpdateUi.Failed) c.danger else c.ink, Modifier.weight(1f))
            when (u) {
                is UpdateUi.Available -> { TextAction("update", { m.applyUpdate(u.tag) }, primary = true); TextAction("dismiss", { m.dismissUpdate() }) }
                is UpdateUi.Failed -> {
                    if (u.retryable) TextAction("retry", { m.applyUpdate(u.tag) }, primary = true)
                    TextAction("dismiss", { m.dismissUpdate() })
                }
                is UpdateUi.Downloading -> TextAction("cancel", { m.dismissUpdate() })
                is UpdateUi.Ready -> { TextAction("install", { m.installUpdate(u) }, primary = true); TextAction("dismiss", { m.dismissUpdate() }) }
                is UpdateUi.Installing -> TextAction("dismiss", { m.dismissUpdate() })
                UpdateUi.Idle -> {}
            }
        }
        if (u is UpdateUi.Downloading) Box(Modifier.fillMaxWidth().height(2.dp).background(c.line)) {
            Box(Modifier.fillMaxWidth(u.progress.coerceIn(0f, 1f)).fillMaxHeight().background(c.accent))
        }
    }
}
