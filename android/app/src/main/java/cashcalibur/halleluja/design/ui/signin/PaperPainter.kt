package cashcalibur.halleluja.design.ui.signin

import android.graphics.Bitmap
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import cashcalibur.halleluja.design.logic.scene.BLACK
import cashcalibur.halleluja.design.logic.scene.Moment
import cashcalibur.halleluja.design.logic.scene.PaperCut
import cashcalibur.halleluja.design.logic.scene.PaperCut.Companion.COS
import cashcalibur.halleluja.design.logic.scene.PaperCut.Companion.EDGE
import cashcalibur.halleluja.design.logic.scene.PaperCut.Companion.SHEETS
import cashcalibur.halleluja.design.logic.scene.PaperCut.Companion.SIN
import cashcalibur.halleluja.design.logic.scene.WHITE
import cashcalibur.halleluja.design.logic.scene.mixed
import cashcalibur.halleluja.design.logic.scene.smooth
import cashcalibur.halleluja.design.logic.scene.unit
import cashcalibur.halleluja.design.logic.scene.withAlpha
import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** How many times smaller the shadows are painted, which makes them soft without rings and cheap enough for every frame. */
private const val SMALL = 6

/** The rows of points around a hole: two for its soft edge and one under the next sheet. */
private const val ROWS = 3

/** How far a sheet reaches under the one that covers it. */
private const val UNDER = 3f

/**
 * Draws the sheets of paper from the inside out, each with its shadow on what lies below it. A sheet is a ring of
 * triangles, because Android would draw such an outline without the graphics chip. [pixel] is the size of one in dp.
 */
internal class PaperPainter(private val paper: PaperCut, private val pixel: Float) : Painter {
    private val points = FloatArray(ROWS * EDGE * 2)
    private val inks = IntArray(ROWS * EDGE)
    private val order = ShortArray((ROWS - 1) * (EDGE - 1) * 6) {
        val at = it / 6
        (at / (EDGE - 1) * EDGE + at % (EDGE - 1) + CORNERS[it % 6]).toShort()
    }
    private val ring = Paint()
    private val lamp = Paint(Paint.ANTI_ALIAS_FLAG or Paint.DITHER_FLAG)
    private var lampLight = -1

    private val hole = Path()

    // Each sheet has its own, since a frame reaches the screen only after all of them were painted.
    private var shadows = emptyList<Bitmap>()
    private var pens = emptyList<Canvas>()
    private val near = Array<BlurMaskFilter?>(SHEETS) { null }
    private val far = Array<BlurMaskFilter?>(SHEETS) { null }
    private var blurredFor = 0f
    private val soft = Paint(Paint.ANTI_ALIAS_FLAG)
    private val shade = Paint(Paint.FILTER_BITMAP_FLAG)
    private val from = Rect()
    private val to = RectF()

    override fun paint(canvas: Canvas, m: Moment) {
        light(canvas, m)
        makeRoom(m)
        for (i in 0 until SHEETS) {
            shadow(canvas, m, i)
            sheet(canvas, m, i)
        }
    }

    /** The light behind all sheets. */
    private fun light(canvas: Canvas, m: Moment) {
        val left = 1 - smooth(0f, 0.5f, m.away)
        if (left <= 0f) return
        if (lampLight != paper.light) {
            lampLight = paper.light
            val light = paper.light.withAlpha(1f)
            lamp.shader = RadialGradient(0f, 0f, 1f, intArrayOf(light, light, paper.glow.withAlpha(1f)), floatArrayOf(0f, 0.667f, 1f), Shader.TileMode.CLAMP)
        }
        lamp.alpha = (left * 255).roundToInt()
        val wide = m.r * 1.2f
        canvas.save()
        canvas.translate(m.x, m.y - m.r * 0.02f)
        canvas.scale(wide, wide)
        canvas.drawCircle(0f, 0f, paper.widest[0] / wide + 0.02f, lamp)
        canvas.restore()
    }

    private fun makeRoom(m: Moment) {
        val wide = ceil(m.w / SMALL).toInt()
        val high = ceil(m.h / SMALL).toInt()
        if (shadows.isEmpty() || shadows[0].width != wide || shadows[0].height != high) {
            shadows = List(SHEETS) { Bitmap.createBitmap(wide, high, Bitmap.Config.ALPHA_8) }
            pens = shadows.map(::Canvas)
        }
        if (blurredFor != m.r) {
            blurredFor = m.r
            for (i in 0 until SHEETS) {
                val t = i / (SHEETS - 1f)
                near[i] = blur(7f / 6 * m.r / FULL)
                far[i] = blur((34 + t * 26) / 6 * m.r / FULL)
            }
        }
    }

    /** The shadow of sheet [i] on everything that shows through its hole. What it casts beside that is covered by the sheets to come. */
    private fun shadow(canvas: Canvas, m: Moment, i: Int) {
        val wide = shadows[i].width
        val high = shadows[i].height
        val x = paper.middleX[i] / SMALL
        val y = paper.middleY[i] / SMALL
        val t = i / (SHEETS - 1f)
        hole.rewind()
        // A rewind also sets the fill type back.
        hole.fillType = Path.FillType.EVEN_ODD
        hole.addRect(-15f, -15f, wide + 15f, high + 15f, Path.Direction.CW)
        for (j in 0 until EDGE - 1) {
            val r = paper.edge[i * EDGE + j] / SMALL
            if (j == 0) hole.moveTo(x + r, y) else hole.lineTo(x + COS[j] * r, y + SIN[j] * r)
        }
        hole.close()
        shadows[i].eraseColor(0)
        cast(pens[i], near[i], 3f * m.r / FULL, if (m.dark) 0.55f else 0.2f)
        cast(pens[i], far[i], (12 + t * 10) * m.r / FULL, if (m.dark) 0.62f else 0.3f)

        val reach = paper.widest[i] / SMALL + 1
        from.set(max(0f, x - reach).toInt(), max(0f, y - reach).toInt(), min(wide.toFloat(), ceil(x + reach)).toInt(), min(high.toFloat(), ceil(y + reach)).toInt())
        if (from.isEmpty) return
        to.set(from)
        to.set(to.left * SMALL, to.top * SMALL, to.right * SMALL, to.bottom * SMALL)
        shade.color = paper.shade.withAlpha(1f)
        canvas.drawBitmap(shadows[i], from, to, shade)
    }

    private fun cast(pen: Canvas, blur: BlurMaskFilter?, drop: Float, alpha: Float) {
        soft.maskFilter = blur
        soft.color = BLACK.withAlpha(alpha)
        pen.save()
        pen.translate(0f, drop / SMALL)
        pen.drawPath(hole, soft)
        pen.restore()
    }

    private fun sheet(canvas: Canvas, m: Moment, i: Int) {
        val last = i == SHEETS - 1
        val tone = paper.tone[i]
        val lit = if (last) tone else mixed(tone, WHITE, if (m.dark) 0.13f else 0.2f)
        val deep = if (last) tone else mixed(tone, BLACK, if (m.dark) 0.26f else 0.1f)
        val span = m.r * 2.6f * 4
        val beyond = hypot(m.w, m.h) * 1.5f
        for (row in 0 until ROWS) {
            val outside = row == ROWS - 1
            val from = if (outside && !last) i + 1 else i
            val x = paper.middleX[from]
            val y = paper.middleY[from]
            for (j in 0 until EDGE) {
                val r = if (outside && last) beyond else paper.edge[from * EDGE + j] + if (outside) UNDER else (row - 0.5f) * pixel
                val at = row * EDGE + j
                val px = x + COS[j] * r
                val py = y + SIN[j] * r
                points[at * 2] = px
                points[at * 2 + 1] = py
                // The light falls from the top left.
                val depth = unit((px - m.x + py - m.y) / span + 0.5f)
                val ink = if (depth < 0.5f) mixed(lit, tone, depth * 2) else mixed(tone, deep, depth * 2 - 1)
                inks[at] = if (row == 0) ink else ink.withAlpha(1f)
            }
        }
        canvas.drawVertices(Canvas.VertexMode.TRIANGLES, points.size, points, 0, null, 0, inks, 0, order, 0, order.size, ring)
    }

    private companion object {
        /** The radius of the logo's place for which the shadows are measured. */
        const val FULL = 270f

        /** The two triangles between a point, the next one and the same two of the row outside. */
        val CORNERS = intArrayOf(0, 1, EDGE, 1, EDGE + 1, EDGE)
    }
}
