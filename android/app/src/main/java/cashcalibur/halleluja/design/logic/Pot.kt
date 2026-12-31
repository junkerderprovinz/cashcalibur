package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expense
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.data.Portion
import cashcalibur.halleluja.design.data.Settlement
import cashcalibur.halleluja.design.data.Transfer
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlin.math.max

/** Splits an amount evenly the way the server does, with the odd cents going around from the number [turn] of the booking on. */
fun evenly(cents: Long, count: Int, turn: Long): List<Long> = List(count) { i -> cents / count + if ((i - turn).mod(count) < cents % count) 1 else 0 }

/** Whether nobody bears more than the odd cent of an even split. */
fun isEven(parts: Collection<Long>): Boolean = parts.isEmpty() || parts.max() - parts.min() <= 1

/** Who bears how much, and what is [left] of the sum, below zero when it is too much. */
data class Shares(val parts: Map<String, Long>, val left: Long)

/**
 * Gives everybody in [among] what was [typed] for them, and an even part of the rest to the others. Once each has an
 * amount of their own, the one typed first makes up the rest.
 */
fun shareOut(sum: Long, among: List<String>, typed: List<Pair<String, Long>>, turn: Long): Shares {
    val own = typed.filter { it.first in among }
    val set = (if (own.size == among.size && among.size > 1) own.drop(1) else own).toMap()
    val rest = sum - set.values.sum()
    val others = among - set.keys
    val each = others.zip(evenly(max(0, rest), others.size, turn)).toMap()
    return Shares(among.associateWith { set[it] ?: each.getValue(it) }, if (others.isNotEmpty() && rest > 0) 0 else rest)
}

/** The [parts] as the server takes them: names alone for an even split, and else whoever bears something with their amount. */
fun portionsOf(parts: Map<String, Long>): List<Map<String, Any>> =
    if (isEven(parts.values)) parts.keys.map { mapOf("person" to it) } else parts.filterValues { it > 0 }.map { (person, amount) -> mapOf("person" to person, "amount" to amount) }

/** Those who can bear a part, in the order the server gives out the odd cents. */
val Books.bearers: List<Person> get() = data.people.filter { it.joined }.sortedBy { it.id.toLong() }

fun Books.nameFor(id: String): String = if (id == data.person.id) t("You") else data.people.find { it.id == id }?.name.orEmpty().ifEmpty { t("No name") }

/** Picks the wording for a transfer from the person, to them or between two others. */
private fun Books.wordingOf(x: Transfer, fromMe: String, toMe: String, others: String) = if (x.from == data.person.id) fromMe else if (x.to == data.person.id) toMe else others
private fun Books.said(x: Transfer, message: String) = t(message, "from" to nameFor(x.from), "to" to nameFor(x.to))

fun Books.giveLine(x: Transfer): String = said(x, wordingOf(x, "You owe {to}", "{from} owes you", "{from} owes {to}"))
fun Books.givenLine(x: Transfer): String = said(x, wordingOf(x, "You paid {to}", "{from} paid you", "{from} paid {to}"))

/** The message about what is still open, with its places. */
fun Books.openMessage(x: Transfer): String = wordingOf(x, "You still owe {to} {sum}.", "{from} still owes you {sum}.", "{from} still owes {to} {sum}.")

val Settlement.transfer: Transfer get() = Transfer(from, to, amount)
val Books.transfers: List<Transfer> get() = data.pot?.transfers.orEmpty()

infix fun Transfer.isAbout(person: String): Boolean = from == person || to == person

/** The person's own transfers first. */
val Books.orderedTransfers: List<Transfer> get() = transfers.partition { it isAbout data.person.id }.let { (mine, others) -> mine + others }

/** What the person gets, below zero for what they owe. */
val Books.owed: Long get() = transfers.sumOf { if (it.to == data.person.id) it.amount else if (it.from == data.person.id) -it.amount else 0 }

val Books.potLine: String
    get() = when {
        owed > 0 -> t("You're owed {sum}", "sum" to money(owed))
        owed < 0 -> t("You owe {sum}", "sum" to money(abs(owed)))
        else -> t("All settled up")
    }

val Books.withWhom: String
    get() = transfers.filter { it isAbout data.person.id }.map { nameFor(if (it.from == data.person.id) it.to else it.from) }.let { t(if (owed > 0) "by {people}" else "to {people}", "people" to joined(it)) }

private const val RECENT = 45

/** Money on the person's accounts that this transfer could be, the likeliest first. */
fun Books.arrived(x: Transfer): List<Booking> {
    if (x.to != data.person.id) return emptyList()
    val taken = data.pot?.settlements.orEmpty().mapNotNull { it.booking }.toSet()
    val own = data.accounts.filter(::isMine).map { it.id }.toSet()
    val sender = nameFor(x.from).lowercase()
    fun weight(b: Booking) = (if (b.amount == x.amount) 2 else 0) + if (sender in b.name.lowercase()) 1 else 0
    return data.bookings
        .filter { canBeRefund(it) && it.refundOf.isNullOrEmpty() && !it.aside && it.amount <= x.amount && it.account in own && it.id !in taken && daysBetween(it.day, data.today) <= RECENT && weight(it) > 0 }
        .sortedByDescending(::weight)
}

class PotMonth(val month: String, val expenses: List<Expense>) {
    val sum: Long get() = expenses.sumOf { it.amount }
}

val Books.potMonths: List<PotMonth> get() = data.pot?.expenses.orEmpty().groupBy { it.day.take(7) }.map { (month, list) -> PotMonth(month, list) }

/** Who bears a booking that the person has shared, or null for one that is theirs alone. */
fun Books.sharesOf(b: Booking): List<Portion>? = data.pot?.expenses?.find { it.booking == b.id && it.with.isNotEmpty() }?.with

private fun Books.holds(account: String?) = account(account)?.let(::isMine) == true

/** Whether the person has paid this themselves, so that they can share it. */
fun Books.isShareable(b: Booking): Boolean =
    data.pot != null && b.amount < 0 && b.route == null && !b.fix && kindOf(b.category) == null && holds(b.account) && (stillPaid(b) > 0 || sharesOf(b) != null)

/** Only whoever holds the account it is paid from can share a contract, and only while there is a debit to come. */
fun Books.isShareable(c: Contract): Boolean = data.pot != null && !c.over && (c.account.isNullOrEmpty() || holds(c.account))

fun persons(n: Int): String = plural(n, "1 person", "{n} people")

/** How something is shared, for the row that leads there. */
fun Books.sharedLine(portions: List<Portion>?): String {
    if (portions == null) return t("Off")
    val parts = portions.map { it.amount }
    val mine = portions.find { it.person == data.person.id }?.amount ?: 0
    val each = if (isEven(parts)) t("{sum} each", "sum" to money(parts.min())) else if (mine > 0) t("you pay {sum}", "sum" to money(mine)) else t("you pay nothing")
    return "${persons(parts.size)}, $each"
}
