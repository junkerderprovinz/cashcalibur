package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.words.t
import java.time.YearMonth
import java.time.temporal.ChronoUnit
import kotlin.math.abs
import kotlin.math.roundToLong

/** A debit further ahead than this needs its year. */
private const val YEAR_DAYS = 365

/** The last day to cancel is close from here on. */
private const val SOON_DAYS = 60

val Contract.isMonthly: Boolean get() = (every ?: 1) == 1

/** What a contract comes to in one month, with fractions of a cent, so quarterly and yearly ones add up with the rest. */
val Contract.perMonth: Double get() = amount.toDouble() / (every ?: 1)

/** The month from which the price of today counts, where there was another one before. */
private val Contract.pricedSince: String? get() = before?.let { monthAfter(it.until, every ?: 1) }

/** What a monthly contract took in a month, which is nothing before it began and after it ended. */
fun Contract.paidIn(month: String): Long = when {
    month < from || until != null && month > until -> 0
    before != null && month <= before.until -> before.amount
    else -> amount
}

val Books.contractsPerMonth: Double get() = data.contracts.filter { !it.over }.sumOf { it.perMonth }

/** The month a contract without a next debit ends in, or took its last one where nobody has cancelled it. */
private fun Books.lastMonthOf(c: Contract) = c.until ?: lastDebit(c.name)?.day?.take(7) ?: c.from

/** Those with a debit to come by its day, then the others with the last to end first. */
val Books.contractsInOrder: List<Contract>
    get() = data.contracts.partition { it.nextDebit != null }.let { (ahead, done) -> ahead.sortedBy { it.nextDebit } + done.sortedByDescending(::lastMonthOf) }

/** Where a contract belongs: where it was debited last, or what is known of one that is only offered. */
fun Books.placeFor(c: Contract): Place = lastDebit(c.name)?.takeIf { c.id != null && it.category != null }?.place ?: placeOf(c)

private fun dayAhead(day: String) = if (daysBetween(Now.today, day) > YEAR_DAYS) farDay(day) else shortDay(day)

/** The label of a rhythm as it stands within a sentence. */
private val Rhythm.inside: String get() = label.replaceFirstChar(Char::lowercase)

fun Books.nextDebitLine(c: Contract): String? = c.nextDebit?.let { if (dayOpen(c)) farMonth(it.take(7)) else dayAhead(it) }

/** When a contract is debited next or how it ended, for the line below its name. */
fun Books.whenLine(c: Contract): String {
    val next = nextDebitLine(c)
    return when {
        next != null -> if (dayOpen(c) || c.isMonthly) next else "$next, ${c.rhythm.inside}"
        c.until == null -> t("last debited in {month}", "month" to farMonth(lastMonthOf(c)))
        else -> t(if (c.over) "ended in {month}" else "ends in {month}", "month" to farMonth(c.until))
    }
}

fun Books.priceLine(c: Contract): String? {
    val dearer = c.before != null && c.amount > c.before.amount && c.pricedSince in months
    return if (dearer) t("got more expensive") else if (c.isMonthly) null else t("{sum} a month", "sum" to euros(c.perMonth.roundToLong()))
}

fun spottedLine(c: Contract): String = t("{rhythm} since {month}", "month" to monthName(c.from), "rhythm" to c.rhythm.inside)

/** What stands below the large price in the window of a contract. */
fun costLine(c: Contract): String =
    if (c.isMonthly) t("a month, {sum} a year", "sum" to euros(c.amount * 12)) else t("{rhythm}, which makes {sum} a month", "rhythm" to c.rhythm.per, "sum" to money(c.perMonth.roundToLong()))

fun changeLine(c: Contract): String? {
    val more = c.amount - (c.before?.amount ?: return null)
    return t(if (more > 0) "Has cost {sum} more since {month}." else "Has cost {sum} less since {month}.", "month" to monthName(c.pricedSince!!), "sum" to money(abs(more)))
}

fun Books.rhythmLine(c: Contract): String {
    val found = foundRhythm(data.bookings.filter { it.contract == c.name }.map { it.day })
    return when {
        found == null -> t("After the second debit the app works out by itself how often it comes.")
        found.every == (c.every ?: 1) -> t("Worked out from your debits. If it isn't right, you can change it here.")
        else -> t("Changed by you. Going by the debits it's {rhythm}.", "rhythm" to found.inside)
    }
}

/** What it means to set a yearly debit aside month by month. Whoever begins in the middle has less than all of it ready the first time. */
fun reserveLine(c: Contract): String {
    val next = c.nextDebit ?: return t("No more debits are coming, so nothing more is set aside.")
    val each = c.perMonth
    val months = ChronoUnit.MONTHS.between(YearMonth.parse(Now.month), YearMonth.parse(next.take(7)))
    val ready = (c.saved?.toDouble() ?: each) + each * months
    val sum = "sum" to money(c.amount)
    val start = if (ready > c.amount - each / 2) t("That way the money is ready when the {sum} is debited.", sum) else t("That adds up to {ready} by the next debit, and to the full {sum} every time after that.", "ready" to money(ready.roundToLong()), sum)
    return "$start ${t("In return you have {sum} less to spend every month.", "sum" to money(each.roundToLong()))}"
}

/** The day of the first debit that is known, which the beginning of a contract is guessed from. */
fun Books.firstDebit(c: Contract): String {
    val day = dayIn(c.from, c.day)
    return data.bookings.lastOrNull { it.contract == c.name }?.day?.takeIf { it < day } ?: day
}

fun reminderLine(c: Contract): String {
    val r = reminderOf(c)
    val day = "day" to farDay(r.day)
    val comes = if (r.sent) t("The reminder was due on {day}.", day) else if (r.day <= Now.today) t("The notification will reach your phone in a moment.") else t("You'll get a notification on your phone on {day}.", day)
    val last = if (r.by != null) t("You can cancel until {day}.", "day" to farDay(r.by)) else if (wayOut(c)?.often == true) t("You can cancel at any time.") else ""
    return "$comes $last".trim()
}

/** What the terms in the window for them come to today. */
fun termsLine(c: Contract): String {
    val way = wayOut(c.copy(until = null))
    return when {
        way?.end == null || way.end == Now.today -> t("You can cancel at any time, there's no notice period.")
        way.often || way.by == null -> t("If you cancel today, the contract ends on {day}.", "day" to farDay(way.end))
        else -> t("You can cancel until {by}, and the contract then ends on {end}.", "by" to farDay(way.by), "end" to farDay(way.end))
    }
}

fun cancelLine(c: Contract): String {
    val way = wayOut(c)
    val end = way?.end
    return when {
        way?.by != null && end != null -> t("Your cancellation has to reach {name} by {by}. The contract then ends on {end}.", "name" to c.name, "by" to farDay(way.by), "end" to farDay(end))
        end == null && c.until != null -> t(if (c.until < Now.month) "The contract ended in {month}." else "The contract ends in {month}.", "month" to farMonth(c.until))
        end == null -> t("The notice period isn't noted here. It's best to look in your contract.")
        end > Now.today -> t("You can cancel at any time. If you send it today, the contract ends around {day}.", "day" to farDay(end))
        else -> t("You can cancel at any time, there's no notice period.")
    }
}

/** Whether the notice has to be out within the next weeks. */
fun isUrgent(c: Contract): Boolean = wayOut(c)?.by?.let { daysBetween(Now.today, it) <= SOON_DAYS } == true
