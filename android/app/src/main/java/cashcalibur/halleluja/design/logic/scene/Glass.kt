package cashcalibur.halleluja.design.logic.scene

import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

private const val RED = 0xAA2628

/** Bronze to pale gold, the metal of the logo, for the panes around it. */
private val METAL = intArrayOf(0x4A2E12, 0x825824, 0xBE8834, 0xE6BC59, 0xFADE9C)

/** How far each of the three kinds of ring reaches, in steps. */
private val RINGS = floatArrayOf(0.62f, 1.4f, 0.75f)

/** Leaded glass around the logo, a rose window whose light wanders and which comes apart towards the form. */
class Glass(colours: IntArray) : Cast {
    // Without the metal at the end, which would turn blue panes green.
    private val cool = IntArray(5) { if (it < 4) colours[it] else mixed(colours[3], WHITE, 0.45f) }

    /** A pane is one place in each of these lists, with [CORNERS] places in the ones of its corners. */
    var count = 0
        private set
    var corners = IntArray(0)
        private set

    /** The corners as seen from the middle of their pane. */
    var cornerX = FloatArray(0)
        private set
    var cornerY = FloatArray(0)
        private set

    /** How far a corner lies on the way from the lit end of its pane to the deep one, 0 to 1. */
    var depth = FloatArray(0)
        private set

    /** How bright a pane is by itself. */
    var tone = FloatArray(0)
        private set
    private var midX = FloatArray(0)
    private var midY = FloatArray(0)

    /** How far a pane lies from the rim of the middle one. */
    private var far = FloatArray(0)
    private var own = FloatArray(0)
    private var size = FloatArray(0)
    private var metal = BooleanArray(0)

    /** Where and how a pane is drawn. One with an [alpha] of 0 is not. */
    var x = FloatArray(0)
        private set
    var y = FloatArray(0)
        private set
    var turn = FloatArray(0)
        private set
    var scale = FloatArray(0)
        private set
    var alpha = FloatArray(0)
        private set
    var colour = IntArray(0)
        private set

    private fun makeRoom(panes: Int) {
        if (panes <= corners.size) return
        val n = max(panes, corners.size * 2)
        corners = corners.copyOf(n)
        cornerX = cornerX.copyOf(n * CORNERS)
        cornerY = cornerY.copyOf(n * CORNERS)
        depth = depth.copyOf(n * CORNERS)
        tone = tone.copyOf(n)
        midX = midX.copyOf(n)
        midY = midY.copyOf(n)
        far = far.copyOf(n)
        own = own.copyOf(n)
        size = size.copyOf(n)
        metal = metal.copyOf(n)
        x = x.copyOf(n)
        y = y.copyOf(n)
        turn = turn.copyOf(n)
        scale = scale.copyOf(n)
        alpha = alpha.copyOf(n)
        colour = colour.copyOf(n)
    }

    /** Adds a corner to the pane that is being cut, at the angle [a] on the ring [r]. */
    private fun on(m: Moment, r: Float, a: Float) {
        val at = count * CORNERS + corners[count]++
        cornerX[at] = m.x + sin(a) * r
        cornerY[at] = m.y - cos(a) * r
    }

    /** Finishes the pane that is being cut, or drops it where nobody would see it. */
    private fun pane(m: Moment, step: Float, bright: Float) {
        val i = count
        val from = i * CORNERS
        val n = corners[i]
        var x = 0f
        var y = 0f
        for (k in from until from + n) {
            x += cornerX[k] / n
            y += cornerY[k] / n
        }
        if (x < -step * 2 || x > m.w + step * 2 || y < -step * 2 || y > m.h + step * 2) {
            corners[i] = 0
            return
        }
        var most = 0f
        for (k in from until from + n) {
            cornerX[k] -= x
            cornerY[k] -= y
            most = max(most, hypot(cornerX[k], cornerY[k]))
        }
        own[i] = rand(i + 9)
        val lit = (own[i] * 2 - 1) * 3
        for (k in from until from + n) depth[k] = (1 - (cornerX[k] * sin(lit) - cornerY[k] * cos(lit)) / most) / 2
        midX[i] = x
        midY[i] = y
        tone[i] = bright
        size[i] = most
        far[i] = hypot(x - m.x, y - m.y) - m.r
        metal[i] = far[i] / m.r < 0.22f + own[i] * 0.42f
        count++
        makeRoom(count + 1)
        corners[count] = 0
    }

    /** Adds four corners, each by its ring and its angle, and finishes the pane with them. */
    private fun four(m: Moment, step: Float, bright: Float, r1: Float, a1: Float, r2: Float, a2: Float, r3: Float, a3: Float, r4: Float, a4: Float) {
        on(m, r1, a1)
        on(m, r2, a2)
        on(m, r3, a3)
        on(m, r4, a4)
        pane(m, step, bright)
    }

    override fun lay(m: Moment) {
        val step = max(54f, min(m.w, m.h) / 8.5f)
        val end = hypot(max(m.x, m.w - m.x), max(m.y, m.h - m.y)) + step
        count = 0
        makeRoom(1)
        corners[0] = 0
        // Three kinds of ring take turns. Each ring's lead lines meet the next one's, so the number of panes only
        // doubles where they would grow too wide.
        var panes = max(12, (m.r * TURN / step / 4).roundToInt() * 4)
        var k = 0
        var r = m.r
        while (r < end) {
            val kind = k % 3
            val outer = r + step * RINGS[kind]
            val mid = (r + outer) / 2
            val width = TURN / panes
            val cut = outer * width > step * 1.5f
            for (i in 0 until panes) {
                val a = i * width
                val l = a - width / 2
                val e = a + width / 2
                val more = rand(k * 31 + i * 7) * 0.12f
                if (kind == 1) {
                    val west = a - width * 0.3f
                    val east = a + width * 0.3f
                    four(m, step, 0.95f + more, r, a, mid, east, outer, a, mid, west)
                    four(m, step, 0.12f + more, r, l, r, a, mid, west, mid, l)
                    four(m, step, 0.12f + more, r, a, r, e, mid, e, mid, east)
                    four(m, step, 0.4f + more, mid, l, mid, west, outer, a, outer, l)
                    four(m, step, 0.4f + more, mid, east, mid, e, outer, e, outer, a)
                } else if (kind == 2 && cut) {
                    four(m, step, 0.3f + more, r, l, r, a, outer, a, outer, l)
                    four(m, step, 0.64f + more, r, a, r, e, outer, e, outer, a)
                } else if (kind == 2) {
                    on(m, r, l)
                    on(m, r, a)
                    four(m, step, (if (i % 2 == 1) 0.3f else 0.64f) + more, r, e, outer, e, outer, a, outer, l)
                } else {
                    four(m, step, 0.62f + more, r, l, r, a, r, e, outer, a)
                    four(m, step, 0.05f + more, r, e, outer, a, outer, e, outer, a + width)
                }
            }
            r = outer
            if (kind == 2 && cut) panes *= 2
            k++
        }
    }

    private fun near(i: Int, x: Float, y: Float, r: Float): Float {
        val dx = midX[i] - x
        val dy = midY[i] - y
        return exp(-(dx * dx + dy * dy) / (r * r))
    }

    override fun move(m: Moment) {
        val s = m.s
        val wide = hypot(m.w, m.h) / 2
        val beam = max(m.w, m.h) * 0.36f
        val red = unit(1 - m.bad / 0.9f) * 0.65f
        val sunX = m.w * (0.5f + 0.42f * sin(s * 0.23f))
        val sunY = m.h * (0.42f + 0.36f * cos(s * 0.31f))
        val moonX = m.w * (0.5f + 0.45f * cos(s * 0.17f + 2))
        val moonY = m.h * (0.5f + 0.4f * sin(s * 0.21f + 1))
        for (i in 0 until count) {
            alpha[i] = 0f
            val come = if (m.still) 1f else easeOut((s - 0.05f - far[i] / wide * 0.7f) / 0.55f)
            val gone = if (m.away > 0f) unit((m.away - far[i] / wide * 0.38f) / 0.75f).let { it * it } else 0f
            // How far the pane has come loose towards the form, 0 to 1.
            val loose = smooth(m.wall * 0.655f, m.wall * 0.985f, if (m.narrow) midY[i] + (own[i] - 0.5f) * 0.09f * m.h else midX[i] + (own[i] - 0.5f) * 0.09f * m.w)
            if (come == 0f || loose >= 1f || gone >= 1f) continue

            val spin = own[i] * 2 - 1
            val sway = loose * sin(s * 0.8f + spin * 9)
            scale[i] = (1 - gone * 0.75f) * (0.3f + 0.7f * come) * (1 - loose * 0.62f)
            x[i] = midX[i] + (midX[i] - m.x) * gone * 1.5f + loose * (24 + spin * 40) + sway * 5
            y[i] = midY[i] + (midY[i] - m.y) * gone * 1.5f + loose * spin * 36 + sway * 7
            turn[i] = spin * (gone * 2.4f + (1 - come) * 0.9f + loose * 1.1f) + sway * 0.05f
            // A shard that drifts towards the form is gone before it gets there.
            val edge = (if (m.narrow) y[i] else x[i]) + size[i] * scale[i]
            alpha[i] = come * (1 - gone) * (1 - loose * loose * 0.7f) * if (m.away > 0f) 1f else unit((m.wall - edge) / 60)

            var light = 0.02f + tone[i] * 0.56f + near(i, sunX, sunY, beam) * 0.45f + near(i, moonX, moonY, beam * 0.8f) * 0.3f + sin(s * 0.9f + tone[i] * 30) * 0.03f
            if (m.touched) light += near(i, m.touchX, m.touchY, 150f) * 0.4f * m.reach
            if (m.struck < 1f) {
                val ring = (far[i] - m.struck * 900) / 90
                light += exp(-ring * ring) * 0.5f * (1 - m.struck)
            }
            val ramp = if (metal[i]) METAL else cool
            val step = min(0.999f, unit(light * 0.9f)) * (ramp.size - 1)
            val low = step.toInt()
            colour[i] = mixed(mixed(ramp[low], ramp[low + 1], step - low), RED, red * near(i, m.x, m.y, wide))
        }
    }

    companion object {
        /** The most corners a pane has. */
        const val CORNERS = 6
    }
}
