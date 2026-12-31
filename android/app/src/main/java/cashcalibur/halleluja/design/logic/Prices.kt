package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.words.t
import java.time.Instant

/** The server asks for prices every half hour, so after this long something is wrong. */
private const val OLD_MS = 6 * 3_600_000L

private fun signsOf(list: List<Account>) = list.flatMap { a -> a.coins.map { it.sign } }.distinct()
private fun inWords(signs: List<String>) = if (signs.size > 2) t("{n} coins", "n" to signs.size) else joined(signs)

/** What an account is worth, as long as that is known. */
fun Books.worthText(a: Account, format: (Long) -> String = ::money): String =
    if (worthOf(a) == 0L && !data.coins.keys.containsAll(signsOf(listOf(a)))) t("unknown") else format(worthOf(a))

/** Why the coins of these accounts are worth something else than the sum says. */
fun Books.doubts(list: List<Account>, now: Long = System.currentTimeMillis()): List<String> {
    val (priced, without) = signsOf(list).partition { it in data.coins }
    val old = priced.associateWith { data.coins.getValue(it).at }.filterValues { now - Instant.parse(it).toEpochMilli() > OLD_MS }
    return buildList {
        if (without.isNotEmpty()) {
            val coins = "coins" to inWords(without)
            add(if (list.any { worthOf(it) != 0L }) t("Without {coins}, the price is missing", coins) else t("The price for {coins} is missing", coins))
        }
        if (old.isNotEmpty()) {
            val since = "when" to ago(old.values.min(), now)
            add(if (old.size < priced.size) t("Prices of {coins} last updated {when}", "coins" to inWords(old.keys.toList()), since) else t("Prices last updated {when}", since))
        }
    }
}
