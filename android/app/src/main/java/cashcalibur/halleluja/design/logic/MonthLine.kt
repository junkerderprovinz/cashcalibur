package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.t
import java.time.LocalDate

/** The first letters of the days of the week, from Monday on. */
val weekdays: List<String> get() = listOf(t("Mo"), t("Tu"), t("We"), t("Th"), t("Fr"), t("Sa"), t("Su"))

/** How many days of its week lie before a day. */
fun leadOf(iso: String): Int = LocalDate.parse(iso).dayOfWeek.value - 1

/** What [of] comes to in each month of a range, counting only the days that lie in it. */
fun Books.valuesOf(r: Range, of: (Range) -> Long): List<Long> = monthsOf(r).map { of(r.within(it)) }

/** What the top of a chart stands for, which is never less than one euro. */
fun topOf(lines: List<List<Long>>, limit: Long? = null): Long = (lines.flatten() + (limit ?: 0)).max().coerceAtLeast(100)

/** The place of the last month that is over. The line is dashed from there on. */
fun lastClosed(months: List<String>): Int = if (months.last() == Now.month) months.size - 2 else months.size - 1

/** A word below the month at the place [at] of a line. */
data class Tick(val at: Int, val label: String)

/** The months that are named below a line. A long one names only some of them and keeps the space around the [picked] one free. */
fun ticks(months: List<String>, picked: Int? = null): List<Tick> {
    val n = months.size
    val (every, near) = if (n > 48) 12 to 8 else if (n > 24) 6 to 5 else 3 to 3
    fun isNamed(i: Int) = i == picked || n <= 12 || ((months[i].substring(5).toInt() - 1) % every == 0 && (picked == null || i !in picked - near + 1..<picked + near))
    return months.indices.filter(::isNamed).map { i -> Tick(i, if (n > 12 && months[i].endsWith("-01") && i != picked) months[i].take(4) else monthShort(months[i])) }
}
