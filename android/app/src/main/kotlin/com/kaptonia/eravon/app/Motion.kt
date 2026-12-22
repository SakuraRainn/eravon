package com.kaptonia.eravon.app

import android.content.Context
import android.provider.Settings
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import org.json.JSONArray
import org.json.JSONObject

class Beats(m: JSONObject) {
    val fast: Int = m.optInt("fastMs")
    val mid: Int = m.optInt("midMs")
    val slow: Int = m.optInt("slowMs")
    val spring: Easing = sampled(m.optJSONArray("springMilli"))
    val ease: Easing = sampled(m.optJSONArray("easeMilli"))

    val usable: Boolean get() = fast > 0 && mid > 0 && slow > 0

    companion object {
        fun sampled(a: JSONArray?): Easing {
            if (a == null || a.length() < 2) return LinearEasing
            val ys = FloatArray(a.length()) { a.optLong(it) / 1000f }
            val n = ys.size - 1
            return Easing { t ->
                val x = t.coerceIn(0f, 1f) * n
                val i = x.toInt().coerceAtMost(n - 1)
                ys[i] + (ys[i + 1] - ys[i]) * (x - i)
            }
        }
    }
}

object ChatMotion {
    private val played = HashSet<String>()

    fun first(key: String): Boolean = synchronized(played) { played.add(key) }
}

fun reducedMotion(ctx: Context): Boolean =
    Settings.Global.getFloat(ctx.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f ||
        Settings.Global.getFloat(ctx.contentResolver, Settings.Global.TRANSITION_ANIMATION_SCALE, 1f) == 0f

@Composable
fun reduced(): Boolean {
    val ctx = LocalContext.current
    return remember { reducedMotion(ctx) }
}

@Composable
fun Modifier.entering(motion: JSONObject?, instance: String, id: String): Modifier {
    val e = motion?.obj("entered")
    val stamp = e?.optLong("stamp") ?: 0L
    val ours = e != null && e.optString("id") == id
    val live = remember(instance, id, stamp) { ours && ChatMotion.first("in:$instance:$stamp") }
    if (!live || motion == null) return this
    val beats = remember(motion) { Beats(motion) }
    if (!beats.usable) return this
    val calm = reduced()
    val mine = e?.optBoolean("mine") == true
    val p = remember(stamp) { Animatable(0f) }
    LaunchedEffect(stamp) { p.animateTo(1f, tween(if (calm) beats.fast else beats.mid, easing = LinearEasing)) }
    val lift = with(LocalDensity.current) { 8f * density }
    val slide = with(LocalDensity.current) { 14f * density }
    return graphicsLayer {
        val t = p.value
        if (calm) {
            alpha = beats.ease.transform(t)
        } else if (mine) {
            val k = beats.spring.transform(t)
            transformOrigin = TransformOrigin(1f, 1f)
            scaleX = 0.85f + 0.15f * k
            scaleY = 0.85f + 0.15f * k
            translationY = lift * (1f - k)
            alpha = beats.ease.transform((t * 1.6f).coerceAtMost(1f))
        } else {
            val k = beats.ease.transform(t)
            transformOrigin = TransformOrigin(0f, 1f)
            scaleX = 0.96f + 0.04f * k
            scaleY = 0.96f + 0.04f * k
            translationX = -slide * (1f - k)
            alpha = k
        }
    }
}

@Composable
fun Modifier.popping(motion: JSONObject?, list: String, instance: String, id: String, from: Float = 0.6f): Modifier {
    val stamp = motion?.arr(list)?.objects()?.lastOrNull { it.optString("id") == id }?.optLong("stamp") ?: 0L
    val live = remember(instance, id, stamp) { stamp > 0 && ChatMotion.first("$list:$instance:$stamp") }
    if (!live) return this
    return beat(motion, stamp, from)
}

@Composable
fun Modifier.beat(motion: JSONObject?, key: Any, from: Float = 0.6f): Modifier {
    if (motion == null) return this
    val beats = remember(motion) { Beats(motion) }
    if (!beats.usable) return this
    val calm = reduced()
    val p = remember(key) { Animatable(0f) }
    LaunchedEffect(key) { p.animateTo(1f, tween(beats.fast, easing = LinearEasing)) }
    return graphicsLayer {
        val t = p.value
        if (calm) {
            alpha = beats.ease.transform(t)
        } else {
            val k = from + (1f - from) * beats.spring.transform(t)
            scaleX = k
            scaleY = k
        }
    }
}

@Composable
fun Modifier.fadingIn(motion: JSONObject?, key: Any): Modifier {
    if (motion == null) return this
    val beats = remember(motion) { Beats(motion) }
    if (!beats.usable) return this
    val p = remember(key) { Animatable(0f) }
    LaunchedEffect(key) { p.animateTo(1f, tween(beats.fast, easing = LinearEasing)) }
    return graphicsLayer { alpha = beats.ease.transform(p.value) }
}

@Composable
fun Modifier.bumped(motion: JSONObject?, n: Int): Modifier {
    val first = remember { n }
    return if (n == first) this else beat(motion, n, 0.8f)
}

fun motionOf(ui: Ui): JSONObject? = ui.post?.obj("shown")?.obj("motion")
