package cashcalibur.halleluja.design.logic

import kotlin.math.ceil
import kotlin.math.floor

/** A day put together from its parts, which stays between [first] and [last]. */
fun dayWithin(year: Int, month: Int, day: Int, first: String, last: String): String =
    dayIn("$year-${two(month)}", day).coerceAtLeast(first).coerceAtMost(last)

// Not every year has a 29th of February.
private const val COMMON_YEAR = 2027

fun daysInYearly(month: Int): Int = daysIn("$COMMON_YEAR-${two(month)}")

/** A day that comes around every year, as "03-15". */
fun yearDay(month: Int, day: Int): String = dayIn("$COMMON_YEAR-${two(month)}", day).substring(5)

/** A stretch of days that starts at [from]. The end comes along where it would lie before that. */
fun startAt(from: String, to: String): Pair<String, String> = from to maxOf(from, to)
fun endAt(from: String, to: String): Pair<String, String> = minOf(from, to) to to

/** The unit of a period such as "6w", and the most of them the server takes. */
enum class Span(val key: Char, val most: Int) { Days('d', 180), Weeks('w', 52), Months('m', 60) }

fun periodOf(n: Int, span: Span): String = "${n.coerceIn(1, span.most)}${span.key}"
fun spanOf(period: String, among: List<Span>): Span = among.find { period.endsWith(it.key) } ?: among.first()

/** The entry a step [to] a place between two of them leads to. TalkBack moves a slider with two ends by less than half of the way. */
fun stepped(to: Float, at: Int): Int = (if (to > at) ceil(to) else floor(to)).toInt()
