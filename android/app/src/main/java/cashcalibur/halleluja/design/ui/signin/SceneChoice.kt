package cashcalibur.halleluja.design.ui.signin

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Scene
import cashcalibur.halleluja.design.data.rgb
import cashcalibur.halleluja.design.logic.scene.WHITE
import cashcalibur.halleluja.design.logic.scene.mixed
import cashcalibur.halleluja.design.logic.scene.standOf
import cashcalibur.halleluja.design.logic.scene.withAlpha
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.PickGrid
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.isLight
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val ORDER = listOf(Scene.Plain, Scene.Paper, Scene.Grains, Scene.Glass)

private fun nameOf(scene: Scene): String = when (scene) {
    Scene.Plain -> t("Plain")
    Scene.Paper -> t("Paper cut")
    Scene.Grains -> t("Particles")
    Scene.Glass -> t("Stained glass")
}

/** Picks what this phone shows behind the sign-in, each as a small picture of the screen. */
@Composable
fun SceneChoice(modifier: Modifier = Modifier) {
    val phone = App.phone
    val name = t("Sign-in screen")
    // Four tiles in a line or two, never three and one.
    PickGrid(modifier.semantics { contentDescription = name }, columns = if (LocalConfiguration.current.screenWidthDp < 600) 2 else 4, gap = GlimMetrics.space6) {
        for (scene in ORDER) SceneTile(scene, phone.look.scene == scene) { phone.look = phone.look.copy(scene = scene) }
    }
}

@Composable
private fun SceneTile(scene: Scene, on: Boolean, onPick: () -> Unit) {
    val c = GlimTheme.colors
    val accent = App.look.accent
    val inks = Inks(!c.isLight, c.stoneGround.toArgb() and WHITE, c.stoneSurface.toArgb() and WHITE, c.stoneText.toArgb() and WHITE)
    val sketch by produceState<ImageBitmap?>(null, scene, accent, inks) {
        value = withContext(Dispatchers.Default) { sketchOf(scene, accent, inks).asImageBitmap() }
    }
    val outline = glimOutline(c.shape.control)
    Column(
        Modifier
            .clip(outline)
            .background(c.stoneSurface2)
            .border(if (on) 3.dp else 1.dp, if (on) c.accent else c.stoneBorder, outline)
            .selectable(on, remember { MutableInteractionSource() }, indication = null, role = Role.RadioButton, onClick = onPick),
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(WIDTH / HEIGHT)) { sketch?.let { Image(it, null, Modifier.matchParentSize()) } }
        GlimText(
            nameOf(scene),
            Modifier.fillMaxWidth().padding(GlimMetrics.space3, GlimMetrics.space4),
            GlimTextStep.Subline,
            if (on) GlimType.strong else GlimType.regular,
            textAlign = TextAlign.Center,
        )
    }
}

/** The small phone a sketch shows, in dp, and how many pixels one of them gets. */
private const val WIDTH = 320f
private const val HEIGHT = 540f
private const val SCALE = 1.5f

internal data class Inks(val dark: Boolean, val ground: Int, val surface: Int, val text: Int)

/** Draws the sign-in with [scene] in small, its form as a few bars. */
internal fun sketchOf(scene: Scene, accent: String, inks: Inks): Bitmap {
    val out = Bitmap.createBitmap((WIDTH * SCALE).toInt(), (HEIGHT * SCALE).toInt(), Bitmap.Config.ARGB_8888)
    val canvas = Canvas(out)
    canvas.drawColor(inks.ground.withAlpha(1f))
    val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    fun bar(x: Float, y: Float, w: Float, h: Float, colour: Int, round: Float) {
        paint.color = colour.withAlpha(1f)
        canvas.drawRoundRect(x, y, x + w, y + h, round, round, paint)
    }
    val top = if (scene == Scene.Plain) 270f else 360f
    if (scene != Scene.Plain) {
        val picture = backdropOf(scene, accent, 0f, WIDTH, HEIGHT, SCALE)
        picture.play.light(inks.dark, inks.ground)
        // The sketch is less tall than a phone, so a large logo would lose the grip of its sword.
        picture.play.stand(standOf(scene, WIDTH, HEIGHT, 24f, top).let { it.copy(r = min(it.r, it.y * 0.8f)) })
        picture.paint(canvas, SCALE)
    }
    canvas.scale(SCALE, SCALE)
    if (scene == Scene.Plain) {
        bar(24f, 120f, 272f, 300f, inks.surface, 20f)
        val half = 48 * FramedLogo.GROW
        canvas.drawBitmap(FramedLogo(accent).whole((half * 2 * SCALE).toInt()), null, RectF(160 - half, 190 - half, 160 + half, 190 + half), paint)
    }
    bar(80f, top, 160f, 28f, mixed(inks.ground, inks.text, 0.8f), 8f)
    bar(100f, top + 46, 120f, 10f, mixed(inks.ground, inks.text, 0.4f), 5f)
    bar(44f, top + 78, 232f, 46f, accent.rgb(), 12f)
    return out
}
