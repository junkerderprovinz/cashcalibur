package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/** An account as the file calls it, and the one here that it belongs to. The name is empty where the file has none. */
@Serializable
data class Arriving(val name: String, val account: String? = null, val count: Int = 0)

@Serializable
data class Target(val category: String, val sub: String? = null)

/** A category as the file calls it, and the one here its bookings go to. */
@Serializable
data class Sorting(val group: String, val name: String, val count: Int = 0, val place: Target? = null)

/** What the file of another app holds and where the server would put it. Without a booking there is no first and last day. */
@Serializable
data class Haul(
    val count: Int = 0,
    val known: Int = 0,
    val from: String? = null,
    val to: String? = null,
    val undated: Int = 0,
    val trades: Int = 0,
    val accounts: List<Arriving> = emptyList(),
    val categories: List<Sorting> = emptyList(),
    val unclear: Table? = null,
)

/** Where the bookings of an account in the file go. */
fun Books.goal(account: String?): String {
    val here = account(account) ?: return t("new")
    val name = named(here.name)
    val holder = others.find { it.id == here.holder }
    return when {
        holder == null -> t("to {account}", "account" to name)
        holder.name.isEmpty() -> t("to {account}, shared with you", "account" to name)
        else -> t("to {account}, from {person}", "account" to name, "person" to holder.name)
    }
}

/** The accounts that can take bookings from a file, my own first. Coins have none. */
val Books.takers: List<Account> get() = active.filter { it.kind != CRYPTO }.sortedBy { !isMine(it) }

/** Where a statement goes: into the account that was [picked] or has this name, or else into a new one. Only a pick leads to one of somebody else. */
fun Books.destination(name: String, picked: String?): Pair<String, String> =
    (picked ?: accountNamed(name)?.id)?.let { "account" to it } ?: ("name" to name)

/** What the lists of a look do not show: where bookings without an account go and which lines stay behind. */
fun Books.hints(haul: Haul): String = buildList {
    val nameless = haul.accounts.find { it.name.isEmpty() }
    if (nameless != null) {
        val known = account(nameless.account)
        add(t("The file has no account name."))
        add(if (known == null) t("A new account is created for the transactions.") else t("The transactions go to “{name}”.", "name" to named(known.name)))
    }
    if (haul.undated > 0) add(plural(haul.undated, "One row is left out because I can't read its date.", "{n} rows are left out because I can't read their dates."))
    if (haul.trades > 0) add(plural(haul.trades, "One investment transaction is left out because I only import money accounts.", "{n} investment transactions are left out because I only import money accounts."))
}.joinToString(" ")

/** An account can arrive with nothing but the balance it began with. */
fun arrived(bookings: Int, accounts: List<Arriving>, app: String): String {
    val opened = accounts.count { it.account == null }
    return when {
        bookings > 0 -> plural(bookings, "1 transaction from {app} is here now.", "{n} transactions from {app} are here now.", "app" to app)
        opened > 0 -> plural(opened, "1 account from {app} is here now.", "{n} accounts from {app} are here now.", "app" to app)
        else -> t("Everything was already here.")
    }
}

/**
 * What somebody has decided about a file, as the server wants to hear it. [to] is the account for bookings that name
 * none, empty for a new one and null while nobody has said.
 */
fun choices(columns: Map<Role, Int>?, to: String?, categories: List<Sorting>?): JsonElement = jsonOf(
    buildMap {
        if (columns != null) put("columns", columns.entries.associate { (role, at) -> role.name.lowercase() to at })
        put("accounts", if (to == null) emptyList() else listOf(mapOf("name" to "", "to" to to.ifEmpty { null })))
        if (categories != null) put("places", categories.map { c -> mapOf("group" to c.group, "name" to c.name, "place" to c.place?.let { p -> listOfNotNull("category" to p.category, p.sub?.let { "sub" to it }).toMap() }) })
    },
)
