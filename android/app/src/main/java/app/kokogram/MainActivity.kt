package app.kokogram

import android.os.Bundle
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.unit.sp
import app.kokogram.design.*
import uniffi.kokogram_ffi.*
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory

private val Bg = Color(0xFF111214)
private val Panel = Color(0xFF1A1B1E)
private val Accent = Color(0xFF7C8CFF)
private val Dim = Color(0xFF8A8D94)

class MainActivity : ComponentActivity() {
    private val model: Model by viewModels {
        viewModelFactory { initializer { Model(applicationContext as App) } }
    }

    override fun onStart() { super.onStart(); Foreground.visible = true; model.core.setForeground(model.chatId) }
    // Leaving the screen must clear the core's foreground chat, or its messages never notify.
    override fun onStop() { Foreground.visible = false; model.core.setForeground(null); super.onStop() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (android.os.Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 1)
        intent.getLongExtra("chat", -1L).takeIf { it > 0 }?.let { model.open(it) }
        setContent {
            MaterialTheme(colorScheme = darkColorScheme(primary = Accent, background = Bg, surface = Panel)) {
                val night = androidx.compose.foundation.isSystemInDarkTheme()
                val theme = if (model.theme == "system") (if (night) ThemeName.Dark else ThemeName.Light) else ThemeName.from(model.theme)
                KokogramTheme(theme, ShapeName.from(model.shape), parseAccent(model.accent)) {
                    val bg = Kokogram.colors.bg
                    // Status and navigation bars take the theme background, with icons that stay readable on it.
                    SideEffect {
                        window.statusBarColor = bg.toArgb(); window.navigationBarColor = bg.toArgb()
                        // The window behind the insets: without this the system default shows white for a frame when the keyboard closes with a dialog.
                        window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(bg.toArgb()))
                        androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).apply {
                            isAppearanceLightStatusBars = theme == ThemeName.Light; isAppearanceLightNavigationBars = theme == ThemeName.Light
                        }
                    }
                    val focusManager = androidx.compose.ui.platform.LocalFocusManager.current
                    val settingsUp = model.settingsOpen
                    LaunchedEffect(settingsUp) { if (settingsUp) { focusManager.clearFocus(); androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).hide(androidx.core.view.WindowInsetsCompat.Type.ime()) } }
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
                        androidx.compose.foundation.layout.Column(Modifier.fillMaxSize()) {
                            if (model.loggedIn) UpdateBar(model)
                            androidx.compose.foundation.layout.Box(Modifier.weight(1f)) { Root(model) }
                        }
                        if (model.loggedIn && !model.phrasePending) {
                            if (model.settingsOpen) AppearanceSheet(model)
                            if (model.searchOpen) SearchSheet(model)
                            if (model.newChatOpen) NewChatSheet(model)
                            if (model.chatSheetOpen) model.state?.chats?.firstOrNull { it.id == model.chatId }?.let { ChatSheet(model, it) }
                        }
                        CopiedToast(model)
                    }
                }
            }
        }
    }
}

@Composable
fun Root(m: Model) {
    val reduced = reduceMotion()
    val screen = when {
        m.loggedIn && m.phrasePending -> "recovery"
        m.loggedIn -> "shell"
        else -> "login"
    }
    AnimatedContent(
        targetState = screen,
        transitionSpec = {
            if (reduced) ContentTransform(EnterTransition.None, ExitTransition.None)
            else fadeIn(tween(KokogramTokens.MS_UI)) togetherWith fadeOut(tween(KokogramTokens.MS_HOVER))
        },
        label = "root screen",
    ) { target ->
        when (target) {
            "recovery" -> RecoveryScreen(m)
            "shell" -> Shell(m)
            else -> Login(m)
        }
    }
}
