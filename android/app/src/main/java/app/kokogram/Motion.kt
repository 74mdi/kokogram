package app.kokogram

import android.provider.Settings
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import app.kokogram.design.KokogramTokens

val EaseOut = CubicBezierEasing(KokogramTokens.EASE_OUT[0], KokogramTokens.EASE_OUT[1], KokogramTokens.EASE_OUT[2], KokogramTokens.EASE_OUT[3])

/** True when the user turned animations off in Android's developer or accessibility settings. */
@Composable
fun reduceMotion(): Boolean {
    val ctx = LocalContext.current
    return remember { Settings.Global.getFloat(ctx.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }
}

/** The app's standard move: the "ui" duration with the ease-out curve, or instant under reduced motion. */
fun <T> uiTween(reduced: Boolean): TweenSpec<T> = tween(if (reduced) 0 else KokogramTokens.MS_UI, easing = EaseOut)
