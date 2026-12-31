package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject

/**
 * A booking while somebody enters it. The day follows the calendar until one is [picked], [every] is how many months lie
 * between two payments or 0 for one that comes once, and a category that is [ruled] comes from a rule.
 */
@Serializable
data class Entered(
    val account: String?,
    val every: Int = 0,
    val out: Boolean = true,
    val amount: String = "",
    val name: String = "",
    val place: Place? = null,
    val ruled: Boolean = false,
    val picked: String? = null,
) {
    val day: String get() = picked ?: Now.today
    val cents: Long get() = toCents(amount) ?: 0
    val isReady: Boolean get() = cents > 0 && account != null && (!out || place != null)

    /** What it is saved as. Without a name it is called by its category. */
    val title: String get() = name.trim().ifEmpty { if (out) named(place?.category.orEmpty()) else t("Income") }

    fun placed(place: Place?) = copy(place = place, ruled = false)

    /** What was read on a receipt wins over what was typed. */
    fun with(r: Reading) = copy(amount = if (r.total != 0L) plainAmount(r.total) else amount, name = r.shop ?: name, picked = r.day ?: picked).placed(r.place ?: place)

    fun with(d: Dictated) = copy(out = d.amount < 0, amount = plainAmount(abs(d.amount)), name = d.name.orEmpty(), picked = d.day).placed(d.category?.let { Place(it, d.sub) })

    /** The commands that add it. One that comes again also opens a contract, which goes first. */
    fun commands(): List<JsonObject> {
        val category = if (out) place?.category else INCOME
        val again = if (out) every else 0
        val booking = command(
            "addBooking", "name" to title, "amount" to if (out) -cents else cents, "category" to category, "sub" to place?.sub, "account" to account, "day" to day,
            "contract" to title.takeIf { again > 0 },
        )
        if (again == 0) return listOf(booking)
        val contract = mapOf(
            "name" to title, "amount" to cents, "day" to day.substring(8).toInt(), "category" to category, "sub" to place?.sub, "from" to day.take(7), "every" to again,
            "notice" to "", "remind" to false,
        )
        return listOf(command("putContract", "was" to JsonNull, "contract" to contract), booking)
    }
}

/** Gives the entry another name. A rule for it fills in the category while nobody has picked one. */
fun Books.renamed(e: Entered, typed: String): Entered {
    val named = e.copy(name = typed)
    if (!e.out || (e.place != null && !e.ruled)) return named
    val rule = typed.trim().takeIf { it.length > 2 }?.let(::ruleFor)
    return named.copy(place = rule?.place, ruled = rule != null)
}
