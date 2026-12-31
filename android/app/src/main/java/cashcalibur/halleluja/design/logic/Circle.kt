package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlin.math.PI
import kotlin.math.atan2
import kotlinx.serialization.json.JsonPrimitive

/** What a part of the circle leads to. */
enum class Leads { Free, Category, Month }

/** A part of the month: what is still free, what goes off soon, or where the rest went. */
data class Wedge(val name: String, val art: String?, val sum: Long, val leads: Leads, val category: String? = null, val hue: JsonPrimitive? = null, val isFree: Boolean = false)

private const val SHOWN = 7

val Books.freeArc: Wedge get() = Wedge(t("Left to spend|until payday"), "geldbeutel", free.left, Leads.Free, isFree = true)

/** The parts of the running month. The smallest categories share one. */
val Books.arcs: List<Wedge>
    get() {
        val spent = spentParts(monthRange(data.today.take(7))).map { (name, sum) ->
            val c = category(name)
            Wedge(if (name == null) t("No category") else named(name), if (c == null) "z-fragezeichen" else c.art, sum, Leads.Category, name, c?.hue)
        }
        val rest = spent.drop(SHOWN)
        val parts = listOf(freeArc, Wedge(t("Still to be debited"), "z-kalender", free.owed, Leads.Free)) + spent.take(SHOWN) +
            Wedge(t("{n} more", "n" to rest.size), "z-kiste", rest.sumOf { it.sum }, Leads.Month)
        return parts.filter { it.sum > 0 }
    }

/** A stretch of the circle as shares of its round. */
data class Sector(val start: Float, val length: Float)

fun sectorsOf(sums: List<Long>): List<Sector> {
    val all = sums.sum().toFloat()
    return sums.runningFold(0L, Long::plus).zip(sums) { start, sum -> Sector(start / all, sum / all) }
}

private const val APART = 0.37f

/** The angles of the pictures from the top on, in radians. Small shares lie close together, so their pictures make room for each other. */
fun anglesOf(sectors: List<Sector>): List<Float> {
    val angles = sectors.map { (it.start + it.length / 2) * 2 * PI.toFloat() }.toMutableList()
    if (angles.size < 2) return angles
    repeat(60) {
        for (i in angles.indices) {
            val last = if (i == 0) angles.lastIndex else i - 1
            val over = APART - (angles[i] - angles[last] + if (i == 0) 2 * PI.toFloat() else 0f)
            if (over > 0) {
                angles[last] -= over / 2
                angles[i] += over / 2
            }
        }
    }
    return angles
}

/** The sector a finger points at, [x] and [y] away from the middle. */
fun sectorAt(sectors: List<Sector>, x: Float, y: Float): Int {
    val share = (atan2(x, -y) / (2 * PI) + 1) % 1
    return sectors.indexOfLast { it.start <= share }
}
