package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Crossing
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.JsonObject

private fun Books.called(account: String) = named(account(account)?.name.orEmpty())

/** The pairs of accounts the app still asks about. */
val Books.unclear: List<Crossing> get() = data.crossings.filter { it.moves == null }
fun Books.crossingOf(b: Booking): Crossing? = data.crossings.find { b.id in it.bookings }
fun Books.between(c: Crossing): String = t("From {from} to {to}", "from" to called(c.account), "to" to called(c.other))

fun Books.question(c: Crossing): String {
    val holder = others.find { it.id == account(c.other)?.holder }?.name
    val asked = t("Is this spending, such as for the rent, or only a transfer?")
    return if (holder.isNullOrEmpty()) asked else "$asked ${t("{account} belongs to {person}.", "account" to called(c.other), "person" to holder)}"
}

fun Books.transferTo(c: Crossing): String = t("Transfer to {account}", "account" to called(c.other))

/** Counts for every payment between the two accounts, those that are still to come as well. */
fun settleCrossing(c: Crossing, moves: Boolean): JsonObject = command("crossing", "account" to c.account, "other" to c.other, "moves" to moves)

/** What to say once that is settled. */
fun Books.crossingSaid(c: Crossing, moves: Boolean): String =
    t(if (moves) "Payments to {account} are transfers, the earlier ones too." else "Payments to {account} count as spending, the earlier ones too.", "account" to called(c.other))
