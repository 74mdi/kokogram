package app.kokogram

import android.app.Activity
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalView
import app.kokogram.design.Kokogram
import app.kokogram.design.KokogramTheme
import app.kokogram.design.ShapeName
import app.kokogram.design.ThemeName
import app.kokogram.design.parseAccent

/**
 * Everything the app puts on screen: the theme, the root screen, the sheets and the toast.
 *
 * It lives here rather than inside `MainActivity` so that a test can host exactly what the activity hosts. The
 * activity adds the window - the bars, the insets - and nothing else; a test has no activity, so the window work is
 * skipped when there is none.
 */
@Composable
fun KokogramApp(model: Model) {
    val activity = LocalView.current.context as? Activity
    val window = activity?.window
    MaterialTheme(colorScheme = darkColorScheme(primary = AppAccent, background = AppBg, surface = AppPanel)) {
        val night = isSystemInDarkTheme()
        val theme = if (model.theme == "system") (if (night) ThemeName.Dark else ThemeName.Light) else ThemeName.from(model.theme)
        KokogramTheme(theme, ShapeName.from(model.shape), parseAccent(model.accent)) {
            val bg = Kokogram.colors.bg
            // Status and navigation bars take the theme background, with icons that stay readable on it.
            SideEffect {
                if (window == null) return@SideEffect
                window.statusBarColor = bg.toArgb(); window.navigationBarColor = bg.toArgb()
                // The window behind the insets: without this the system default shows white for a frame when the keyboard closes with a dialog.
                window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(bg.toArgb()))
                androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).apply {
                    isAppearanceLightStatusBars = theme == ThemeName.Light; isAppearanceLightNavigationBars = theme == ThemeName.Light
                }
            }
            val focusManager = LocalFocusManager.current
            val settingsUp = model.settingsOpen
            LaunchedEffect(settingsUp) {
                if (settingsUp) {
                    focusManager.clearFocus()
                    if (window != null) androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).hide(androidx.core.view.WindowInsetsCompat.Type.ime())
                }
            }
            Surface(
                Modifier.fillMaxSize().systemBarsPadding().imePadding().onPreviewKeyEvent { event ->
                    if (event.type != KeyEventType.KeyDown || !(event.isCtrlPressed || event.isMetaPressed)) {
                        if (event.type == KeyEventType.KeyDown && event.key == Key.Escape) {
                            when {
                                model.settingsOpen -> model.settingsOpen = false
                                model.searchOpen -> model.searchOpen = false
                                model.newChatOpen -> model.newChatOpen = false
                                model.chatSheetOpen -> model.chatSheetOpen = false
                                model.chatId != null -> model.open(null)
                                else -> return@onPreviewKeyEvent false
                            }
                            return@onPreviewKeyEvent true
                        }
                        return@onPreviewKeyEvent false
                    }
                    when (event.key) {
                        Key.N -> { model.newChatOpen = true; true }
                        Key.Comma -> { model.settingsOpen = true; true }
                        else -> false
                    }
                },
                color = bg,
                contentColor = Kokogram.colors.ink,
            ) {
                Column(Modifier.fillMaxSize()) {
                    if (model.loggedIn) UpdateBar(model)
                    Box(Modifier.weight(1f)) { Root(model) }
                }
                if (model.loggedIn && !model.phrasePending) {
                    if (model.searchOpen) SearchSheet(model)
                    if (model.newChatOpen) NewChatSheet(model)
                    if (model.chatSheetOpen) model.state?.chats?.firstOrNull { it.id == model.chatId }?.let { ChatSheet(model, it) }
                }
                CopiedToast(model)
            }
        }
    }
}

internal val AppBg = Color(0xFF111214)
internal val AppPanel = Color(0xFF1A1B1E)
internal val AppAccent = Color(0xFF7C8CFF)
