package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Period
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.t
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.TemporalAdjusters

fun daysIn(month: String): Int = YearMonth.parse(month).lengthOfMonth()
fun lastOf(month: String): String = YearMonth.parse(month).atEndOfMonth().toString()
fun nextDayOf(iso: String, by: Int = 1): String = LocalDate.parse(iso).plusDays(by.toLong()).toString()
fun monthAfter(month: String, by: Int = 1): String = YearMonth.parse(month).plusMonths(by.toLong()).toString()

/** Two digits, in the figures the server reads, whatever the phone writes. */
fun two(n: Int): String = n.toString().padStart(2, '0')

/** The day of a debit in this month. The 31st falls on the last day of a shorter one. */
fun dayIn(month: String, day: Int): String = "$month-${two(minOf(day, daysIn(month)))}"

/** Moves a day by days or, as in "2w" and "3m", by weeks or months. The 31st becomes the last day of a shorter month. */
fun shift(day: String, by: String, sign: Int): String {
    val n = sign * by.takeWhile(Char::isDigit).toInt()
    return when (by.last()) {
        'm' -> dayIn(monthAfter(day.take(7), n), day.substring(8).toInt())
        'w' -> nextDayOf(day, n * 7)
        else -> nextDayOf(day, n)
    }
}

/** How a stretch of days was chosen: one month, the last so many months, the running year, or from one day to another. */
enum class Reach(val months: Int = 0) { Month, Three(3), Six(6), Twelve(12), TwentyFour(24), Year, Own }

/** The days a page adds up or lists. */
data class Range(val reach: Reach, val from: String, val to: String) {
    /** The month, where it is exactly one. */
    val month: String? get() = if (reach == Reach.Month) from.take(7) else null
    val running: Boolean get() = month == Now.month

    /** Up to two months read best day by day, longer ones month by month. */
    val isLong: Boolean get() = daysBetween(from, to) > 61
    val days: List<String> get() = List(daysBetween(from, to) + 1) { nextDayOf(from, it) }

    /** How many months of it have gone by. */
    val monthCount: Double get() = (daysBetween(from, minOf(to, Now.today)) + 1) / 30.44
    operator fun contains(day: String): Boolean = day in from..to
}

fun monthRange(month: String) = Range(Reach.Month, "$month-01", lastOf(month))
fun thisYear() = Range(Reach.Year, "${Now.year}-01-01", "${Now.year}-12-31")

/** Exactly one calendar month is that month, however it was chosen. */
fun ownRange(from: String, to: String): Range {
    val month = from.take(7)
    val whole = from.endsWith("-01") && (to == lastOf(month) || (to == Now.today && month == Now.month))
    return if (whole) monthRange(month) else Range(Reach.Own, from, to)
}

/** The part of a month that lies within the range. */
fun Range.within(month: String): Range = ownRange(maxOf(from, "$month-01"), minOf(to, lastOf(month)))

private fun dated(iso: String): String = tinyDay(iso) + when {
    iso.take(4) == Now.year -> ""
    Words.language == Language.German -> iso.substring(2, 4)
    else -> "/${iso.substring(2, 4)}"
}

fun spell(from: String, to: String): String = if (from == to) dated(from) else t("{from} to {to}", "from" to dated(from), "to" to dated(to))

/** As it follows a verb: "Spent in December". */
fun whenOf(r: Range): String = when (r.reach) {
    Reach.Own -> if (r.from == r.to) t("on {day}", "day" to spell(r.from, r.to)) else t("from {range}", "range" to spell(r.from, r.to))
    Reach.Month -> t("in {month}", "month" to monthName(r.from.take(7)))
    Reach.Three -> t("in the last 3 months")
    Reach.Six -> t("in the last 6 months")
    Reach.Twelve -> t("in the last year")
    Reach.TwentyFour -> t("in the last 2 years")
    Reach.Year -> t("this year")
}

fun nameOf(r: Range): String = when (r.reach) {
    Reach.Own -> spell(r.from, r.to)
    Reach.Month -> monthName(r.from.take(7))
    Reach.Three -> t("3 months")
    Reach.Six -> t("6 months")
    Reach.Twelve -> t("1 year")
    Reach.TwentyFour -> t("2 years")
    Reach.Year -> t("This year")
}

/** The days the widget adds up, and what they are called. Week, month and year always mean the running one. */
class Counted(val from: String, val to: String, val label: String)

fun daysOf(p: Period): Counted = when (p.kind) {
    "week" -> Counted(LocalDate.parse(Now.today).with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY)).toString(), Now.today, t("this week"))
    "month" -> Counted("${Now.month}-01", Now.today, t("in {month}", "month" to monthName(Now.month)))
    "year" -> Counted("${Now.year}-01-01", Now.today, t("this year|in the widget"))
    else -> Counted(p.from, p.to, if (p.from == p.to) t("on {day}", "day" to spell(p.from, p.to)) else spell(p.from, p.to))
}
