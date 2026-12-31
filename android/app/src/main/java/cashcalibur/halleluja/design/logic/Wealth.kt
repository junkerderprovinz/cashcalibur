package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.ui.Float
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt

/** What everything was worth at the end of a month, or is worth today. */
data class Stand(val label: String, val sum: Long, val say: String)

/** The recorded months and today behind them. */
val Books.trend: List<Stand>
    get() = data.worth.map { Stand(monthName(it.month), it.value, "${monthName(it.month)}, ${euros(it.value)}") } + Stand(t("today"), worth, t("Today, {sum}", "sum" to euros(worth)))

/** How much more or less it is than when the record began. */
fun sinceThen(first: Stand, here: Stand): String {
    val more = here.sum - first.sum
    val values = arrayOf("sum" to euros(abs(more)), "month" to first.label)
    return if (more < 0) t("{sum} less than in {month}", *values) else t("{sum} more than in {month}", *values)
}

/** The part of the whole in percent. Whatever is there at all has at least one. */
fun percentOf(part: Long, whole: Long): String = t("{n}%", "n" to max(1, (part * 100.0 / whole).roundToInt()))

/** A part of a ring in degrees. */
data class Arc(val start: Float, val sweep: Float)

/** Divides a ring among [sums], with a [gap] behind each where there are several. */
fun arcsOf(sums: List<Long>, gap: Float): List<Arc> {
    val whole = sums.sum().toDouble()
    val between = if (sums.size > 1) gap else 0f
    var from = 0.0
    return sums.map { sum ->
        val length = sum / whole * 360
        Arc(from.toFloat(), max(MARK, length.toFloat() - between)).also { from += length }
    }
}

/** What stays visible of the smallest part. */
private const val MARK = 1.4f

/** From here on a payment is worth a mention of its own. */
private const val LARGE = 10_000L

/** The larger payments of the days ahead, each on the day it goes off. */
fun largeIn(days: List<Ahead>): List<Expected> = days.flatMap { day -> day.list.filter { it.amount <= -LARGE }.map { it.copy(day = day.day) } }

/** Whether it is worth looking further ahead than the month. Only everyday money moves enough for that. */
fun Books.looksAhead(a: Account): Boolean = a.kind == "giro" && a.said != Sort.CreditCard && !a.archived && data.bookings.any { it.account == a.id }

/** Coins of an account with what they are called and worth. Without a [price] the server knows nothing of them but their sign. */
data class Purse(val sign: String, val amount: Double, val name: String, val price: Double?) {
    val worth: Double get() = amount * (price ?: 0.0)
}

/** The coins of an account, those worth the most first. */
fun Books.purseOf(a: Account): List<Purse> = a.coins.map { (sign, n) -> Purse(sign, n, data.coins[sign]?.name ?: sign, data.coins[sign]?.price) }.sortedByDescending { it.worth }

/** The ends of a public address, enough to tell it from another. */
fun shortened(address: String): String = "${address.take(6)}…${address.takeLast(4)}"
