package cashcalibur.halleluja.design.ui.signin

import android.graphics.Canvas
import cashcalibur.halleluja.design.data.Scene
import cashcalibur.halleluja.design.logic.scene.Glass
import cashcalibur.halleluja.design.logic.scene.Grains
import cashcalibur.halleluja.design.logic.scene.Moment
import cashcalibur.halleluja.design.logic.scene.PaperCut
import cashcalibur.halleluja.design.logic.scene.Play
import cashcalibur.halleluja.design.logic.scene.standOf
import kotlin.math.ceil
import kotlin.math.max

/** From the depth of the stone to the gold of the sword. */
private val COLOURS = intArrayOf(0x10243F, 0x1D4370, 0x2F6BB0, 0x5D9BE0, 0xF2C65A)

/** Paints one layer of a picture on a canvas measured in dp. */
internal fun interface Painter {
    fun paint(canvas: Canvas, m: Moment)
}

/** A picture behind the sign-in, ready to be drawn. */
internal class Backdrop(val play: Play, private vararg val painters: Painter) {
    fun paint(canvas: Canvas, density: Float) {
        canvas.save()
        canvas.scale(density, density)
        for (painter in painters) painter.paint(canvas, play.now)
        canvas.restore()
    }
}

/** Makes the picture [scene] for a screen of [w] by [h] dp. It draws the logo several times, so it belongs off the main thread. */
internal fun backdropOf(scene: Scene, accent: String, reach: Float, w: Float, h: Float, density: Float): Backdrop {
    val logo = FramedLogo(accent)
    // Large enough for the phone held either way, since turning it keeps the picture.
    val r = max(standOf(scene, w, h, w, h).r, standOf(scene, h, w, h, w).r)
    val size = ceil(r * 2 * FILL * density).toInt()
    return when (scene) {
        Scene.Paper -> PaperCut(COLOURS).let { Backdrop(Play(scene, it, reach), PaperPainter(it, 1 / density), SheetsPainter(logo.sheets(size))) }
        Scene.Glass -> Glass(COLOURS).let { Backdrop(Play(scene, it, reach), GlassPainter(it, 1 / density), DiscPainter(logo.whole(size), COLOURS)) }
        else -> Grains(FramedLogo.GROW, logo::cells).let { Backdrop(Play(scene, it, reach), GrainsPainter(it, COLOURS)) }
    }
}
