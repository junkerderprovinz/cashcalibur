package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Position

/** What is expected from shares in a month. */
data class Payout(val month: String, val sum: Long)

/** What shares have paid out during a year such as "2026" or a month, all of them or those [among] some. */
fun Books.paidOut(during: String = data.today.take(4), among: List<Position>? = null): Long {
    val ids = among?.map { it.id }
    return total(payouts.filter { it.day.startsWith(during) && (ids == null || it.position in ids) })
}

/** The next month something is paid out, with what today's pieces would bring. The running month counts until its payout is there. */
fun Books.nextPayout(among: List<Position> = active.flatMap(::positionsOf)): Payout? {
    val held = among.filter { it.pieces != 0.0 }
    val now = data.today.take(7)
    return generateSequence(now) { monthAfter(it) }.take(13).firstNotNullOfOrNull { month ->
        val list = held.filter { month.substring(5).toInt() in it.pays.months && (month != now || paidOut(month, listOf(it)) <= 0) }
        if (list.isEmpty()) null else Payout(month, cents(list.sumOf { it.pieces * it.pays.each }))
    }
}

/** The depot that paid the most this year. One in use goes before the archived ones. */
val Books.bestDepot: Account? get() = data.accounts.filter(::isDepot).sortedWith(compareBy({ it.archived }, { -paidOut(among = positionsOf(it)) })).firstOrNull()
