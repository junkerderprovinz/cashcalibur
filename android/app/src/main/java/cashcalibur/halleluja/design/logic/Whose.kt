package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Landed
import cashcalibur.halleluja.design.data.Prefs
import cashcalibur.halleluja.design.data.WidgetPrefs
import cashcalibur.halleluja.design.net.command
import kotlinx.serialization.json.JsonObject

/** Cash lies at no bank. */
private val CASH = Regex("^(bar|kasse)$|bargeld|portemonnaie|geldbörse|geldbeutel|brieftasche", RegexOption.IGNORE_CASE)
private val MONEY = setOf("giro", "sparen")

/** My accounts that a bank could turn out to have as well. */
val Books.byHand: List<Account> get() = active.filter { isMine(it) && !it.connected && !CASH.containsMatchIn(it.name.trim()) }

/** What the person keeps by hand that one of a bank could be. One that nobody said the kind of passes for cash and could be any. */
fun Books.candidates(of: Account): List<Account> = byHand.filter { it.kind == "bar" || it.kind == of.kind || (it.kind in MONEY && of.kind in MONEY) }

/** What is left of that for an account the person is asked about. One by hand can only be one of the bank, and the first pick counts. */
fun Books.left(of: Account, asked: List<Account>, picks: Map<String, String?>): List<Account> {
    val taken = asked.takeWhile { it.id != of.id }.map { picks[it.id] }
    return candidates(of).filter { it.id !in taken }
}

/** Lets the widget of the home screen show something else. It goes out with every field, since what is stored takes the place of the usual one as a whole. */
fun WidgetPrefs.showing(what: String): JsonObject = command(
    "prefs",
    "patch" to mapOf("widget" to mapOf("shows" to what, "hide" to hide, "period" to mapOf("kind" to period.kind, "from" to period.from, "to" to period.to))),
)

/** Lets the account of a bank go on as one kept by hand. The widget is the only place outside of the accounts that may show it. */
fun joining(a: Account, own: Account, prefs: Prefs): List<JsonObject> =
    listOfNotNull(command("joinAccount", "id" to a.id, "with" to own.id), if (prefs.widget.shows == a.id) prefs.widget.showing(own.id) else null)

/** My account of this name. Somebody else can share one with me that is called the same. */
fun Books.accountNamed(name: String): Account? = data.accounts.find { isMine(it) && it.name == name }

private val Account.number get() = id.toLong()

/** Accounts are numbered in the order they come, so everything new lies above this. */
val Books.newest: Long get() = data.accounts.maxOfOrNull { it.number } ?: 0

/** My accounts that have come since then. */
fun Books.fresh(since: Long): List<Account> = data.accounts.filter { isMine(it) && it.number > since }

/** What banks have brought since then that could be here already. */
fun Books.brought(since: Long): List<Account> = fresh(since).filter { it.connected && candidates(it).isNotEmpty() }

/** Where a [bank] has just been allowed that brings an account there is something to ask about. Whatever came after [known] is from this bank then. */
fun Books.landed(bank: String, known: Long?): Landed? =
    if (known == null || (byHand.isEmpty() && others.isEmpty()) || fresh(known).any { it.bank != bank }) null else Landed(bank, known)
