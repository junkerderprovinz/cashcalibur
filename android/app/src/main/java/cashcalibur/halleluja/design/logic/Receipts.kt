package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.words.t
import kotlin.math.roundToInt
import kotlinx.serialization.Serializable

/** What the assistant has read on a receipt. It is [complete] where the items add up to the total. */
@Serializable
data class Reading(val total: Long, val day: String? = null, val shop: String? = null, val place: Place? = null, val items: List<Item> = emptyList(), val complete: Boolean = false)

@Serializable
data class Item(val name: String, val amount: Long, val place: Place? = null)

/** What goes to one category when a booking is divided. */
@Serializable
data class Piece(val category: String?, val sub: String? = null, val amount: Long)

private fun Reading.fits(b: Booking) = total == -b.amount

private fun Books.elsewhere(r: Reading, b: Booking) = r.items.filter { it.place != null && it.place.category != b.category && category(it.place.category) != null }

/** The items that belong to another category than the booking they were paid with. Nothing where the receipt was read in part or shows another sum, since a split has to add up. */
fun Books.othersOn(r: Reading, b: Booking): List<Item> {
    if (!r.complete || !r.fits(b)) return emptyList()
    val others = elsewhere(r, b)
    return if (others.sumOf { it.amount } < r.total) others else emptyList()
}

fun Books.whyWhole(r: Reading, b: Booking): String = when {
    !r.complete -> t("Your AI couldn't read everything on the receipt.")
    !r.fits(b) -> t("The receipt says {total}, the transaction {amount}. That's why I can't split it.", "total" to money(r.total), "amount" to money(-b.amount))
    elsewhere(r, b).isNotEmpty() -> t("Everything on the receipt belongs to another category.")
    else -> t("Nothing on the receipt belongs anywhere else.")
}

/** One piece for each place. A discount lowers the place it belongs to. */
fun piecesOf(items: List<Item>): List<Piece> =
    items.groupBy { it.place }.map { (place, list) -> Piece(place?.category, place?.sub, list.sumOf { it.amount }) }.filter { it.amount > 0 }

/** What is left for the booking itself once the typed amounts have gone to others. */
fun leftOver(b: Booking, typed: List<String>): Long = -b.amount - typed.sumOf { toCents(it) ?: 0 }

/** Whether a booking can be divided like this: every part gets something, and so does the booking itself. */
fun canDivide(b: Booking, typed: List<String>): Boolean = typed.isNotEmpty() && typed.all { (toCents(it) ?: 0) > 0 } && leftOver(b, typed) > 0

/** Two years after the purchase, which is what a shop has to stand in for. */
fun usualEnd(bought: String): String = shift(bought, "24m", 1)

/** The size of a photo whose longer side is at most [longest]. */
fun shrunk(width: Int, height: Int, longest: Int): Pair<Int, Int> {
    val scale = minOf(1.0, longest.toDouble() / maxOf(width, height))
    return (width * scale).roundToInt() to (height * scale).roundToInt()
}

private val PDF = "%PDF".encodeToByteArray()

fun isPdf(bytes: ByteArray): Boolean = bytes.take(PDF.size) == PDF.toList()
