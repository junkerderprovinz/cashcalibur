package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.words.t

/** Something worth a look, and the window it leads to. */
data class Find(val id: String, val art: String, val name: String, val sub: String, val to: Sheet)

/** Somebody else can fill a shared account without end. */
private const val MANY = 100

/** A sum from which on a new place is worth a word. */
private const val LARGE = -4000L

/** How many months a higher price stays news. */
private const val NEWS = 3

/** Price rises, double payments and larger sums at a new place, without those that were [seen] and closed. */
fun Books.finds(seen: List<String>): List<Find> {
    val month = data.today.take(7)
    val list = inMonth(month).filter { it.amount < 0 && it.contract == null && it.route == null && it.split == null && !it.fix }
    val twice = list.groupBy { Triple(it.day, it.amount, it.name) }.values.flatMap { it.drop(1) }.toSet()
    // In the first weeks every place is a new one.
    val fresh = if (finished.isEmpty()) emptyList() else list.filter { it.amount <= LARGE && it.project.isNullOrEmpty() && kindOf(it.category) == null && isAlone(it) }
    val dearer = data.contracts.mapNotNull { c ->
        c.before?.takeIf { it.amount < c.amount && it.until >= monthAfter(month, -NEWS) }?.let {
            Find("teurer-${c.name}", "z-diagramm", t("{name} has got more expensive", "name" to c.name), t("{sum} more {often}", "sum" to money(c.amount - it.amount), "often" to c.rhythm.per), Sheet.ContractCard(c.name))
        }
    }
    return (
        dearer +
            list.filter { it in twice }.map { Find("doppelt-${it.id}", "beleg", t("{name} twice?", "name" to it.name), t("{sum} twice on {day}", "sum" to money(-it.amount), "day" to shortDay(it.day)), Sheet.BookingCard(it.id)) } +
            fresh.map { Find("neu-${it.id}", "z-stern", t("{name} for the first time", "name" to it.name), t("{sum} on {day}", "sum" to money(-it.amount), "day" to shortDay(it.day)), Sheet.BookingCard(it.id)) }
        ).filter { it.id !in seen }.take(MANY)
}
