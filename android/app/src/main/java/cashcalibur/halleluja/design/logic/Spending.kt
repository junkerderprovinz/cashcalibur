package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlin.math.roundToLong

/** A sum of so many days as one of a month or a day. */
private fun Long.per(n: Number): String = euros((this / n.toDouble()).roundToLong())

/** What is said below the spending of a stretch of time. */
fun Books.spentLine(r: Range): String {
    if (r.running) return t("up to today")
    if (r.isLong) return t("{amount} a month on average", "amount" to spentAll(r).per(r.monthCount))
    if (r.month == null) return t("{amount} a day", "amount" to spentAll(r).per(daysBetween(r.from, minOf(r.to, data.today)) + 1))
    val left = flowOf(r).left
    return if (left < 0) t("{amount} more out than in", "amount" to euros(-left)) else t("{amount} left over", "amount" to euros(left))
}

/** What is said below what was [spent] in a category within the first [days] of a stretch. */
fun Books.categoryLine(c: Category, r: Range, spent: Long, days: Int): String {
    if (r.isLong) return t("{amount} a month on average", "amount" to spent.per(r.monthCount))
    if (c.limit != null && c.limit != 0L && r.month != null) {
        if (spent > c.limit) return t("{amount} over your limit", "amount" to euros(spent - c.limit))
        val left = euros(c.limit - spent)
        return if (r.running) t("{amount} left until your limit", "amount" to left) else t("{amount} under your limit", "amount" to left)
    }
    val often = usual(c.name)
    return if (often != null) t("usually about {amount} a month", "amount" to euros(often)) else if (r.running) t("up to today") else t("{amount} a day", "amount" to spent.per(days))
}

/** Holds what was [spent] within so many [days] against what is [usual] by then. [whole] is a month that is over. */
fun courseLine(spent: Long, usual: Long?, days: Int, whole: Boolean): String {
    if (usual == null) return t("{amount} a day", "amount" to spent.per(days))
    val less = usual - spent
    val amount = "amount" to euros(abs(less))
    return when {
        abs(less) < 100 -> t("as much as usual")
        whole -> if (less > 0) t("{amount} less than in a usual month", amount) else t("{amount} more than in a usual month", amount)
        else -> if (less > 0) t("{amount} less than usual by then", amount) else t("{amount} more than usual by then", amount)
    }
}

/** What a month of a range costs on average. */
fun Books.average(r: Range): Long = (spentAll(r) / r.monthCount).roundToLong()

/** The most expensive and the thriftiest month of a range, of those that are over and fully recorded. */
fun Books.extremes(r: Range): String {
    val sums = monthsOf(r).filter { r.within(it).month != null && it != data.today.take(7) && !isPartial(it) }.map { it to spentAll(monthRange(it)) }.sortedByDescending { it.second }
    return if (sums.size > 1) t("Most in {most}, least in {least}", "most" to monthName(sums.first().first), "least" to monthName(sums.last().first)) else nameOf(r)
}

/** What a category came to and what it [often] costs in a month, which is 0 while nothing is known. */
data class Usual(val name: String?, val sum: Long, val often: Long)

/** The categories of these days, the most first, and at the end those that got money back. */
fun Books.byCategory(r: Range): List<Usual> =
    spentParts(r).map { Usual(it.name, it.sum, if (r.month != null && it.name != null) usual(it.name) ?: 0 else 0) } + backParts(r).map { Usual(it.name, it.sum, 0) }

/** What came in, by the finest place there is, the most first. */
fun Books.earned(r: Range): List<Pair<Place, Long>> = data.categories.filter { it.kind == Kind.In }
    .flatMap { c -> (c.subs.map { it.name } + null).map { Place(c.name, it) to spentIn(c.name, r, it) } }
    .filter { it.second > 0 }.sortedByDescending { it.second }

/** Money that is still to come in the running month: what the bank has dated ahead, and the salary. */
fun Books.stillComing(r: Range): Pair<List<Booking>, Expected?> {
    if (!r.running) return emptyList<Booking>() to null
    return bookingsIn(r).filter { it.day > data.today && kindOf(it.category) == Kind.In } to payday.takeIf { paid && it.day <= r.to }
}
