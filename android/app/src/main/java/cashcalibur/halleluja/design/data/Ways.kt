package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.Listing
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.filterOf

/** The list with just the bookings of [filter], or with those of one [account]. Archived accounts count in every sum a filter comes from, so they show as well. */
fun Books.listing(filter: Filter, account: String? = null): Listing {
    val others = if (account == null) emptySet() else data.accounts.map { it.id }.toSet() - account
    val archive = if (account != null) account(account)?.archived == true else filter.active && data.accounts.any { it.archived }
    return Listing(filter, off = others, archive = archive)
}

fun Session.showBookings(filter: Filter, account: String? = null) {
    view.listing = books.listing(filter, account)
    view.go(Page.Bookings)
}

/** Opens what is expected: the contract behind it, or else just this one time. */
fun Session.openComing(b: Expected) = open(if (b.contract != null) Sheet.ContractCard(b.contract) else Sheet.Coming(b.id))

/** Goes to the page of a category, or to the bookings that have none, for the days of [r]. */
fun Session.toCategory(name: String?, r: Range) {
    if (name == null) return showBookings(filterOf(r).copy(category = NO_CATEGORY))
    view.lookAt(r, books)
    view.go(Page.Category, name)
}
