package cashcalibur.halleluja.design.logic.scene

import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

private const val GOLD = 0xF2CC76
private const val RED = 0xB2262A

/** How far out the outermost sheet's edge lies, in radii of the innermost. */
private const val OUT = 2.8f

/** Sheets of cut paper, one behind the other. Each hangs on its own spring and slides away from the finger by itself. */
class PaperCut(private val colours: IntArray) : Cast {
    private val x = FloatArray(SHEETS)
    private val y = FloatArray(SHEETS)
    private val grow = FloatArray(SHEETS)
    private val turn = FloatArray(SHEETS)
    private val vx = FloatArray(SHEETS)
    private val vy = FloatArray(SHEETS)
    private val vgrow = FloatArray(SHEETS)
    private val vturn = FloatArray(SHEETS)
    private var hover = 0f
    private var leanX = 0f
    private var leanY = 0f
    private var stretch = 1f

    /** The middle of the hole in each sheet. */
    val middleX = FloatArray(SHEETS)
    val middleY = FloatArray(SHEETS)

    /** How far the edge of a hole lies from its middle, [EDGE] values for each sheet, along [COS] and [SIN]. */
    val edge = FloatArray(SHEETS * EDGE)

    /** The furthest of them for each sheet. */
    val widest = FloatArray(SHEETS)
    val tone = IntArray(SHEETS)
    var shade = 0
        private set
    var light = 0
        private set
    var glow = 0
        private set

    /** How far out the edge of a sheet lies, in radii of the innermost. [t] runs from 0 at the logo to 1. */
    private fun out(t: Float) = 1 + (t * 1.35f + t * t * 0.45f) * stretch

    // On a tall screen the sheets spread further, so that they still run out of the picture.
    override fun lay(m: Moment) {
        stretch = max(1f, (hypot(m.x, m.y) * 1.1f / m.r - 1) / (OUT - 1))
    }

    override fun move(m: Moment) {
        if (!m.still) swing(m)
        val hurt = if (m.bad < 0.9f) sin(m.bad / 0.9f * TURN / 2) else 0f
        for (i in 0 until SHEETS) cut(m, i, hurt)
        paint(m, hurt)
    }

    private fun swing(m: Moment) {
        val px = if (m.touched) (m.touchX - m.x) / m.r else 0f
        val py = if (m.touched) (m.touchY - m.y) / m.r else 0f
        val away = max(0.001f, hypot(px, py))
        val over = if (m.touched) 1 - smooth(1.9f, 3f, away) else 0f
        // The sheets follow the finger with some weight, and sway a little without one.
        val go = 1 - exp(-m.dt * 5.5f)
        hover += (over - hover) * go
        leanX += ((if (m.touched) px else sin(m.s * 0.4f) * 0.5f) - leanX) * go
        leanY += ((if (m.touched) py else cos(m.s * 0.33f) * 0.5f) - leanY) * go
        val lean = max(0.001f, hypot(leanX, leanY))
        val slide = min(1.6f, lean) * 0.13f * m.reach / lean
        // The innermost sheet frames the logo, and the logo lies still.
        for (i in 1 until SHEETS) {
            val t = i / (SHEETS - 1f)
            val side = if (i % 2 == 1) 1 else -1
            val middle = (out(t) + out(min(1f, t + 1 / (SHEETS - 1f)))) / 2 * (1 + hover * 0.3f)
            // The sheet under the finger goes furthest, its neighbours less and to the other side.
            val close = over * exp(-((away - middle) / 0.34f).pow(2)) * m.reach
            val push = close * 0.34f * min(1f, 0.35f + t) / away
            val aside = side * over * m.reach * (0.07f + t * 0.12f) / away
            val drift = 0.012f + t * 0.03f
            val stiff = 70 - t * 44 - i % 3 * 7
            val drag = sqrt(stiff) * 1.15f
            val toX = -leanX * slide * t + px * push - py * aside + sin(m.s * 0.5f + i * 2.1f) * drift
            val toY = -leanY * slide * t + py * push + px * aside + cos(m.s * 0.43f + i * 1.7f) * drift
            val toGrow = hover * m.reach * (0.03f + t * 0.55f) + close * 0.16f
            val toTurn = side * (over * m.reach * 0.16f + close * 0.3f)
            vx[i] += ((toX - x[i]) * stiff - vx[i] * drag) * m.dt
            vy[i] += ((toY - y[i]) * stiff - vy[i] * drag) * m.dt
            vgrow[i] += ((toGrow - grow[i]) * stiff - vgrow[i] * drag) * m.dt
            vturn[i] += ((toTurn - turn[i]) * stiff - vturn[i] * drag) * m.dt
            x[i] += vx[i] * m.dt
            y[i] += vy[i] * m.dt
            grow[i] += vgrow[i] * m.dt
            turn[i] += vturn[i] * m.dt
        }
    }

    /** Cuts the hole of sheet [i]. */
    private fun cut(m: Moment, i: Int, hurt: Float) {
        val t = i / (SHEETS - 1f)
        val come = if (m.still) 1f else easeOut((m.s - 0.1f - (1 - t) * 0.5f) / 1.1f)
        val gone = if (m.away > 0f) max(0f, m.away - (SHEETS - 1 - i) * 0.035f).pow(2.4f) * hypot(m.w, m.h) * 1.7f else 0f
        val lobes = 3 + i % 3
        val uneven = 0.022f + t * 0.055f
        val spin = m.s * (if (i % 2 == 1) 0.04f else -0.034f) + i * 1.9f + turn[i]
        val wave = max(0f, 1 - abs(m.struck * 11 - i) / 1.8f) * 0.04f
        val radius = m.r * (out(t) + grow[i]) * (0.15f + come * 0.85f) * (1 + wave - hurt * 0.09f * (1 - t * 0.4f))
        val dx = x[i] * m.r
        val dy = y[i] * m.r
        val lean = max(0.001f, hypot(leanX, leanY))
        val swell = min(1f, lean) * hover * 0.3f * sin(TURN / 2 * min(1f, t * 0.75f + 0.12f))
        val room = ((if (m.narrow) m.wall - m.y else m.wall - m.x) * 0.88f - max(0f, if (m.narrow) dy else dx)) * (0.9f + t * 0.1f)
        middleX[i] = m.x + dx
        middleY[i] = m.y + dy
        var most = 0f
        for (j in 0 until EDGE) {
            val towards = max(0f, (COS[j] * leanX + SIN[j] * leanY) / lean)
            var r = radius * (1 + towards * towards * towards * swell)
            // Towards the form the sheets come to rest before it, on every other side they run out of the
            // picture. The innermost stays round, so that the logo stands in its middle.
            val to = if (m.narrow) SIN[j] else COS[j]
            if (i > 0 && to > 0) {
                val full = r / max(1f, room / to)
                r /= sqrt(sqrt(1 + full * full * full * full))
            }
            val a = j * TURN / (EDGE - 1)
            r = r * (1 + uneven * sin((a + spin) * lobes) + uneven * 0.45f * sin((a - spin) * 2)) + gone
            edge[i * EDGE + j] = r
            most = max(most, r)
        }
        widest[i] = most
    }

    private fun paint(m: Moment, hurt: Float) {
        shade = mixed(colours[0], BLACK, if (m.dark) 0.72f else 0.15f)
        light = if (m.dark) 0xFAF5E9 else 0xFFFDF7
        glow = mixed(light, GOLD, 0.42f)
        for (i in 0 until SHEETS) {
            val plain = when (i) {
                0 -> mixed(colours[4], 0xFFF4D6, if (m.dark) 0.1f else 0.3f)
                // The outermost sheet is the screen itself, so the form stands on its ground.
                SHEETS - 1 -> m.ground
                else -> {
                    val step = (i - 1) / (SHEETS - 3f) * 3
                    val low = min(2, step.toInt())
                    mixed(ramp(m, low), ramp(m, low + 1), unit(step - low))
                }
            }
            tone[i] = mixed(plain, RED, hurt * 0.55f)
        }
    }

    /** The colours of the sheets from the inside out. */
    private fun ramp(m: Moment, step: Int) = if (m.dark) {
        if (step == 3) mixed(colours[0], m.ground, 0.25f) else colours[3 - step]
    } else {
        when (step) {
            0 -> mixed(colours[2], colours[3], 0.4f)
            1 -> colours[3]
            2 -> mixed(colours[3], m.ground, 0.5f)
            else -> mixed(colours[3], m.ground, 0.82f)
        }
    }

    companion object {
        const val SHEETS = 9

        /** The points around a hole. The last one closes it on the first. */
        const val EDGE = 121
        val COS = FloatArray(EDGE) { cos(it * TURN / (EDGE - 1)) }
        val SIN = FloatArray(EDGE) { sin(it * TURN / (EDGE - 1)) }
    }
}
