package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Prefs
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs

/** Troubles that last until the person does something about them. */
private val LOCKED = setOf("access_missing", "access_expired", "access_refused", "pin_wrong", "access_locked", "confirm_needed", "product_missing", "product_refused", "enable_missing")

/** An access that ends within a week has to be allowed again soon. */
private const val SOON = 7

private val Bank.isShut get() = givenUp || trouble in LOCKED

/** Banks that let nobody in any more, or soon will not. */
val Books.ending: List<Bank> get() = data.banks.filter { it.isShut || (it.until != null && daysBetween(data.today, it.until) <= SOON) }

fun Books.endLine(b: Bank): String {
    if (b.isShut) return sentence(b.trouble.orEmpty())
    val days = daysBetween(data.today, b.until.orEmpty())
    return when {
        days < 0 -> t("Access has expired")
        days == 0 -> t("Access expires today")
        days == 1 -> t("Access expires tomorrow")
        else -> t("Access expires in {days} days", "days" to days)
    }
}

val Books.unsorted: List<Booking> get() = data.bookings.filter { it.category == null && !it.fix }

/** What goes off before the salary, and then the salary itself. */
val Books.coming: List<Expected> get() = if (paid) due + payday else due

/** A contract has a window of its own, anything else that is expected one that says what to expect. */
fun Books.windowOf(b: Expected): Sheet = contract(b.contract)?.id?.let(Sheet::ContractCard) ?: Sheet.Coming(b.id)

/** Whether a card has something to say. Most of them always do. */
private fun Books.says(card: String, prefs: Prefs): Boolean = when (card) {
    "ki" -> data.ki.on && (data.ki.review || noticed(prefs).isNotEmpty())
    "offen" -> data.offers.isNotEmpty() || unsorted.isNotEmpty() || ending.isNotEmpty() || data.candidates.isNotEmpty() || refundIdeas.isNotEmpty() || unclear.isNotEmpty() || lastChances.isNotEmpty()
    "kommt" -> coming.isNotEmpty()
    "fristen" -> deadlines.isNotEmpty()
    "dividenden" -> paidOut() > 0
    "kasse" -> data.pot != null
    else -> true
}

fun Books.noticed(prefs: Prefs): List<Find> = if (data.ki.finds) finds(prefs.seen) else emptyList()

/** The cards of the overview in their order. Somebody waits for the answer to an offer, so that is asked even where its card is switched off. */
fun Books.shownCards(prefs: Prefs): List<String> = prefs.cards.filter { (it !in prefs.hidden || it == "offen" && data.offers.isNotEmpty()) && says(it, prefs) }

/** The cards there are to choose from. */
fun Books.cardChoice(prefs: Prefs): List<String> = prefs.cards.filter { (it != "ki" || data.ki.on) && (it != "kasse" || data.pot != null) }

/** The order after the card at [from] of those [shown] went to the place of the one at [to]. */
fun movedCard(cards: List<String>, shown: List<String>, from: Int, to: Int): List<String> {
    val at = cards.indexOf(shown[to])
    return (cards - shown[from]).toMutableList().apply { add(at, shown[from]) }
}

val Prefs.isArranged: Boolean get() = cards != Prefs.CARDS || hidden.toSet() != Prefs.MORE_CARDS.toSet()

/** How the wealth stands against the end of the last month. */
val Books.worthLine: String
    get() {
        val before = data.worth.lastOrNull() ?: return plural(active.size, "in one account", "across {n} accounts")
        val more = worth - before.value
        val sum = "sum" to euros(abs(more))
        val month = "month" to monthName(before.month)
        return if (more < 0) t("{sum} less than at the end of {month}", sum, month) else t("{sum} more than at the end of {month}", sum, month)
    }

private const val ABOUT = 1000L

/** What the running month has cost so far, against what is [usual] by the end of each of its days. */
class MonthSoFar(val spent: Long, usual: List<Long>, day: Int) {
    val whole: Long = usual.lastOrNull() ?: 0
    val byNow: Long = usual.getOrElse(day - 1) { 0 }
    val line: String
        get() {
            val more = spent - byNow
            return when {
                whole == 0L -> t("spent")
                abs(more) < ABOUT -> t("spent, about the same as usual")
                more > 0 -> t("spent, {sum} more than usual", "sum" to euros(more))
                else -> t("spent, {sum} less than usual", "sum" to euros(-more))
            }
        }
}

val Books.monthSoFar: MonthSoFar get() = data.today.take(7).let { MonthSoFar(spentAll(monthRange(it)), ordinary(it), data.today.substring(8).toInt()) }

/** What shares paid out this year, against the [before] of last year. */
fun paidLine(now: Long, before: Long): String = when {
    before <= 0 -> t("this year")
    now < before -> t("this year, {sum} less than last year", "sum" to euros(before - now))
    else -> t("this year, {sum} more than last year", "sum" to euros(now - before))
}
