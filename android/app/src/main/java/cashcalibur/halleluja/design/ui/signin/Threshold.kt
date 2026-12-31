package cashcalibur.halleluja.design.ui.signin

import android.os.SystemClock
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import cashcalibur.halleluja.design.data.Scene
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.logic.scene.WHITE
import cashcalibur.halleluja.design.logic.scene.standOf
import cashcalibur.halleluja.design.logic.scene.unit
import cashcalibur.halleluja.design.ui.App
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.isLight
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext

/** The screen in dp and the corner on it where the name and the form begin. */
internal data class FormPlace(val w: Float, val h: Float, val left: Float, val top: Float)

/** The picture behind the sign-in, which all its steps share and which opens the way into the app. */
internal class Staging(val scene: Scene, val reach: Float, val form: GraphicsLayer) {
    private val born = SystemClock.uptimeMillis()
    private val woken = Channel<Unit>(Channel.CONFLATED)

    private var frame by mutableLongStateOf(0L)
    var backdrop: Backdrop? by mutableStateOf(null)

    /** The picture in this frame. Only what draws may read it, because it changes with every one. */
    private val current get() = frame.let { backdrop }
    var place: FormPlace? by mutableStateOf(null)
    var opening by mutableStateOf(false)
        private set
    var over by mutableStateOf(false)
        private set

    /** Whether the page is still coming up. What joins it later does not wait its turn. */
    val fresh get() = SystemClock.uptimeMillis() - born < 1500

    /** Tells the picture what somebody did. */
    fun tell(what: Backdrop.() -> Unit) {
        backdrop?.what() ?: return
        frame++
        woken.trySend(Unit)
    }

    /** Opens the way into the app, or ends at once where nothing moves. */
    fun leave() {
        val play = backdrop?.play
        if (play == null || play.now.still) {
            end()
        } else {
            opening = true
            tell { play.leave() }
        }
    }

    fun end() {
        over = true
        backdrop = null
    }

    suspend fun run(backdrop: Backdrop) {
        val play = backdrop.play
        if (play.now.still) return
        var last = withFrameNanos { it }
        val step = { now: Long ->
            play.pass((now - last) / 1e9f)
            last = now
            frame++
        }
        while (!over) {
            if (play.resting) {
                woken.receive()
                last = withFrameNanos { it }
            }
            withFrameNanos(step)
            if (opening && play.over) end()
        }
    }

    fun draw(scope: DrawScope) = with(scope) {
        val picture = current ?: return@with
        drawIntoCanvas { picture.paint(it.nativeCanvas, density) }
        if (!opening) return@with
        val gone = GO.transform(unit(picture.play.now.away / 0.3f))
        if (gone >= 1f) return@with
        form.alpha = 1 - gone
        form.translationY = 14.dp.toPx() * gone
        drawLayer(form)
    }

    /** How far the app has come up behind the picture, 0 to 1. */
    fun arrived(): Float {
        val play = (if (opening) current else null)?.play ?: return 1f
        return RISE.transform(unit((play.now.away - 0.35f) / 0.8f))
    }

    private companion object {
        val GO = CubicBezierEasing(0.6f, 0f, 0.9f, 0.3f)
    }
}

/** The picture the form stands in, or null where the sign-in is a plain card. */
internal val LocalStaging = staticCompositionLocalOf<Staging?> { null }

/** Shows the picture behind the sign-in while [stage] asks for one, and lets the app come up through it afterwards. */
@Composable
fun Threshold(stage: Stage, content: @Composable () -> Unit) {
    val look = App.look
    val reach = GlimTheme.motion.signinReach
    val form = rememberGraphicsLayer()
    var staging: Staging? by remember { mutableStateOf(null) }
    val asked = stage == Stage.Locked || stage == Stage.Moved
    val shown = staging
    if (asked) {
        if (look.scene == Scene.Plain) staging = null else if (shown == null || shown.opening || shown.over || shown.scene != look.scene || shown.reach != reach) staging = Staging(look.scene, reach, form)
    } else if (shown != null && !shown.opening && !shown.over) {
        if (stage == Stage.Ready) shown.leave() else shown.end()
    }
    val picture = staging?.takeIf { !it.over }
    val touches = if (!asked || picture == null) Modifier else Modifier.pointerInput(picture) {
        awaitPointerEventScope {
            while (true) {
                val finger = awaitPointerEvent(PointerEventPass.Initial).changes.first()
                picture.tell { if (finger.pressed) play.point(finger.position.x / density, finger.position.y / density) else play.lift() }
            }
        }
    }
    Box(Modifier.fillMaxSize().then(touches)) {
        if (picture != null) {
            Directed(picture, look.accent)
            Spacer(Modifier.fillMaxSize().zIndex(if (picture.opening) 1f else 0f).graphicsLayer().drawBehind { picture.draw(this) })
        }
        Box(
            Modifier.fillMaxSize().graphicsLayer {
                val there = picture?.arrived() ?: 1f
                alpha = there
                scaleX = 0.94f + 0.06f * there
                scaleY = scaleX
            },
        ) { CompositionLocalProvider(LocalStaging provides picture.takeIf { asked }, content = content) }
    }
}

/** Makes the picture once the form has its place, keeps it beside the form and moves it while the screen is in front. */
@Composable
private fun Directed(staging: Staging, accent: String) {
    val density = LocalDensity.current.density
    val colors = GlimTheme.colors
    val dark = !colors.isLight
    val ground = colors.stoneGround.toArgb() and WHITE
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(staging, accent) {
        val at = snapshotFlow { staging.place }.filterNotNull().first()
        staging.backdrop = withContext(Dispatchers.Default) {
            backdropOf(staging.scene, accent, staging.reach, at.w, at.h, density).apply {
                play.light(dark, ground)
                play.stand(standOf(staging.scene, at.w, at.h, at.left, at.top))
            }
        }
    }
    val backdrop = staging.backdrop ?: return
    LaunchedEffect(backdrop, dark, ground) { staging.tell { play.light(dark, ground) } }
    LaunchedEffect(backdrop) {
        snapshotFlow { staging.place }.filterNotNull().collect { at -> staging.tell { play.stand(standOf(staging.scene, at.w, at.h, at.left, at.top)) } }
    }
    LaunchedEffect(backdrop, owner) { owner.repeatOnLifecycle(Lifecycle.State.RESUMED) { staging.run(backdrop) } }
}
