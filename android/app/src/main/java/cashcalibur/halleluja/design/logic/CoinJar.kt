package cashcalibur.halleluja.design.logic

import kotlin.math.ceil
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/** One coin in the glass. [px] and [py] are where it was one step ago, so its speed follows from the two places. */
class JarCoin(var x: Double, var y: Double, var px: Double, var py: Double, var turn: Double, val silver: Boolean)

/** Where a finger is in the glass, from which the coins shrink back. */
data class Finger(val x: Double, val y: Double)

private const val MOST = 80

/** What one coin stands for, in round sums, so that the glass never holds more than it can move. */
fun coinWorth(cents: Long): Long = generateSequence(100L) { it * 10 }.firstNotNullOf { ten -> listOf(1, 2, 5).map { it * ten }.find { cents <= it * MOST } }

/** A glass that [gold] and [silver] coins fall into over [pourMs]. Places are in dp. */
class CoinJar(private val gold: Int, silver: Int, private val pourMs: Int) {
    private val count = gold + silver
    val radius: Double = min(17.0, sqrt(0.62 * (WIDTH - 30) * (HEIGHT - 72) / (max(1, count) * Math.PI)))
    val coins = ArrayList<JarCoin>(count)
    var finger: Finger? = null

    /** Which way the phone leans, from -1 to 1. */
    var lean = 0.0
    private var push = 0.0
    private var owed = 0.0
    private var played = 0.0
    private var calm = 0

    val isCalm: Boolean get() = calm >= CALM

    fun wake() {
        calm = 0
    }

    /** The strip carries the glass along by [dp], so its coins lag behind and slosh. */
    fun slosh(dp: Double) {
        push = (push + dp * 0.02).coerceIn(-0.7, 0.7)
        wake()
    }

    /** Moves the coins on by the time that has passed. They fall at the same speed on every screen, however often it draws. */
    fun run(ms: Double) {
        owed = min(3 * STEP, owed + max(0.0, ms))
        while (owed >= STEP) {
            owed -= STEP
            played += STEP
            val want = min(count, ceil(played / (pourMs * 0.8) * count).toInt())
            while (coins.size < want) add()
            push *= 0.9
            val fastest = step(lean * PULL + push)
            calm = if (coins.size == count && finger == null && fastest < 0.05) calm + 1 else 0
        }
    }

    /** Lets every coin lie where it comes to rest. */
    fun settle() {
        while (coins.size < count) {
            add()
            repeat(6) { step(0.0) }
        }
        repeat(200) { step(0.0) }
        calm = CALM
    }

    private fun add() {
        val i = coins.size
        val x = WIDTH / 2 + ((i * 53 % 100) / 100.0 - 0.5) * (WIDTH - 150)
        val y = -radius - i % 3 * radius
        coins += JarCoin(x, y, x - (i * 31 % 10 - 5) * 0.12, y - 2, i * 1.7, silver = i >= gold)
    }

    /** Moves all coins one step and says how fast the fastest one was. */
    private fun step(side: Double): Double {
        var fastest = 0.0
        for (c in coins) {
            val vx = (c.x - c.px) * 0.985
            val vy = (c.y - c.py) * 0.985
            fastest = max(fastest, hypot(vx, vy))
            c.px = c.x
            c.py = c.y
            c.x += vx.coerceIn(-7.0, 7.0) + side
            c.y += vy.coerceIn(-7.0, 7.0) + PULL
            c.turn += vx / radius
            finger?.let { shove(c, it) }
        }
        val sorted = coins.sortedBy { it.x }
        repeat(6) {
            part(sorted)
            coins.forEach(::keep)
        }
        // Friction, so that a heap comes to rest.
        for (c in coins) {
            if (hypot(c.x - c.px, c.y - c.py) < 0.35) {
                c.px += (c.x - c.px) * 0.6
                c.py += (c.y - c.py) * 0.6
            }
        }
        return fastest
    }

    private fun shove(c: JarCoin, finger: Finger) {
        val away = hypot(c.x - finger.x, c.y - finger.y).takeIf { it > 0 } ?: 1.0
        val over = REACH + radius - away
        if (over <= 0) return
        c.x += (c.x - finger.x) / away * over * 0.35
        c.y += (c.y - finger.y) / away * over * 0.35
    }

    /** Moves coins apart that lie in each other. They come [sorted] from left to right, so most pairs are never looked at. */
    private fun part(sorted: List<JarCoin>) {
        for (i in sorted.indices) {
            val a = sorted[i]
            for (j in i + 1..sorted.lastIndex) {
                val b = sorted[j]
                val dx = b.x - a.x
                if (dx > radius * 2 + 4) break
                val dy = b.y - a.y
                val apart = hypot(dx, dy).takeIf { it > 0 } ?: 0.01
                val over = radius * 2 - apart
                if (over <= 0) continue
                val nx = dx / apart * over * 0.5
                val ny = dy / apart * over * 0.5
                a.x -= nx
                a.y -= ny
                b.x += nx
                b.y += ny
            }
        }
    }

    /** Keeps a coin between the walls, which draw together at the neck and are round at the foot. */
    private fun keep(c: JarCoin) {
        val inset = if (c.y < NECK) min(28.0, (NECK - c.y) * 1.4) else 0.0
        c.x = min(RIGHT - inset - radius, c.x).coerceAtLeast(WALL + inset + radius)
        c.y = min(FLOOR - radius, c.y)
        val low = FLOOR - ROUND
        val middle = if (c.x < WALL + ROUND) WALL + ROUND else if (c.x > RIGHT - ROUND) RIGHT - ROUND else return
        if (c.y < low) return
        val away = hypot(c.x - middle, c.y - low)
        if (away > ROUND - radius) {
            c.x = middle + (c.x - middle) / away * (ROUND - radius)
            c.y = low + (c.y - low) / away * (ROUND - radius)
        }
    }

    companion object {
        const val WIDTH = 264.0
        const val HEIGHT = 250.0
        private const val WALL = 15.0
        private const val RIGHT = WIDTH - WALL
        private const val FLOOR = HEIGHT - 15
        private const val ROUND = 46.0
        private const val NECK = 54.0
        private const val PULL = 0.34
        private const val REACH = 26.0
        private const val STEP = 1000 / 60.0

        /** How many still steps in a row count as rest. */
        private const val CALM = 40
    }
}
