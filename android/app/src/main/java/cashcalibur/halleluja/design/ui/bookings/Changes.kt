package cashcalibur.halleluja.design.ui.bookings

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Crossing
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Piece
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.crossingSaid
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.settleCrossing
import cashcalibur.halleluja.design.logic.sortSaid
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.encodeToJsonElement

/** Sorts a booking, with [always] together with all that are like it, and says where they are. Tells whether it went through. */
internal suspend fun Session.sortBooking(id: String, place: Place, always: Boolean): Boolean {
    val said = books.sortSaid(books.booking(id) ?: return false, place, always)
    return tell(command("sort", "id" to id, "place" to WIRE.encodeToJsonElement(place), "always" to always)).also { if (it) sayDone(said) }
}

internal suspend fun Session.patchBooking(id: String, vararg change: Pair<String, Any?>): Boolean = tell(command("patchBooking", "id" to id, *change))

/** Ties the money that came back to what was bought. */
internal suspend fun Session.linkRefund(refund: Booking, purchase: Booking): Boolean =
    tell(command("linkRefund", "id" to refund.id, "to" to purchase.id)).also { if (it) sayDone(t("{amount} from {shop} counts as a refund.", "amount" to money(refund.amount), "shop" to purchase.name)) }

internal suspend fun Session.settle(c: Crossing, moves: Boolean) {
    val said = books.crossingSaid(c, moves)
    if (tell(settleCrossing(c, moves))) sayDone(said)
}

/** Divides a booking and says into how many parts. */
internal suspend fun Session.divide(b: Booking, pieces: List<Piece>): Boolean =
    tell(command("split", "id" to b.id, "parts" to WIRE.encodeToJsonElement(pieces))).also { if (it) sayDone(t("{name} is now split into {n} parts.", "name" to nameOf(b), "n" to pieces.size + 1)) }
