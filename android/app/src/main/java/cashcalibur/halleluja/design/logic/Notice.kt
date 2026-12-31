package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t

/** A period such as "3m" to any day, to the end of a month or a year, or to a day of the year such as "03-15". */
data class Notice(val ahead: String, val end: String)

/** How a contract ends: [by] is the last day to send the notice, [end] the day it stops. [often] when the next chance is only a month away. */
data class WayOut(val by: String? = null, val end: String? = null, val often: Boolean = false)

/** A chance to cancel that only comes once a year or so. */
data class Deadline(val contract: Contract, val by: String, val end: String)

/** When a reminder comes: [at] is what was picked of the [choices] or typed, and it is [sent] once its [day] has gone by. */
data class Reminder(val by: String?, val choices: List<String>, val at: String, val day: String, val sent: Boolean)

/** Notices are stored in German, whatever language the app speaks. */
private val MONTHS = listOf("Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember")
private val PERIOD = Regex("""(\d+) (Tag|Woche|Monat)""")
private val FIXED = Regex("""zum (\d{1,2})\. (\p{L}+)""", RegexOption.IGNORE_CASE)
private val BEFORE = Regex("""zum (\d{1,2})\. des Vormonats""")
private val ANY = Regex("jederzeit", RegexOption.IGNORE_CASE)
private val OVER = Regex("letzten Rate|Abmeldung")

private val String.number: Int get() = takeWhile(Char::isDigit).toInt()

/** The period of a notice such as "6 Wochen zum Jahresende", as in "6w". None that is longer than a hundred years can be reckoned with. */
private fun periodIn(s: String): String? {
    val (n, word) = PERIOD.find(s)?.destructured ?: return "0m"
    val (unit, most) = when (word) {
        "Tag" -> 'd' to 36_500
        "Woche" -> 'w' to 5200
        else -> 'm' to CENTURY
    }
    return n.toIntOrNull()?.takeIf { it <= most }?.let { "$it$unit" }
}

/** A period such as "6w" in words. */
fun spellPeriod(period: String): String = when (period.last()) {
    'd' -> plural(period.number, "1 day", "{n} days")
    'w' -> plural(period.number, "1 week", "{n} weeks")
    else -> plural(period.number, "1 month", "{n} months")
}

private fun storedPeriod(period: String): String {
    val (one, many) = when (period.last()) {
        'd' -> "Tag" to "Tage"
        'w' -> "Woche" to "Wochen"
        else -> "Monat" to "Monate"
    }
    return "${period.number} ${if (period.number == 1) one else many}"
}

/** The day of a year in "zum 15. März", as "03-15". */
private fun fixedDay(s: String): String? {
    val (typed, name) = FIXED.find(s)?.destructured ?: return null
    val day = typed.toInt().takeIf { it in 1..31 } ?: return null
    return if (name in MONTHS) "${two(MONTHS.indexOf(name) + 1)}-${two(day)}" else null
}

/** Null for what cannot be picked, such as "Bis zum 10. des Vormonats". */
fun readNotice(s: String): Notice? {
    val end = when {
        "Jahresende" in s -> "year"
        "Monatsende" in s -> "month"
        ANY in s -> "any"
        else -> fixedDay(s)
    }
    val ahead = periodIn(s)
    return if (end == null || ahead == null) null else Notice(ahead, end)
}

/** The last day of the minimum term. A year from the 15th of March ends on the 14th. */
fun termEnd(c: Contract): String? {
    if (c.start.isNullOrEmpty() || c.term == null || c.term == 0) return null
    val month = monthAfter(c.start.take(7), c.term)
    val day = c.start.substring(8).toInt()
    return if (day > daysIn(month)) lastOf(month) else nextDayOf(dayIn(month, day), -1)
}

/** The last day of a minimum term that has not run out. */
fun openTerm(c: Contract): String? = termEnd(c)?.takeIf { it >= Now.today }

/** The last day to cancel a contract that is to stop on [end]. */
private fun lastDay(end: String, period: String): String =
    if (period.endsWith('m') && end == lastOf(end.take(7))) lastOf(monthAfter(end.take(7), -period.number)) else shift(end, period, -1)

/** The last day to cancel to the end of the minimum term. Unknown while its notice does not say how long before that is. */
private fun termBy(c: Contract): String? = termEnd(c)?.let { end -> readNotice(c.notice)?.let { lastDay(end, it.ahead) } }

/**
 * Reads the notice of a contract the way people write it down, which counts once its minimum term is over or can no
 * longer be cancelled to. Empty when it says nothing usable, null when there is nothing to cancel.
 */
fun wayOut(c: Contract): WayOut? {
    val s = c.notice
    if (OVER in s) return null
    val period = periodIn(s) ?: return WayOut()
    val term = openTerm(c)
    if (term != null) {
        val by = termBy(c) ?: return WayOut()
        if (by >= Now.today || c.until == term.take(7)) return WayOut(by, term)
    }
    fun next(ends: Sequence<String>, often: Boolean = false) = ends.map { lastDay(it, period) to it }.first { (by) -> by >= Now.today }.let { (by, end) -> WayOut(by, end, often) }
    fun yearly(day: String) = next(generateSequence(Now.year.toInt()) { it + 1 }.map { dayIn("$it-${day.take(2)}", day.substring(3).toInt()) })
    if ("Jahresende" in s) return yearly("12-31")
    fixedDay(s)?.let { return yearly(it) }
    if ("Monatsende" in s) return next(generateSequence(Now.month) { monthAfter(it) }.map(::lastOf), often = true)
    BEFORE.find(s)?.let {
        val day = it.groupValues[1].toInt()
        val month = if (dayIn(Now.month, day) >= Now.today) Now.month else monthAfter(Now.month)
        return WayOut(dayIn(month, day), lastOf(month), true)
    }
    return if (ANY in s) WayOut(end = shift(Now.today, period, 1), often = true) else WayOut()
}

/** The last month of a contract that is cancelled today. Unknown while its notice period is. */
fun lastMonth(c: Contract): String? = wayOut(c)?.end?.take(7)

private fun storedEnd(end: String) = when (end) {
    "any" -> "jederzeit"
    "month" -> "zum Monatsende"
    "year" -> "zum Jahresende"
    else -> "zum ${end.substring(3).toInt()}. ${MONTHS[end.take(2).toInt() - 1]}"
}

private fun spellEnd(end: String) = when (end) {
    "any" -> t("at any time")
    "month" -> t("to the end of the month")
    "year" -> t("to the end of the year")
    else -> t("to {day} {month}", "day" to end.substring(3).toInt(), "month" to monthName("${Now.year}-${end.take(2)}"))
}

private fun put(n: Notice, period: String, end: String) =
    if (n.ahead.number == 0) end.replaceFirstChar(Char::uppercase) else "$period${if (n.end == "any") "," else ""} $end"

/** A notice as it is stored, which the server reads too. */
fun spellNotice(n: Notice): String = put(n, storedPeriod(n.ahead), storedEnd(n.end))

/** A stored notice in the language of the app. One that says more than can be picked stays as it is. */
fun sayNotice(stored: String): String {
    if (Words.language == Language.German) return stored
    val n = readNotice(stored)
    return if (n != null && spellNotice(n) == stored) put(n, spellPeriod(n.ahead), spellEnd(n.end)) else stored
}

/** What the notice of a contract says, which holds only for the time after a minimum term that still runs. */
fun noticeOf(c: Contract): String {
    val n = readNotice(c.notice)
    if (n == null || openTerm(c) == null) return sayNotice(c.notice)
    val end = "end" to spellEnd(n.end)
    return if (n.ahead.number == 0) t("Then {end}", end) else t("{period}, then {end}", "period" to spellPeriod(n.ahead), end)
}

/** The next chances to cancel, the closest first. */
val Books.deadlines: List<Deadline>
    get() = data.contracts.filter { it.until == null }.mapNotNull { c ->
        val way = wayOut(c)
        if (way?.by == null || way.end == null || way.often) null else Deadline(c, way.by, way.end)
    }.sortedBy { it.by }

private val SOONER = listOf("7", "14", "1m", "2m")
private val LATER = listOf("1m", "3m", "6m", "12m")

/**
 * When the reminder comes: before the last day to cancel, or without one some time after it was asked for. A sign marks a
 * time of the person's own, as in "-3w" before a deadline and "+5m" without one.
 */
fun reminderOf(c: Contract): Reminder {
    val way = wayOut(c)
    val by = way?.by?.takeIf { !way.often }
    val picked = c.remindIn.orEmpty()
    val before = if (picked.startsWith('-') || picked in SOONER) picked else "1m"
    val at = if (by != null) before else if (picked.startsWith('+') || picked in LATER) picked else "3m"
    val from = c.remindFrom ?: Now.today
    // One that was asked for in time for the end of the term does not come again after it.
    val about = by ?: termBy(c)?.takeIf { from <= it }
    val day = if (about != null) shift(about, before.removePrefix("-"), -1) else shift(from, at.removePrefix("+"), 1)
    // One that is asked for after its day goes out at once.
    return Reminder(by, if (by != null) SOONER else LATER, at, day, sent = day < Now.today && c.remindFrom != Now.today)
}
