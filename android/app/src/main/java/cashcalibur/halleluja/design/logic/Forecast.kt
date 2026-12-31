package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Expected
import kotlin.math.roundToLong

/** The balance of an account at the end of a day, and what is booked or expected on it. */
data class Ahead(val day: String, val balance: Long, val list: List<Expected>)

private const val DAYS = 90

/** What a bank has dated ahead. The balance holds it already. */
fun Books.later(a: Account): List<Booking> = data.bookings.takeWhile { it.day > data.today }.filter { it.account == a.id }

fun Books.balanceToday(a: Account): Long = a.balance - later(a).sumOf { effect(a, it) }

private fun Booking.on(day: String, amount: Long) = Expected(day = day, name = nameOf(this), amount = amount, category = category, sub = sub, contract = contract, account = account)

/** The balance at the end of each day of the running month, with what is still expected. */
fun Books.monthOn(a: Account): List<Ahead> {
    val month = monthRange(data.today.take(7))
    val booked = data.bookings.takeWhile { it.day >= month.from }.filter { it.account == a.id }.map { it.on(it.day, effect(a, it)) }
    val events = (booked + data.upcoming.filter { homeOf(it.account) == a.id }).groupBy { it.day }
    var balance = a.balance - booked.sumOf { it.amount }
    return month.days.map { day ->
        val list = events[day].orEmpty()
        balance += list.sumOf { it.amount }
        Ahead(day, balance, list)
    }
}

/** The balance of an account over the next three months: contracts, salary and transfers on their day, everything else as an even share of what is usual. */
fun Books.ahead(a: Account): List<Ahead> {
    val end = nextDayOf(data.today, DAYS)
    val events = (later(a).map { it.on(it.day, effect(a, it)) } + regular(a, end) + repeated(a, end)).groupBy { it.day }
    val daily = dailyOn(a)
    var known = balanceToday(a)
    return List(DAYS + 1) { i ->
        val day = nextDayOf(data.today, i)
        val list = if (i == 0) emptyList() else events[day].orEmpty()
        known += list.sumOf { it.amount }
        Ahead(day, (known - daily * i).roundToLong(), list)
    }
}

/** What usually goes off an account in a day beside its contracts. One that is newer than the others is only usual from its own first full month on. */
private fun Books.dailyOn(a: Account): Double {
    val first = data.bookings.lastOrNull { it.account == a.id }?.day ?: data.today
    val usual = finished.filter { dayIn(it, 3) >= first }
    if (usual.isEmpty()) return 0.0
    return usual.sumOf { month -> -moved(spending(inMonth(month)).filter { it.account == a.id && contractOf(it) == null }).toDouble() / daysIn(month) } / usual.size
}

/** The contracts and the salary of an account up to the day [end]. */
private fun Books.regular(a: Account, end: String): List<Expected> {
    val contracts = data.contracts.filter { homeOf(it.account) == a.id }.flatMap { c ->
        val due = c.next ?: return@flatMap emptyList()
        val debit = Expected(day = c.nextDebit ?: due, name = c.name, amount = -c.amount, category = c.category, sub = c.sub, contract = c.name, account = c.account)
        coming(debit, due, c.day, c.every ?: 1, end, c.until ?: end.take(7))
    }
    if (!paid || homeOf(payday.account) != a.id) return contracts
    return contracts + coming(payday, payday.due, payday.due.substring(8).toInt(), 1, end, end.take(7))
}

/** Something on its next day and from then on by its rhythm, whether that one is late or not. */
private fun coming(next: Expected, due: String, day: Int, every: Int, end: String, until: String): List<Expected> =
    listOf(next) + generateSequence(monthAfter(due.take(7), every)) { monthAfter(it, every) }
        .takeWhile { it <= until && dayIn(it, day) <= end }
        .map { next.copy(day = dayIn(it, day)) }

/** A transfer that came in the last two months alike comes again, unless this month has it already. */
private fun Books.repeated(a: Account, end: String): List<Expected> {
    if (finished.size < 2) return emptyList()
    fun here(month: String) = inMonth(month).filter { it.account == a.id }
    val (before, last) = finished.takeLast(2).map { month -> here(month).filter { it.route != null && it.contract == null } }
    val often = before.map(::sameMove).toSet()
    val moves = last.filter { sameMove(it) in often }
    return generateSequence(data.today.take(7)) { monthAfter(it) }.takeWhile { it <= end.take(7) }.flatMap { month ->
        val there = here(month).map(::sameMove).toSet()
        moves.filter { sameMove(it) !in there }.map { it.on(dayIn(month, it.day.substring(8).toInt()), it.amount) }
    }.toList()
}

private fun sameMove(b: Booking) = b.amount to b.name
