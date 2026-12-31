package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.words.t

/** Something worth a look. [id] is kept once the person has put it away. */
data class Find(val id: String, val art: String, val name: String, val sub: String, val to: Sheet)

private const val LARGE = 4000L
private const val MOST = 100

/** Price rises, double payments and larger sums at a new place, without those in [seen]. */
fun Books.finds(seen: List<String>): List<Find> {
    val month = data.today.take(7)
    val list = inMonth(month).filter { it.amount < 0 && it.contract == null && it.route == null && it.split == null && !it.fix }
    val twice = list.groupBy { Triple(it.day, it.amount, it.name) }.values.flatMap { it.drop(1) }.toSet()
    // In the first weeks every place is a new one.
    val fresh = if (finished.isEmpty()) emptyList() else list.filter { it.amount <= -LARGE && it.project.isNullOrEmpty() && kindOf(it.category) == null && isAlone(it) }
    val since = monthAfter(month, -3)
    val dearer = data.contracts.mapNotNull { c -> c.before?.takeIf { it.amount < c.amount && it.until >= since }?.let { c to c.amount - it.amount } }
    val all = dearer.map { (c, more) ->
        Find("teurer-${c.name}", "z-diagramm", t("{name} has got more expensive", "name" to c.name), t("{sum} more {often}", "sum" to money(more), "often" to c.rhythm.per), Sheet.ContractCard(c.id.orEmpty()))
    } + list.filter { it in twice }.map {
        Find("doppelt-${it.id}", "beleg", t("{name} twice?", "name" to it.name), t("{sum} twice on {day}", "sum" to money(-it.amount), "day" to shortDay(it.day)), Sheet.BookingCard(it.id))
    } + fresh.map {
        Find("neu-${it.id}", "z-stern", t("{name} for the first time", "name" to it.name), t("{sum} on {day}", "sum" to money(-it.amount), "day" to shortDay(it.day)), Sheet.BookingCard(it.id))
    }
    return all.filter { it.id !in seen }.take(MOST)
}
