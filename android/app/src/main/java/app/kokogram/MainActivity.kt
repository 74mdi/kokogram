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

    override fun onStart() { super.onStart(); Foreground.visible = true; model.core.setVisible(true); model.core.setForeground(model.chatId) }
    // Leaving the screen must clear the core's foreground chat, or its messages never notify.
    // setVisible(false) first: nothing may be marked read, and so no receipt sent, once the app is off screen.
    override fun onStop() { Foreground.visible = false; model.core.setVisible(false); model.core.setForeground(null); super.onStop() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (android.os.Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 1)
        intent.getLongExtra("chat", -1L).takeIf { it > 0 }?.let { model.open(it) }
        setContent { KokogramApp(model) }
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
