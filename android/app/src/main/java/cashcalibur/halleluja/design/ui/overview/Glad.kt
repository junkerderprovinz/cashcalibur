package cashcalibur.halleluja.design.ui.overview

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.min
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.logic.portrait
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.LocalPictures
import cashcalibur.halleluja.design.ui.Pace
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.pace
import cashcalibur.halleluja.design.ui.paced
import coil3.compose.AsyncImage
import io.github.junkerderprovinz.glimstone.GlimTheme

/** How high a leap goes, as a share of the figure. */
private val Pace.leap: Float get() = if (pop == 0) 0f else if (float.value == 0f) 0.03f else if (sway < 2) 0.08f else 0.11f

/** The figure of [me], happy about the picture [art] beside it. One that [leaps] jumps twice for joy. */
@Composable
fun Glad(me: Person, art: String, leaps: Boolean) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val pace = GlimTheme.motion.pace
    val side = min(maxWidth, maxHeight)
    val leap = remember { Animatable(0f) }
    LaunchedEffect(leaps) { if (leaps) leap.animateTo(1f, paced((pace.pop * 2.4f).toInt(), LinearEasing, 160)) }
    Box(Modifier.requiredSize(side)) {
        AsyncImage(
            me.portrait?.let { App.session.server.url(it).toString() },
            contentDescription = null,
            LocalPictures.current,
            Modifier.offset(x = side * -0.21f).size(side).graphicsLayer {
                // Two leaps, of which the second is lower and leans the other way.
                val half = leap.value * 2 % 1
                val up = 4 * half * (1 - half)
                val second = leap.value > 0.5f
                translationY = -size.height * pace.leap * up * if (second) 0.6f else 1f
                rotationZ = pace.sway * 2 * up * if (second) 1 else -1
            },
        )
        Picture(art, Modifier.align(Alignment.BottomStart).offset(x = side * 0.53f).size(side * 0.54f))
    }
}
