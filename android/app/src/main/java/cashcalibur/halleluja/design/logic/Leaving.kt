package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.JsonObject

/** The contracts that only one account was debited for and that go on without it. Those of [loans] always do. */
data class OnlyHere(val free: Int, val loans: Int)

fun Books.onlyHere(a: Account): OnlyHere {
    val (here, elsewhere) = data.bookings.partition { it.account == a.id }.toList().map { list -> list.mapTo(HashSet()) { it.contract } }
    val list = data.contracts.filter { it.name in here && it.name !in elsewhere && (it.until == null || it.until >= Now.month) }
    val ofLoans = list.count { c -> data.loans.any { it.name == c.name } }
    return OnlyHere(list.size - ofLoans, ofLoans)
}

/** A bank without an account in use has nothing left to fetch, so its connection goes with the last one. */
fun Books.cutBy(a: Account): String? = a.bank?.takeIf { !a.archived && a.connected && accountsAt(it).size == 1 }

/** Takes an account out of use with [command], together with what points at it. */
fun Books.leaving(a: Account, command: JsonObject): List<JsonObject> = listOfNotNull(
    cutBy(a)?.let { command("dropBank", "name" to it) },
    command,
    data.prefs.widget.takeIf { it.shows == a.id }?.showing("free"),
)

/** Says what is deleted with an account and what stays behind without it. [along] takes the contracts with it. */
fun Books.whatGoes(a: Account, along: Boolean = false): String {
    val bookings = data.bookings.count { it.account == a.id }
    val goals = data.goals.count { it.account == a.id && it.joint == null }
    val (free, loans) = onlyHere(a)
    val left = if (along) 0 else free + loans
    val seeing = others.filter { it.id in a.shared }.map { nameOf(it) }
    return buildList {
        add(if (bookings == 0) t("There are no transactions on this account.") else plural(bookings, "The transaction on this account goes too, also from Insights.", "The {n} transactions on this account go too, also from Insights."))
        if (seeing.isNotEmpty()) add(plural(seeing.size, "{names} won't see it any more either.", "{names} won't see it any more either.|several", "names" to joined(seeing)))
        if (goals > 0) add(plural(goals, "A savings goal on it goes too.", "{n} savings goals on it go too."))
        cutBy(a)?.let { add(t("The connection to {bank} ends.", "bank" to named(it))) }
        if (left > 0) add(plural(left, "One contract was only paid from here. It stays and still counts.", "{n} contracts were only paid from here. They stay and still count."))
        if (along && free > 0) add(plural(free, "One contract was only paid from here. It goes too.", "{n} contracts were only paid from here. They go too."))
        if (along && loans > 0) add(plural(loans, "The contract of a loan stays and still counts.", "{n} contracts of loans stay and still count."))
    }.joinToString(" ")
}

/** What archiving an account would keep, or null where there is nothing on it. */
fun Books.whatStays(a: Account): String? {
    val goals = data.goals.any { it.account == a.id }
    return when {
        data.bookings.any { it.account == a.id } -> if (goals) t("All transactions and savings goals are kept") else t("All transactions are kept")
        goals -> t("All savings goals are kept")
        else -> null
    }
}

/** Says what was deleted: the account [a] with so many [bookings] and [contracts], and the bank that was [cut] off with it. */
fun deleted(a: Account, bookings: Int, contracts: Int, cut: String?): String {
    val values = arrayOf("name" to named(a.name), "bookings" to count(bookings))
    val said = when {
        bookings == 0 -> t("{name} is deleted.", *values)
        contracts == 0 -> t("{name} is deleted, with {bookings}.", *values)
        else -> plural(contracts, "{name} is deleted, with {bookings} and one contract.", "{name} is deleted, with {bookings} and {n} contracts.", *values)
    }
    return if (cut == null) said else "$said ${t("{bank} is disconnected.", "bank" to named(cut))}"
}
