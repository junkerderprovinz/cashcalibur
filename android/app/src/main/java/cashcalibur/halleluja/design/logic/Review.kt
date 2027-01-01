package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlin.math.roundToLong
import kotlinx.serialization.json.JsonPrimitive

/** A sum below the text of a slide, with a bar as long as its [share]. */
data class Measure(val name: String, val sum: Long, val share: Double, val tint: JsonPrimitive?)

/** One thought of a review: a picture, a line over the [big] word and a sentence below it. [explains] names the month the assistant can say more about. */
data class Slide(val id: String, val art: String, val tint: JsonPrimitive, val over: String, val big: String, val text: String, val bars: List<Measure> = emptyList(), val explains: String? = null)

private fun hue(n: Int) = JsonPrimitive(n)

private fun gathered(list: List<Booking>) =
    plural(list.size, "1 transaction has come together. Here is what became of it.", "{n} transactions have come together. Here is what became of them.")

private fun Books.worthIn(month: String) = data.worth.find { it.month == month }?.value

private fun moved(more: Long): String {
    val sum = "sum" to euros(abs(more))
    return if (more < 0) t("Your net worth shrank by {sum}.", sum) else t("Your net worth grew by {sum}.", sum)
}

/** How much the wealth has moved since the year began, or since its first known month. */
private fun Books.grown(year: String): String {
    val start = data.worth.lastOrNull { it.month < year } ?: data.worth.find { it.month.startsWith(year) } ?: return t("This is where your record begins.")
    if (year < data.today.take(4)) worthIn("$year-12")?.let { return moved(it - start.value) }
    val more = worth - start.value
    val month = "month" to if (start.month < year) t("January") else monthName(start.month)
    val sum = "sum" to euros(abs(more))
    return if (more < 0) t("Your net worth has shrunk by {sum} since {month}.", month, sum) else t("Your net worth has grown by {sum} since {month}.", month, sum)
}

/** The same for a single month. */
private fun Books.grownIn(month: String): String {
    val start = worthIn(monthAfter(month, -1))
    val end = if (month == data.today.take(7)) worth else worthIn(month)
    if (start == null || end == null) return t("This is where your record begins.")
    return moved(end - start)
}

private fun Books.mostly(r: Range): Slide? {
    val parts = spentParts(r).filter { it.name != null }
    val top = parts.firstOrNull() ?: return null
    val c = category(top.name)!!
    val bars = if (parts.size > 3) parts.drop(1).take(3).map { Measure(named(it.name!!), it.sum, it.sum.toDouble() / top.sum, category(it.name)?.hue) } else emptyList()
    val text = if (bars.isEmpty()) "${euros(top.sum)}." else t("{sum}, followed by these three.", "sum" to euros(top.sum))
    return Slide("wofuer", c.art ?: "geldsack", c.hue, t("Most of it went on"), named(c.name), text, bars)
}

/** One visit does not make a regular. */
private fun Books.haunt(spent: List<Booking>): Slide? {
    val (shop, visits) = spent.filter { contractOf(it) == null && it.name.isNotEmpty() && it.amount < 0 }.groupBy { it.name }.maxByOrNull { it.value.size } ?: return null
    if (visits.size < 2) return null
    return Slide("laden", "einkaufswagen", hue(3), t("Your regular haunt was"), shop, t("You went there {n} times and left {sum} behind.", "n" to visits.size, "sum" to euros(-total(visits))))
}

/** A new year has little to tell in January, so the one before is shown. */
val Books.yearToShow: String
    get() {
        val (year, month) = data.today.split("-")
        val last = (year.toInt() - 1).toString()
        return if (month == "01" && data.bookings.any { it.day.startsWith(last) }) last else year
    }

/** What a year comes to, the running one up to today, one thought after the other. */
fun Books.yearSlides(year: String): List<Slide> {
    val all = Range(Reach.Own, maxOf(data.bookings.lastOrNull()?.day ?: data.today, "$year-01-01"), minOf(data.today, "$year-12-31"))
    val list = bookingsIn(all)
    val spent = spending(list)
    val months = history.filter { it.startsWith(year) && it < data.today.take(7) && !isPartial(it) }.map { it to -total(spending(inMonth(it))) }.sortedByDescending { it.second }
    val trip = data.projects.filter { it.from.startsWith(year) }.maxByOrNull { costOf(it.id) }
    val goal = data.goals.filter { !it.done }.maxByOrNull { it.inside.toDouble() / it.target }
    return buildList {
        add(Slide("auf", "p-feuerwerk", hue(6), t("Your year"), year, gathered(list)))
        val out = -total(spent)
        val sums = arrayOf("income" to euros(total(list.filter { it.category == INCOME })), "sum" to euros((out / maxOf(1.0, all.monthCount)).roundToLong()))
        add(Slide("aus", "geldbeutel", hue(1), t("You spent"), euros(out), t("You took in {income}. On average, {sum} went out each month.", *sums)))
        mostly(all)?.let(::add)
        haunt(spent)?.let(::add)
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

private val COVERS = listOf("z-schneeflocke", "s-schlittschuh", "g-blumen", "versicherung", "t-schmetterling", "e-erdbeere", "e-eis", "strand", "e-apfel", "t-igel", "p-laterne", "p-weihnachtsbaum")

/** A picture that fits the time of year. */
fun coverOf(month: String): String = COVERS[month.substring(5, 7).toInt() - 1]

/** For this many days a new month has little to tell, so the one before is shown. */
private const val LOOK_BACK = 7

val Books.monthToShow: String
    get() {
        val now = data.today.take(7)
        val last = monthAfter(now, -1)
        return if (data.today.substring(8).toInt() <= LOOK_BACK && inMonth(last).isNotEmpty()) last else now
    }

/** The month the insights offer a review of: the one they show, where it is over. Nothing while it has no bookings. */
fun Books.reviewFor(shown: String?): String? =
    (shown?.takeIf { it != data.today.take(7) } ?: monthToShow).takeIf { bookedIn(monthRange(it)).isNotEmpty() }

/** Any smaller difference counts as usual. */
private const val CLOSE = 1000

private fun Books.compared(month: String): String? {
    val usual = ordinary(month).ifEmpty { return null }
    val running = month == data.today.take(7)
    val more = spentAll(monthRange(month)) - if (running) usual[data.today.substring(8).toInt() - 1] else usual.last()
    val sum = "sum" to euros(abs(more))
    return when {
        abs(more) < CLOSE -> t("That's about what you usually spend.")
        running -> if (more > 0) t("That's {sum} more than you usually spend by this day.", sum) else t("That's {sum} less than you usually spend by this day.", sum)
        else -> if (more > 0) t("That's {sum} more than usual.", sum) else t("That's {sum} less than usual.", sum)
    }
}

/** The category furthest from what it usually costs, other than the one named already. */
private fun Books.unusual(month: String, but: String?): Slide? {
    val range = monthRange(month)
    val change = changes(range).find { it.name != but } ?: return null
    val c = category(change.name)!!
    val sums = arrayOf("sum" to euros(spentIn(c.name, range)), "more" to euros(abs(change.more)))
    val (over, text) = if (change.more > 0) t("More than usual went on") to t("{sum} this time, {more} more than usual.", *sums) else t("Less than usual went on") to t("{sum} this time, {more} less than usual.", *sums)
    return Slide("anders", c.art ?: "geldsack", c.hue, over, named(c.name), text)
}

private fun Books.dearestDay(month: String): Slide? {
    val days = byDay(monthRange(month)).filter { it.sum > 0 }
    if (days.size < 2) return null
    val (day, sum, list) = days.maxBy { it.sum }
    val most = list.minBy { it.amount }
    val values = arrayOf("sum" to euros(sum), "most" to euros(-most.amount), "name" to most.name)
    val text = when {
        most.name.isEmpty() -> t("{sum} went out that day.", *values)
        list.size > 1 -> t("{sum} went out that day, {most} of it at {name}.", *values)
        else -> t("{sum} went out that day, all of it at {name}.", *values)
    }
    return Slide("tag", "z-kalender", hue(5), t("Your most expensive day was"), shortDay(day), text)
}

private fun monthsBetween(a: String, b: String) = (b.take(4).toInt() - a.take(4).toInt()) * 12 + b.substring(5, 7).toInt() - a.substring(5, 7).toInt()

private fun Contract.isDueIn(month: String) = next != null && month >= from && (until == null || month <= until) && monthsBetween(next, month) % (every ?: 1) == 0

/** The contracts of the month after, unless that one is over as well. */
private fun Books.ahead(month: String): Slide? {
    val after = monthAfter(month)
    val due = if (after < data.today.take(7)) emptyList() else data.contracts.filter { it.isDueIn(after) }.sortedByDescending { it.amount }
    if (due.isEmpty()) return null
    val bars = due.take(3).map { Measure(it.name, it.amount, it.amount.toDouble() / due[0].amount, category(it.category)?.hue) }
    val text = if (due.size > 3) t("{n} contracts are due. These three cost the most.", "n" to due.size) else plural(due.size, "1 contract is due.", "{n} contracts are due.")
    return Slide("kommt", "z-rechnung", hue(2), t("Contracts in {month}", "month" to farMonth(after)), euros(due.sumOf { it.amount }), text, bars)
}

/** What a month comes to, or has come to so far, and what the next one brings. */
fun Books.monthSlides(month: String): List<Slide> {
    val range = monthRange(month)
    val list = bookedIn(range)
    val income = t("You took in {income}.", "income" to euros(total(list.filter { it.category == INCOME })))
    return listOfNotNull(
        Slide("auf", coverOf(month), hue(6), t("Your month"), monthName(month), gathered(list)),
        Slide("aus", "geldbeutel", hue(1), t("You spent"), euros(spentAll(range)), listOfNotNull(compared(month), income).joinToString(" "), explains = month.takeIf { data.ki.on && data.ki.review }),
        mostly(range),
        unusual(month, spentParts(range).firstOrNull()?.name),
        dearestDay(month),
        haunt(spending(list)),
        Slide("sparen", "sparen", hue(0), t("You set aside"), euros(maxOf(0, savedIn(list))), grownIn(month)),
        ahead(month),
    )
}
