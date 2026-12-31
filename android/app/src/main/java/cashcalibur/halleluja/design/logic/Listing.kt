package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t

/** The last day the list can be cut to. Planned bookings may lie beyond the running year. */
val Books.latest: String get() = "${maxOf(data.bookings.firstOrNull()?.day.orEmpty(), Now.today).take(4)}-12-31"

/** What a filter asks for, each by its name and with what is left of the filter without it. */
val Filter.marks: List<Pair<String, Filter>>
    get() = listOfNotNull(
        category?.let { named(it) to copy(category = null, sub = null) },
        sub?.let { named(it) to copy(sub = null) },
        month?.let { monthName(it) to copy(month = null) },
        range?.let { nameOf(it) to copy(range = null) },
        if (guarantee) t("With a warranty") to copy(guarantee = false) else null,
        if (tax) t("For your tax return") to copy(tax = false) else null,
    )

/** The accounts the list can switch on and off. Coins are not booked, so theirs would have nothing to switch. */
fun Books.choice(list: Listing): List<Account> = (active + if (list.archive) data.accounts.filter { it.archived } else emptyList()).filter { it.coins.isEmpty() }

/** What the [bookings] of a month come to: the figure the page of the category shows, where only the sending side of a transfer counts, or else what was spent. */
fun Books.sumSaid(filter: Filter, bookings: List<Booking>): String = when (kindOf(filter.category)) {
    null -> money(-total(spending(bookings)))
    Kind.Move -> signed(total(bookings.filter { it.amount < 0 }))
    else -> signed(total(bookings))
}

/** Why the list is empty. */
fun Books.nothingSaid(list: Listing): String {
    val choice = choice(list)
    return when {
        choice.isEmpty() && data.accounts.any { it.archived } -> t("Your transactions are in the archive.")
        choice.all { it.id in list.off } -> t("{tap} an account above.", "tap" to t("Tap"))
        list.find.isNotBlank() -> t("Nothing found for “{text}”.", "text" to list.find.trim())
        list.filter.active -> t("No transaction fits this filter.")
        else -> t("There are no transactions here yet.")
    }
}
