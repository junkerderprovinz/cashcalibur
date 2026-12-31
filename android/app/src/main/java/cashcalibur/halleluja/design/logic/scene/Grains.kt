package cashcalibur.halleluja.design.logic.scene

import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

/** How many grains out of one never settle. */
private const val LOOSE = 0.075f

/** The alpha from which a cell of the logo becomes a grain. */
private const val SOLID = 130

/**
 * The logo out of thousands of loose grains. A finger blows them apart, and every key sends a wave through them.
 * [raster] draws the logo on a square of so many cells, and [grow] is how much larger that square is than the logo.
 */
class Grains(private val grow: Float, private val raster: (Int) -> IntArray) : Cast {
    private var rows = 0

    /** A grain is one place in each of these lists. The settled ones come first. */
    var count = 0
        private set
    var settled = 0
        private set
    var x = FloatArray(0)
        private set
    var y = FloatArray(0)
        private set
    var alpha = FloatArray(0)
        private set
    var side = FloatArray(0)
        private set
    var colour = IntArray(0)
        private set
    private var vx = FloatArray(0)
    private var vy = FloatArray(0)
    private var u = FloatArray(0)
    private var v = FloatArray(0)
    private var own = FloatArray(0)

    override fun lay(m: Moment) {
        val n = ((if (m.narrow) 156 else 164) * grow).roundToInt()
        if (n == rows) return
        rows = n
        val cells = raster(n)
        val solid = cells.indices.filter { cells[it] ushr 24 >= SOLID }
        val loose = solid.filter { rand(it * 4) < LOOSE }
        val all = (solid + loose).toIntArray()
        settled = solid.size
        count = all.size
        own = FloatArray(count) { rand(all[it] * 4) }
        u = FloatArray(count) { all[it] % n / n.toFloat() - 0.5f }
        v = FloatArray(count) { all[it] / n / n.toFloat() - 0.5f }
        colour = IntArray(count) { cells[all[it]] and 0xF8F8F8 }
        x = FloatArray(count) { rand(all[it] * 4 + 1).let { a -> if (m.narrow) a * m.w else -60 - a * m.w * 0.6f } }
        y = FloatArray(count) { rand(all[it] * 4 + 2).let { a -> if (m.narrow) -40 - a * m.h * 0.7f else a * m.h } }
        vx = FloatArray(count)
        vy = FloatArray(count)
        alpha = FloatArray(count)
        side = FloatArray(count)
    }

    override fun move(m: Moment) {
        val dt = m.dt
        val leaving = m.away > 0f
        val size = m.r * 2 * grow
        val cell = size / rows
        val falling = m.bad < 0.75f
        val ring = if (m.struck < 0.7f) m.struck * m.r * 3.4f else -1f
        val pull = 60 * min(1f, m.s / 1.4f)
        val damp = exp(-dt * if (leaving) 0.6f else 7f)
        val wide = m.r * 0.42f
        for (i in 0 until count) {
            val q = own[i]
            val homeX = m.x + u[i] * size
            val homeY = m.y + v[i] * size
            var toX = homeX
            var toY = homeY
            var px = x[i]
            var py = y[i]
            var t = 0f
            if (i >= settled) {
                // A loose grain travels along a slow stream that leaves the logo and comes back.
                t = (m.s * (0.07f + q) + q * 90) % 1
                val weave = sin(t * (if (m.narrow) 9 else 7) + q * 99) * (if (m.narrow) 34 else 60) * t
                if (m.narrow) {
                    toX += weave
                    toY += t * t * min(m.h * 0.3f, m.wall - homeY)
                } else {
                    toX += t * t * min(m.w * 0.34f, m.wall - homeX)
                    toY += weave
                }
                if (t < 0.02f) {
                    px = homeX
                    py = homeY
                }
            }
            var fx = vx[i]
            var fy = vy[i]
            if (m.still) {
                px = toX
                py = toY
            } else {
                if (leaving) {
                    val wind = 2600 * (0.4f + q * 12 % 1) * min(1f, m.away * 2.4f)
                    fx += ((if (m.narrow) 0f else wind) + sin(py * 0.02f + m.s * 5) * 900) * dt
                    fy += ((if (m.narrow) wind else 0f) + cos(px * 0.02f + m.s * 4) * 900) * dt
                } else if (falling) {
                    fy += (525 + q * 3150) * dt
                } else {
                    fx += (toX - px) * pull * dt
                    fy += (toY - py) * pull * dt
                }
                if (m.touched && !leaving) {
                    val dx = px - m.touchX
                    val dy = py - m.touchY
                    val near = max(0.001f, sqrt(dx * dx + dy * dy))
                    if (near < wide) {
                        val push = (1 - near / wide) * 9000 * m.reach * dt / near
                        fx += (dx - dy * 0.5f) * push
                        fy += (dy + dx * 0.5f) * push
                    }
                }
                if (ring >= 0) {
                    val dx = px - m.x
                    val dy = py - m.y
                    val far = max(0.001f, sqrt(dx * dx + dy * dy))
                    val push = max(0f, 1 - abs(far - ring) / 34) * 5200 * dt / far
                    fx += dx * push
                    fy += dy * push
                }
                fx *= damp
                fy *= damp
                px += fx * dt
                py += fy * dt
                if (falling && py > m.h - 4) {
                    py = m.h - 4
                    fy = 0f
                }
            }
            x[i] = px
            y[i] = py
            vx[i] = fx
            vy[i] = fy
            alpha[i] = (1 - t) * if (leaving) 1 - smooth(0.35f + q * 0.3f, 1.1f, m.away) else 1f
            // A grain is a little larger than its cell, so the logo shows no grid.
            side[i] = cell * if (i < settled) 1.3f else 1.05f - t * 0.6f
        }
    }
}
