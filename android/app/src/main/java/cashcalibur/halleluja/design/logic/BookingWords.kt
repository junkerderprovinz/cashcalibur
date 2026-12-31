package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.encodeToJsonElement

/** What a place is called: its subcategory, where it has one. */
val Place.label: String get() = named((sub ?: category).orEmpty())

/** What stands for the category while something is entered. Money that comes in belongs to the income even without a finer choice. */
fun categoryWord(place: Place?, out: Boolean): String? = (place?.sub ?: place?.category ?: if (out) null else INCOME)?.let(::named)

fun dayWord(day: String): String = if (abs(daysBetween(Now.today, day)) < 2) relativeDay(day) else shortDay(day)

/** The commands that change a booking to what was typed. The amount has no sign. */
fun editing(b: Booking, name: String, amount: Long, day: String, account: String, place: Place?): List<JsonObject> = listOfNotNull(
    command("editBooking", "id" to b.id, "name" to name, "amount" to amount, "day" to day, "account" to account),
    if (place == null || place == b.place) null else command("sort", "id" to b.id, "place" to WIRE.encodeToJsonElement(place), "always" to false),
)

/** The accounts somebody can enter bookings on, their own first. The others get theirs from the bank. */
val Books.bookable: List<Account> get() = active.filter { !it.connected && it.coins.isEmpty() }.sortedByDescending(::isMine)

/** The banks that bring their bookings by themselves. */
val Books.bringing: List<String> get() = data.banks.map { it.name }.filter { bank -> accountsAt(bank).any { it.coins.isEmpty() } }

/** All parts of a divided booking go together. */
fun dropAsk(b: Booking): String = if (b.split != null) t("Delete all parts?") else t("Really delete?")

fun dropSaid(b: Booking): String {
    val name = "name" to nameOf(b)
    return if (b.split != null) t("{name} has been deleted with all its parts, {sum} in total.", name, "sum" to money(abs(b.split.sum))) else t("{name} has been deleted.", name)
}

/** What to say after sorting several bookings. Refunds stay with their purchase and are not among the [sorted] ones. */
fun sortedSaid(sorted: Int, all: Int, place: Place): String {
    val said = plural(sorted, "1 transaction is now in {place}.", "{n} transactions are now in {place}.", "place" to place.label)
    val back = all - sorted
    return if (back == 0) said else "$said ${plural(back, "One refund stays with its purchase.", "{n} refunds stay with their purchases.")}"
}

/** What to say once [b] is in [place], and with [always] whether earlier ones went along. It goes by where they are, so it has to be asked for before the change. */
fun Books.sortSaid(b: Booking, place: Place, always: Boolean): String {
    val along = always && b.route == null && alike(b).any { it.id != b.id && it.place != place }
    return t(if (along) "{name} now counts towards {place}, earlier ones too." else "{name} now counts towards {place}.", "name" to nameOf(b), "place" to place.label)
}
