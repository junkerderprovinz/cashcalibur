package cashcalibur.halleluja.design.ui.signin

import android.content.Context
import android.os.SystemClock
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.zIndex
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.rememberMark
import io.github.junkerderprovinz.glimstone.GlimSignInPage
import io.github.junkerderprovinz.glimstone.GlimSignInScene
import io.github.junkerderprovinz.glimstone.GlimSignInSceneView
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.isLight

internal val RISE = CubicBezierEasing(0.16f, 1f, 0.3f, 1f)
private val GO = CubicBezierEasing(0.6f, 0f, 0.9f, 0.3f)

/** The picture behind the sign-in, which all its steps share and which opens the way into the app. */
internal class Staging(context: Context, val form: GraphicsLayer) {
    private val born = SystemClock.uptimeMillis()
    val view = GlimSignInSceneView(context)
    var opening by mutableStateOf(false)
        private set
    var over by mutableStateOf(false)
        private set

    /** Whether the page is still coming up. What joins it later does not wait its turn. */
    val fresh get() = SystemClock.uptimeMillis() - born < 1500

    /** Opens the way into the app, or ends at once where nothing moves. */
    fun leave() {
        opening = true
        view.leave(::end)
    }

    fun end() {
        over = true
    }
}

/** The picture the form stands in, or null where the sign-in is a plain card. */
internal val LocalStaging = staticCompositionLocalOf<Staging?> { null }

/** Shows the picture behind the sign-in while [stage] asks for one, and lets the app come up through it afterwards. */
@Composable
fun Threshold(stage: Stage, content: @Composable () -> Unit) {
    val scene = App.look.scene
    val context = LocalContext.current
    val form = rememberGraphicsLayer()
    var staging: Staging? by remember { mutableStateOf(null) }
    val asked = stage == Stage.Locked || stage == Stage.Moved
    val shown = staging
    if (asked) {
        if (scene == GlimSignInScene.Plain) staging = null else if (shown == null || shown.opening || shown.over) staging = Staging(context, form)
    } else if (shown != null && !shown.opening && !shown.over) {
        if (stage == Stage.Ready) shown.leave() else shown.end()
    }
    val picture = staging?.takeIf { !it.over }
    val touches = if (!asked || picture == null) Modifier else Modifier.pointerInput(picture) {
        awaitPointerEventScope {
            while (true) {
                val finger = awaitPointerEvent(PointerEventPass.Initial).changes.first()
                if (finger.pressed) picture.view.point(finger.position.x, finger.position.y) else picture.view.lift()
            }
        }
    }
    Box(Modifier.fillMaxSize().then(touches)) {
        if (picture != null) key(picture) { Picture(picture, scene) }
        Box(Modifier.fillMaxSize()) { CompositionLocalProvider(LocalStaging provides picture.takeIf { asked }, content = content) }
        if (picture?.opening == true) Leaving(picture)
    }
}

/** Lies under the form and, once the way opens, over the app. */
@Composable
private fun Picture(staging: Staging, scene: GlimSignInScene) {
    val colors = GlimTheme.colors
    val mark = rememberMark()
    val reach = GlimTheme.motion.signinReach
    AndroidView({ staging.view }, Modifier.fillMaxSize().zIndex(if (staging.opening) 1f else 0f), update = {
        it.show(scene, mark, GlimSignInPage(!colors.isLight, colors.stoneGround.toArgb()), reach)
    })
}

/** The last look of the form, which sinks and fades while the picture opens. */
@Composable
private fun Leaving(staging: Staging) {
    val gone = remember { Animatable(0f) }
    LaunchedEffect(Unit) { gone.animateTo(1f, tween(300, easing = GO)) }
    Spacer(
        Modifier.fillMaxSize().zIndex(2f).graphicsLayer {
            alpha = 1 - gone.value
            translationY = 14.dp.toPx() * gone.value
        }.drawBehind { drawLayer(staging.form) },
    )
}
