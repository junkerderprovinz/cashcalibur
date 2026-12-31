package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.CASH
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Kind
import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Where the money of some days came from and went. [back] is what categories got back beyond their spending, [own] what
 * had to come from savings. With the income they make up [spent], [saved] and [left].
 */
data class Flow(val income: Long, val back: Long, val own: Long, val spent: List<Part>, val out: Long, val fixed: Long, val saved: Long, val left: Long)

/** How much more or less than usual went to a category. */
data class Change(val name: String, val more: Long)

/** What was spent on a day, with the bookings behind it. */
data class Spent(val day: String, val sum: Long, val list: List<Booking>)

/** Any smaller change is not worth a line. */
private const val SMALL = 1000

/** Days still to come count with what is due then, or the running month would look as if no salary came in. */
private fun Books.whole(r: Range): List<Booking> {
    val known = data.contracts.map { it.name }.toSet()
    return bookingsIn(r) + data.upcoming.filter { it.day in r && (it.contract == null || it.contract in known) }.map {
        val (category, sub) = placeOf(it)
        Booking(id = it.id, day = it.day, name = it.name, amount = it.amount, category = category, sub = sub, account = it.account.orEmpty(), contract = it.contract)
    }
}

fun Books.spentAll(r: Range): Long = -total(spending(bookedIn(r)))

/** What was put aside, less what came back, as seen from the everyday accounts. */
fun Books.savedIn(list: List<Booking>): Long = -total(list.filter(::goesAside))

private fun Books.goesAside(b: Booking): Boolean {
    if (b.account in savings) return false
    val kind = kindOf(b.category)
    if (kind != Kind.Move) return kind == Kind.Save
    val other = b.route?.find { it != b.account }
    return b.sub != CASH && (other == null || other in savings || account(other) == null)
}

fun Books.flowOf(r: Range): Flow {
    val list = whole(r)
    val spending = spending(list)
    val parts = spending.groupBy { it.category }.map { (name, bookings) -> Part(name, -total(bookings)) }
    val income = total(list.filter { it.category == INCOME })
    val out = -total(spending)
    val saved = savedIn(list)
    val left = income - out - saved
    return Flow(
        income = income,
        back = parts.sumOf { maxOf(0L, -it.sum) },
        own = maxOf(0, -saved) + maxOf(0, -left),
        spent = parts.filter { it.sum > 0 }.sortedByDescending { it.sum },
        out = out,
        fixed = maxOf(0, minOf(out, -total(spending.filter { contractOf(it) != null }))),
        saved = saved,
        left = left,
    )
}

/** What had been spent by the end of each day, up to today. With a [sign] of 1 it is what came in. */
fun Books.course(r: Range, list: List<Booking> = spending(bookingsIn(r)), sign: Int = -1): List<Long> {
    val byDay = list.groupBy { it.day }
    var sum = 0L
    return r.days.filter { it <= data.today }.map { day ->
        sum += sign * total(byDay[day].orEmpty())
        sum
    }
}

/** The same for an ordinary month: the average of the finished ones, without the month it is compared with. Empty while there are none. */
fun Books.ordinary(month: String): List<Long> {
    val others = finished.filter { it != month }.map { course(monthRange(it)) }
    if (others.isEmpty()) return emptyList()
    return List(daysIn(month)) { i -> (others.sumOf { it.getOrElse(i) { _ -> it.last() } }.toDouble() / others.size).roundToLong() }
}

/** Each category against what it usually costs in a month, or against the stretch before, then per month. The biggest changes come first. */
fun Books.changes(r: Range): List<Change> {
    fun byCategory(list: List<Booking>) = spending(list).groupBy { it.category }.mapValues { -total(it.value) }
    fun sorted(more: (String) -> Double) = data.categories.filter { it.kind == null }.map { it.name to more(it.name) }
        .filter { abs(it.second) >= SMALL }.sortedByDescending { abs(it.second) }.map { (name, by) -> Change(name, by.roundToLong()) }
    val spent = byCategory(bookedIn(r))
    if (r.month == null) {
        val past = before(r) ?: return emptyList()
        val then = byCategory(bookedIn(past))
        return sorted { (spent[it] ?: 0) / r.monthCount - (then[it] ?: 0) / past.monthCount }
    }
    if (finished.isEmpty()) return emptyList()
    val till = if (r.running) data.today.substring(8) else "31"
    val usual = finished.map { month -> byCategory(inMonth(month).filter { it.day.substring(8) <= till }) }
    return sorted { name -> ((spent[name] ?: 0) - (middle(usual.map { it[name] ?: 0 }) ?: 0)).toDouble() }
}

/** Spending by day without contracts, which would drown every other day. */
fun Books.byDay(r: Range): List<Spent> {
    val byDay = spending(bookedIn(r)).filter { contractOf(it) == null }.groupBy { it.day }
    return r.days.map { day -> byDay[day].orEmpty().let { Spent(day, maxOf(0, -total(it)), it) } }
}
