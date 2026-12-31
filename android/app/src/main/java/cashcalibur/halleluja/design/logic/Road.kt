package cashcalibur.halleluja.design.logic

import kotlin.math.PI
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.roundToLong
import kotlin.math.sin

data class Dot(val x: Float, val y: Float)

private const val PIECES = 120

/** The road to payday on a plane of [width] by [height]. A share of 0 is its start, [HERE] is today and 1 the day of the salary. */
class Road(val width: Float, val height: Float, private val from: Float, private val to: Float, private val waves: Float, private val high: Float) {
    fun spot(share: Float) = Dot(from + share * (to - from), height / 2 + 14 + high * sin(share * PI * 2 * waves + 0.5).toFloat())

    val points: List<Dot> = List(PIECES + 1) { spot(it / PIECES.toFloat()) }
    private val lengths = points.zipWithNext { a, b -> hypot(b.x - a.x, b.y - a.y) }.runningFold(0f, Float::plus)

    /** How long the road is up to a share of it. */
    fun lengthTo(share: Float): Float {
        val i = (share * PIECES).toInt().coerceAtMost(PIECES - 1)
        return lengths[i] + (lengths[i + 1] - lengths[i]) * (share * PIECES - i)
    }

    /** The share under a finger at [x], which never lies before today. */
    fun shareAt(x: Float): Float = ((x - from) / (to - from)).coerceIn(HERE, 1f)

    companion object {
        const val HERE = 0.17f
        val SMALL = Road(388f, 268f, -24f, 318f, 1.35f, 17f)

        /** As wide as a page gets at most. */
        val LARGE = Road(664f, 272f, -24f, 572f, 2.3f, 20f)
    }
}

/** Where a day ahead lies on a road of so many [days]. */
fun shareOf(day: Int, days: Int): Float = Road.HERE + day.coerceAtMost(days) / days.toFloat() * (1 - Road.HERE)
fun dayAt(share: Float, days: Int): Int = ((share - Road.HERE) / (1 - Road.HERE) * days).roundToInt()

/** What is left so many days ahead if spending goes on as it has so far. */
fun Free.leftIn(day: Int): Long = if (day == 0) left else (left - (left - atPayday).toDouble() / days * day).roundToLong()
