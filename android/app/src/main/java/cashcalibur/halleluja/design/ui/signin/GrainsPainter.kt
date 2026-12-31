package cashcalibur.halleluja.design.ui.signin

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.Shader
import cashcalibur.halleluja.design.logic.scene.Grains
import cashcalibur.halleluja.design.logic.scene.Moment
import cashcalibur.halleluja.design.logic.scene.mixed
import cashcalibur.halleluja.design.logic.scene.smooth
import cashcalibur.halleluja.design.logic.scene.withAlpha
import kotlin.math.min
import kotlin.math.roundToInt

/** How many grains go into one mesh, whose corners are counted in 16 bits. */
private const val BATCH = 16000

private const val HALO_STEPS = 6

/** Draws the grains as one mesh of squares, since a call for each of them would take longer than a frame. */
internal class GrainsPainter(private val grains: Grains, private val colours: IntArray) : Painter {
    private var points = FloatArray(0)
    private var inks = IntArray(0)
    private var shown = FloatArray(0)
    private val mesh = Paint()
    private val order = ShortArray(BATCH * 6) { (it / 6 * 4 + CORNERS[it % 6]).toShort() }
    private val glow = Paint(Paint.DITHER_FLAG)
    private var glowsDark: Boolean? = null

    override fun paint(canvas: Canvas, m: Moment) {
        light(canvas, m)
        val n = grains.count
        if (points.size != n * 8) {
            points = FloatArray(n * 8)
            inks = IntArray(n * 4)
            shown = FloatArray(n) { -1f }
        }
        for (i in 0 until n) {
            val x = grains.x[i]
            val y = grains.y[i]
            val endX = x + grains.side[i]
            val endY = y + grains.side[i]
            val p = i * 8
            points[p] = x
            points[p + 1] = y
            points[p + 2] = endX
            points[p + 3] = y
            points[p + 4] = endX
            points[p + 5] = endY
            points[p + 6] = x
            points[p + 7] = endY
            if (shown[i] != grains.alpha[i]) {
                shown[i] = grains.alpha[i]
                inks.fill(grains.colour[i].withAlpha(shown[i]), i * 4, i * 4 + 4)
            }
        }
        var from = 0
        while (from < n) {
            val some = min(BATCH, n - from)
            canvas.drawVertices(Canvas.VertexMode.TRIANGLES, some * 8, points, from * 8, null, 0, inks, from * 4, order, 0, some * 6, mesh)
            from += some
        }
    }

    private fun light(canvas: Canvas, m: Moment) {
        val left = 1 - smooth(0.4f, 1f, m.away)
        if (left <= 0f) return
        if (glowsDark != m.dark) {
            glowsDark = m.dark
            val from = if (m.dark) colours[2] else colours[3]
            val strength = if (m.dark) 0.34f else 0.26f
            val steps = IntArray(HALO_STEPS) { i -> (i / (HALO_STEPS - 1f)).let { mixed(from, colours[2], it).withAlpha(strength * (1 - it)) } }
            glow.shader = RadialGradient(0f, 0f, 1f, steps, null, Shader.TileMode.CLAMP)
        }
        glow.alpha = (left * 255).roundToInt()
        val wide = m.r * 2.4f
        canvas.save()
        canvas.translate(m.x, m.y)
        canvas.scale(wide, wide)
        canvas.drawCircle(0f, 0f, 1f, glow)
        canvas.restore()
    }

    private companion object {
        /** The two triangles of a square. */
        val CORNERS = intArrayOf(0, 1, 2, 0, 2, 3)
    }
}
