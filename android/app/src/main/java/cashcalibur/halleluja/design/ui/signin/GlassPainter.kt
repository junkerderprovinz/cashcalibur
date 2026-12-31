package cashcalibur.halleluja.design.ui.signin

import android.graphics.Canvas
import android.graphics.Paint
import cashcalibur.halleluja.design.logic.scene.BLACK
import cashcalibur.halleluja.design.logic.scene.Glass
import cashcalibur.halleluja.design.logic.scene.Glass.Companion.CORNERS
import cashcalibur.halleluja.design.logic.scene.Moment
import cashcalibur.halleluja.design.logic.scene.WHITE
import cashcalibur.halleluja.design.logic.scene.mixed
import cashcalibur.halleluja.design.logic.scene.withAlpha
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sin

private const val LEAD = 0x101114

/** Half the width of the lead between the panes. */
private const val HALF = 1.5f

/** Where a pane has its own colour on the way from its lit corner to the deep one. */
private const val PLAIN = 0.55f

/** The points of a pane: its middle, its corners, and eight for the lead along each side. */
private const val POINTS = 1 + CORNERS * 9

/** The corners of its triangles: one for each side and six for the lead there. */
private const val ORDER = CORNERS * (3 + 18)

/** Draws all panes with their lead as one mesh. [pixel] is the size of one in dp. */
internal class GlassPainter(private val glass: Glass, private val pixel: Float) : Painter {
    private var points = FloatArray(0)
    private var inks = IntArray(0)
    private var order = ShortArray(0)
    private var used = 0
    private var ordered = 0
    private val cornerX = FloatArray(CORNERS)
    private val cornerY = FloatArray(CORNERS)
    private val mesh = Paint()

    override fun paint(canvas: Canvas, m: Moment) {
        used = 0
        ordered = 0
        for (i in 0 until glass.count) {
            if (glass.alpha[i] <= 0f) continue
            makeRoom()
            val n = turned(i)
            fill(i, n)
            for (k in 0 until n) lead(i, k, (k + 1) % n)
        }
        canvas.drawVertices(Canvas.VertexMode.TRIANGLES, used * 2, points, 0, null, 0, inks, 0, order, 0, ordered, mesh)
    }

    private fun makeRoom() {
        if (inks.size >= used + POINTS && order.size >= ordered + ORDER) return
        points = points.copyOf(max(points.size * 2, 200 * POINTS * 2))
        inks = inks.copyOf(points.size / 2)
        order = order.copyOf(max(order.size * 2, 200 * ORDER))
    }

    /** Puts the corners of pane [i] where it hangs and tells how many there are. */
    private fun turned(i: Int): Int {
        val c = cos(glass.turn[i]) * glass.scale[i]
        val s = sin(glass.turn[i]) * glass.scale[i]
        val n = glass.corners[i]
        for (k in 0 until n) {
            val x = glass.cornerX[i * CORNERS + k]
            val y = glass.cornerY[i * CORNERS + k]
            cornerX[k] = glass.x[i] + x * c - y * s
            cornerY[k] = glass.y[i] + x * s + y * c
        }
        return n
    }

    private fun point(x: Float, y: Float, ink: Int) {
        points[used * 2] = x
        points[used * 2 + 1] = y
        inks[used++] = ink
    }

    private fun triangle(a: Int, b: Int, c: Int) {
        order[ordered++] = a.toShort()
        order[ordered++] = b.toShort()
        order[ordered++] = c.toShort()
    }

    /** Glass made by hand is never one flat colour: each pane runs from a lit corner to a deeper one. */
    private fun fill(i: Int, n: Int) {
        val colour = glass.colour[i]
        val lit = mixed(colour, WHITE, 0.16f + glass.tone[i] * 0.12f)
        val deep = mixed(colour, BLACK, 0.26f)
        fun ink(depth: Float) = (if (depth < PLAIN) mixed(lit, colour, depth / PLAIN) else mixed(colour, deep, (depth - PLAIN) / (1 - PLAIN))).withAlpha(glass.alpha[i])
        val middle = used
        point(glass.x[i], glass.y[i], ink(0.5f))
        for (k in 0 until n) {
            point(cornerX[k], cornerY[k], ink(glass.depth[i * CORNERS + k]))
            triangle(middle, middle + 1 + k, middle + 1 + (k + 1) % n)
        }
    }

    /** The lead along the side from corner [a] to [b], which runs on a little so that no corner stays open. */
    private fun lead(i: Int, a: Int, b: Int) {
        val dx = cornerX[b] - cornerX[a]
        val dy = cornerY[b] - cornerY[a]
        val long = max(0.001f, hypot(dx, dy))
        val alongX = dx / long
        val alongY = dy / long
        val half = HALF * glass.scale[i]
        val on = half * 0.7f
        val ink = LEAD.withAlpha(glass.alpha[i])
        for (row in 0 until 4) {
            val off = when (row) {
                0 -> -half - pixel / 2
                1 -> -half + pixel / 2
                2 -> half - pixel / 2
                else -> half + pixel / 2
            }
            val shade = if (row == 1 || row == 2) ink else LEAD
            point(cornerX[a] - alongX * on - alongY * off, cornerY[a] - alongY * on + alongX * off, shade)
            point(cornerX[b] + alongX * on - alongY * off, cornerY[b] + alongY * on + alongX * off, shade)
        }
        for (strip in 0 until 3) {
            val at = used - 8 + strip * 2
            triangle(at, at + 1, at + 2)
            triangle(at + 1, at + 3, at + 2)
        }
    }
}
