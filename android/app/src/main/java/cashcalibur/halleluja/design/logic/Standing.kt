package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Feed
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Kind

/** Money that goes aside every month in the same amount, the account it [lands] on and the newest [booking] of it. */
data class Standing(val key: String, val name: String, val way: String?, val amount: Long, val lands: String, val booking: Booking)

private const val OFTEN = 3

/** A month, and some days for a debit that comes late. */
private const val OVERDUE = 41

/** What ties a recurring booking together: the name with its account, or with both accounts of a transfer. The server reads it too. */
val Booking.feedKey: String get() = "$name|${route?.joinToString(">") { it.orEmpty() } ?: account}"

internal fun Books.foundStanding(): List<Standing> {
    // A goal cannot lie on an account one does not see.
    fun goesAside(b: Booking) = if (b.route != null) b.route[1] != null else kindOf(b.category) == Kind.Save
    return data.bookings.filter { it.amount < 0 && goesAside(it) }.groupBy { it.feedKey }.mapNotNull { (key, list) ->
        val b = list.first()
        val months = list.filter { it.amount == b.amount }.map { it.day.take(7) }.toSet()
        if (finished.count { it in months } < OFTEN) null else Standing(key, b.name, routeOf(b), -b.amount, b.route?.get(1) ?: b.account, b)
    }
}

fun Books.standingOf(b: Booking): Standing? = standing.find { it.key == b.feedKey }

/** What of a recurring booking is not meant for another goal than [but] yet. */
fun Books.spareOf(s: Standing, but: String? = null): Long = s.amount - data.goals.filter { it.id != but }.flatMap { it.feeds }.filter { it.key == s.key }.sumOf { it.amount }
fun Books.fedBy(key: String): List<Goal> = data.goals.filter { g -> g.feeds.any { it.key == key } }
fun Goal.withFeeds(feeds: List<Feed>): Goal = copy(feeds = feeds, monthly = feeds.sumOf { it.amount })

/** Whether the person can still say which account their part of a common goal lies on, since nothing is tied to one yet. */
val Goal.isLoose: Boolean get() = joint != null && (account == null || (saved == 0L && feeds.isEmpty()))

/** Whether a recurring booking can add to a goal. In a common one it counts for whoever it takes the money from. */
fun Books.canFeed(s: Standing, g: Goal): Boolean = (g.account == s.lands || g.isLoose) && (g.joint == null || account(s.booking.account)?.let(::isMine) == true)

/** Whether the feeds of a goal still fit when it lies on this account. The last part of a key is where the money ends up. */
fun keepsFeeds(g: Goal, account: String?): Boolean = g.feeds.isNotEmpty() && (g.account == account || g.feeds.all { it.key.split('|', '>').last() == account })

/** The latest booking of a feed. */
fun Books.lastFor(key: String): Booking? = payments[key]?.first()
fun Books.stillComes(key: String): Boolean = lastFor(key)?.let { daysBetween(it.day, data.today) <= OVERDUE } == true

/** What a goal gets every month, without the bookings that have stopped coming. */
fun Books.arriving(g: Goal): Long = g.monthly - g.feeds.filter { !stillComes(it.key) }.sumOf { it.amount }

/** The accounts a goal can lie on, together with the one it is on by [now]. */
fun Books.holders(now: String? = null): List<Account> {
    val list = active.filter { it.coins.isEmpty() && !isDepot(it) }
    val own = account(now)
    return if (own == null || own in list) list else listOf(own) + list
}
