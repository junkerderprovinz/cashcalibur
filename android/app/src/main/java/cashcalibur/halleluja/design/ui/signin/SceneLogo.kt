package cashcalibur.halleluja.design.ui.signin

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import androidx.compose.animation.core.CubicBezierEasing
import cashcalibur.halleluja.design.logic.scene.Moment
import cashcalibur.halleluja.design.logic.scene.WHITE
import cashcalibur.halleluja.design.logic.scene.mixed
import cashcalibur.halleluja.design.logic.scene.unit
import cashcalibur.halleluja.design.logic.scene.withAlpha
import kotlin.math.roundToInt

/** How much of its place the logo fills. */
internal const val FILL = 0.74f * FramedLogo.GROW

/** How far the light around the disc of glass reaches. */
private const val HALO = 90f
private const val RIM = 0xC8963F

internal val RISE = CubicBezierEasing(0.16f, 1f, 0.3f, 1f)
private val LAY = CubicBezierEasing(0.2f, 0.9f, 0.25f, 1.12f)
private val SLIP = CubicBezierEasing(0f, 0f, 0.58f, 1f)
private val OFF = CubicBezierEasing(0.5f, 0f, 0.9f, 0.5f)
private val THROUGH = CubicBezierEasing(0.7f, 0f, 0.84f, 0f)
private val GLINT = CubicBezierEasing(0.42f, 0f, 0.58f, 1f)

/** How one sheet of the logo lies: moved by shares of its size, turned by degrees. */
internal class SheetPose {
    var x = 0f
    var y = 0f
    var turn = 0f
    var slide = 0f
    var scale = 1f
    var alpha = 1f

    /** Takes the pose of sheet [n] of [count]. Each is laid on the one before, slips aside on a refusal and flies off on the way in. */
    fun take(n: Int, count: Int, m: Moment) {
        val lay = (m.s - 0.55f - n * 0.17f) / 0.8f
        val left = 1 - LAY.transform(unit(lay))
        val last = n == count - 1
        x = left * if (last) 0.01f else if (n % 2 == 1) 0.09f else -0.09f
        y = left * if (last) -0.34f else -0.16f
        turn = left * if (last) 4f else if (n % 2 == 1) 16f else -16f
        scale = 1 + 0.55f * left
        alpha = unit(LAY.transform(unit(lay / 0.45f)))

        val off = n - (count - 1) / 2f
        val slip = SLIP.transform(unit((m.bad - n * 0.035f) / 0.5f))
        val by = off * m.reach
        turn += through(slip, by * 4, by * -2.4f)
        slide = through(slip, by * 0.04f, 0f)

        if (m.away > 0f) {
            val go = OFF.transform(unit((m.away - (count - 1 - n) * 0.055f) / 0.5f))
            y -= 0.06f * go
            turn += off * 9 * go
            scale *= 1 + (0.7f + n * 0.35f) * go
            alpha *= 1 - go
        }
    }

    /** A value that goes from 0 to [first], on to [second] and back to 0. */
    private fun through(t: Float, first: Float, second: Float) = when {
        t < 0.3f -> first * t / 0.3f
        t < 0.6f -> first + (second - first) * (t - 0.3f) / 0.3f
        else -> second * (1 - t) / 0.4f
    }
}

/** The logo as sheets of paper on top of each other. */
internal class SheetsPainter(private val sheets: List<Bitmap>) : Painter {
    private val pose = SheetPose()
    private val at = RectF()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

    override fun paint(canvas: Canvas, m: Moment) {
        val side = m.r * 2 * FILL * (1 + FramedLogo.ROOM * 2)
        at.set(-side / 2, -side / 2, side / 2, side / 2)
        for (n in sheets.indices) {
            pose.take(n, sheets.size, m)
            if (pose.alpha <= 0f) continue
            paint.alpha = (pose.alpha * 255).roundToInt()
            canvas.save()
            canvas.translate(m.x + pose.x * side, m.y + pose.y * side)
            canvas.rotate(pose.turn)
            canvas.translate(pose.slide * side, 0f)
            canvas.scale(pose.scale, pose.scale)
            canvas.drawBitmap(sheets[n], null, at, paint)
            canvas.restore()
        }
    }
}

/** The logo on a disc with a golden rim, which grows in and flies past on the way in. */
internal class DiscPainter(private val logo: Bitmap, private val colours: IntArray) : Painter {
    private val outline = logo.extractAlpha()
    private val at = RectF()
    private val matrix = Matrix()
    private val halo = Paint(Paint.ANTI_ALIAS_FLAG or Paint.DITHER_FLAG)
    private val disc = Paint(Paint.ANTI_ALIAS_FLAG or Paint.DITHER_FLAG)
    private val picture = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val rim = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 4f
        color = RIM.withAlpha(1f)
    }

    /** The band of light across a logo of size 1, which leans by 15 degrees. */
    private val band = LinearGradient(
        -0.2588f, -0.0694f, 0.2588f, 0.0694f,
        intArrayOf(WHITE, WHITE.withAlpha(0.6f), WHITE.withAlpha(0.8f), WHITE.withAlpha(0.6f), WHITE), floatArrayOf(0f, 0.4375f, 0.5f, 0.5625f, 1f), Shader.TileMode.CLAMP,
    )
    private val glint = Paint(Paint.FILTER_BITMAP_FLAG).apply {
        shader = band
        color = Color.BLACK
        alpha = (0.55f * 255).roundToInt()
    }
    private var laidR = 0f
    private var laidGround = -1

    private fun lay(m: Moment) {
        if (m.r == laidR && m.ground == laidGround) return
        laidR = m.r
        laidGround = m.ground
        val end = m.r + HALO
        val metal = colours[4]
        // The shadow of a disc fades like the blurred edge it is.
        halo.shader = RadialGradient(
            0f, 0f, end,
            intArrayOf(metal.withAlpha(0.275f), metal.withAlpha(0.275f), metal.withAlpha(0.17f), metal.withAlpha(0.087f), metal.withAlpha(0.037f), metal),
            floatArrayOf(0f, m.r / end, (m.r + HALO / 4) / end, (m.r + HALO / 2) / end, (m.r + HALO * 3 / 4) / end, 1f), Shader.TileMode.CLAMP,
        )
        disc.shader = RadialGradient(0f, m.r * -0.24f, m.r * 1.083f, mixed(m.ground, colours[3], 0.18f).withAlpha(1f), m.ground.withAlpha(1f), Shader.TileMode.CLAMP)
    }

    override fun paint(canvas: Canvas, m: Moment) {
        val grow = RISE.transform(unit((m.s - 0.15f) / 0.8f))
        val alpha = grow * (1 - THROUGH.transform(unit((m.away - 0.6f) / 0.4f)))
        if (alpha <= 0f) return
        lay(m)
        val scale = (0.6f + 0.4f * grow) * (1 + 3.5f * THROUGH.transform(unit(m.away)))
        val end = m.r + HALO
        canvas.save()
        canvas.translate(m.x, m.y)
        canvas.scale(scale, scale)
        if (alpha < 1f) canvas.saveLayerAlpha(-end, -end, end, end, (alpha * 255).roundToInt())
        canvas.drawCircle(0f, 0f, end, halo)
        canvas.drawCircle(0f, 0f, m.r + 1, disc)
        canvas.drawCircle(0f, 0f, m.r + 2, rim)

        val rise = RISE.transform(unit((m.s - 0.45f) / 0.9f))
        val side = m.r * 2 * FILL
        at.set(-side / 2, -side / 2, side / 2, side / 2)
        at.offset(0f, 18 * (1 - rise))
        picture.alpha = (rise * 255).roundToInt()
        canvas.drawBitmap(logo, null, at, picture)
        val shine = (m.s - 1.5f) / 1.7f
        if (shine > 0f && shine < 1f && m.away == 0f) {
            matrix.setScale(side, side)
            matrix.postTranslate(side * (-1.76f + 3.52f * GLINT.transform(shine)), at.centerY())
            band.setLocalMatrix(matrix)
            canvas.drawBitmap(outline, null, at, glint)
        }
        if (alpha < 1f) canvas.restore()
        canvas.restore()
    }
}
