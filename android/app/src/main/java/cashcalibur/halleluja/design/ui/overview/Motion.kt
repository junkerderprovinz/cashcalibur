package cashcalibur.halleluja.design.ui.overview

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.paced
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlin.math.PI
import kotlin.math.cos

/** Runs from 0 to 1 again and again in [ms], or stands at 0 where the look does not [move]. */
@Composable
internal fun rememberRound(ms: Int, move: Boolean = GlimTheme.motion.pace.float.value > 0): State<Float> {
    if (!move) return remember { mutableFloatStateOf(0f) }
    return rememberInfiniteTransition("round").animateFloat(0f, 1f, infiniteRepeatable(tween(ms, easing = LinearEasing)), "round")
}

/** There and back within a round, slow at both ends. */
internal fun swing(round: Float): Float = (1 - cos(round * 2 * PI.toFloat())) / 2

/** Lets a picture hover, each a [beat] of the round behind the one before. */
@Composable
internal fun Modifier.hovering(beat: Float = 0f, ms: Int = 6800): Modifier {
    val pace = GlimTheme.motion.pace
    val round = rememberRound(ms)
    return graphicsLayer {
        val at = swing((round.value + beat) % 1)
        translationY = (0.5f - at) * pace.float.toPx()
        rotationZ = (at * 2 - 1) * pace.sway
    }
}

/** Runs from 0 to 1 once the part has appeared and [delay] is over. */
@Composable
private fun entrance(ms: Int, delay: Int): Animatable<Float, *> {
    val motion = GlimTheme.motion
    val at = remember { Animatable(if (motion.pace.pop == 0) 1f else 0f) }
    LaunchedEffect(Unit) { at.animateTo(1f, paced(if (motion.pace.pop == 0) 0 else ms, motion.spring, delay)) }
    return at
}

/** Lets a picture pop up after [delay]. */
@Composable
internal fun Modifier.popping(delay: Int): Modifier {
    val pace = GlimTheme.motion.pace
    val at = entrance(pace.pop, delay)
    return graphicsLayer {
        val scale = pace.popFrom + (1 - pace.popFrom) * at.value
        scaleX = scale
        scaleY = scale
        alpha = (at.value * 3).coerceIn(0f, 1f)
    }
}

/** Fades words in after [delay]. */
@Composable
internal fun Modifier.fading(delay: Int): Modifier {
    val at = entrance(300, delay)
    return graphicsLayer { alpha = at.value.coerceIn(0f, 1f) }
}
