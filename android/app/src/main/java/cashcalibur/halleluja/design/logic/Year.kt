package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.parts
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlin.math.roundToLong
import kotlinx.serialization.json.JsonPrimitive

/** One thought on the year: a picture, a line over the [big] word and a sentence below it, and [bars] that are measured by the first of them. */
data class Slide(val id: String, val art: String, val tint: JsonPrimitive, val over: String, val big: String, val text: String, val bars: List<Part> = emptyList())

/** How much the wealth has moved since the year began, or since its first known month. */
private fun Books.grown(year: String): String {
    val start = data.worth.lastOrNull { it.month < year } ?: data.worth.find { it.month.startsWith(year) } ?: return t("This is where your record begins.")
    val more = worth - start.value
    val month = "month" to if (start.month < year) t("January") else monthName(start.month)
    val sum = "sum" to euros(abs(more))
    return if (more < 0) t("Your net worth has shrunk by {sum} since {month}.", month, sum) else t("Your net worth has grown by {sum} since {month}.", month, sum)
}

/** What the year up to today comes to, one thought after the other. */
fun Books.slides(year: String): List<Slide> {
    val all = Range(Reach.Own, maxOf(data.bookings.lastOrNull()?.day ?: data.today, "$year-01-01"), data.today)
    val list = bookingsIn(all)
    val spent = spending(list)
    val parts = spentParts(all).filter { it.name != null }
    val shop = spent.filter { contractOf(it) == null && it.name.isNotEmpty() && it.amount < 0 }.groupBy { it.name }.maxByOrNull { it.value.size }
    val months = history.filter { it.startsWith(year) && it < data.today.take(7) && !isPartial(it) }.map { it to -total(spending(inMonth(it))) }.sortedByDescending { it.second }
    val trip = data.projects.filter { it.from.startsWith(year) }.maxByOrNull { costOf(it.id) }
    val goal = data.goals.filter { !it.done }.maxByOrNull { it.inside.toDouble() / it.target }
    fun hue(n: Int) = JsonPrimitive(n)
    return buildList {
        val opening = plural(list.size, "1 transaction has come together. Here is what became of it.", "{n} transactions have come together. Here is what became of them.")
        add(Slide("auf", "p-feuerwerk", hue(6), t("Your year"), year, opening))
        val out = -total(spent)
        val sums = arrayOf("income" to euros(total(list.filter { it.category == INCOME })), "sum" to euros((out / maxOf(1.0, all.monthCount)).roundToLong()))
        add(Slide("aus", "geldbeutel", hue(1), t("You spent"), euros(out), t("You took in {income}. On average, {sum} went out each month.", *sums)))
        parts.firstOrNull()?.let { top ->
            val c = category(top.name)!!
            val text = if (parts.size > 3) t("{sum}, followed by these three.", "sum" to euros(top.sum)) else "${euros(top.sum)}."
            add(Slide("wofuer", c.art ?: "geldsack", c.hue, t("Most of it went on"), named(c.name), text, parts.take(4)))
        }
        // One visit does not make a regular.
        if (shop != null && shop.value.size > 1) {
            add(Slide("laden", "einkaufswagen", hue(3), t("Your regular haunt was"), shop.key, t("You went there {n} times and left {sum} behind.", "n" to shop.value.size, "sum" to euros(-total(shop.value)))))
        }
        if (months.size > 1) {
            val (most, least) = months.first() to months.last()
            val text = t("{most} went out. You were at your thriftiest in {month}, with {least}.", "most" to euros(most.second), "month" to monthName(least.first), "least" to euros(least.second))
            add(Slide("monate", "z-kalender", hue(5), t("Your most expensive month was"), monthName(most.first), text))
        }
        if (trip != null && costOf(trip.id) > 0) add(Slide("reise", trip.art, hue(4), t("This must have been lovely too"), trip.name, t("All in all, it cost {sum}.", "sum" to euros(costOf(trip.id)))))
        add(Slide("sparen", "sparen", hue(0), t("You set aside"), euros(maxOf(0, savedIn(list))), grown(year)))
        val wish = if (goal == null) t("Perhaps with a first savings goal?") else {
            val away = arrayOf("goal" to goal.name, "sum" to euros(goal.target - goal.inside))
            if (goal.joint != null) t("Together you're only {sum} away from {goal}.", *away) else t("You're only {sum} away from {goal}.", *away)
        }
        add(Slide("neu", "p-sekt", hue(2), t("Here's to a good"), (year.toInt() + 1).toString(), wish))
    }
}
