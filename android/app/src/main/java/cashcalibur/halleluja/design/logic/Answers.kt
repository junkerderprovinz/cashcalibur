package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import kotlin.math.abs
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

@Serializable
enum class RowKind {
    @SerialName("month") Month,
    @SerialName("more") More,
    @SerialName("usual") Usual,
    @SerialName("contract") Contract,
    @SerialName("payee") Payee,
    @SerialName("goal") Goal,
}

@Serializable
class ReplyRow(val kind: RowKind, val name: String, val amount: Long, val category: String? = null, val month: String? = null)

/** What an answer rests on. */
@Serializable
class Sources(val bookings: Int, val contracts: Int, val since: String? = null)

/** A booking the assistant has understood, to be confirmed. */
@Serializable
data class Draft(val name: String = "", val amount: Long, val category: String? = null, val sub: String? = null, val account: String, val day: String)

/** An answer as the server sends it. [missing] is what it still needs for an entry: amount, account or day. */
@Serializable
class KiReply(val text: String? = null, val rows: List<ReplyRow> = emptyList(), val from: Sources, val entry: Draft? = null, val missing: String? = null)

/** [month] is the one a sum is from, [since] the first of several that it adds up. */
data class AnswerRow(val name: String, val value: String, val category: String? = null, val month: String? = null, val since: String? = null)

/** What the assistant said, ready to be shown, and in [from] where it has that from. */
data class Answer(val text: String, val rows: List<AnswerRow> = emptyList(), val from: String, val entry: Draft? = null)

/** A question with its [answer], which is missing while the assistant thinks. [done] is the booking that came of it. */
data class Turn(val question: String, val answer: Answer? = null, val done: String? = null)

fun questions(): List<String> = listOf(
    t("Will my money last until payday?"),
    t("What has got more expensive?"),
    t("Where can I save?"),
    t("Can I afford {sign}300?", "sign" to currencySign()),
    t("Add {sign}12 at the bakery", "sign" to currencySign()),
)

private val ORDER = Regex("""^((bitte|please)\s+)?(trage?|buche?|notiere?|schreibe?|add|enter|note|log|record|write)\s""", RegexOption.IGNORE_CASE)

/** Whoever dictates says what to enter, and the assistant takes a sentence as such only when it starts like an order. */
fun asOrder(text: String): String = if (text.contains(ORDER)) text else t("Add {text}", "text" to text)

private const val REMEMBERED = 4

/** A question with the last few answers, so that it can refer to them. */
fun asking(question: String, talk: List<Turn>): JsonObject {
    val before = talk.filter { it.answer != null && it.answer.entry == null }.takeLast(REMEMBERED)
    return buildJsonObject {
        put("question", question)
        put("before", jsonOf(before.map { mapOf("question" to it.question, "text" to it.answer!!.text) }))
    }
}

fun Books.told(said: KiReply): Answer {
    val sign = "sign" to currencySign()
    val ask = when (said.missing) {
        null -> null
        "account" -> t("For that I need an account you keep by hand, for cash for example. You can create one under Accounts.")
        "day" -> t("I didn't understand the day. It's best to say it like this: “Add {sign}12 at the bakery on 20 December”.", sign)
        else -> t("Sure. How much was it, and where? For example “Add {sign}12 at the bakery”.", sign)
    }
    if (ask != null) return Answer(ask, from = t("Nothing added yet"))
    if (said.entry != null) {
        val entry = said.entry.copy(name = said.entry.name.ifEmpty { if (said.entry.amount < 0) t("Expense") else t("Income") })
        return Answer(t("Shall I add it like this?"), from = t("{day}, on {account}", "day" to relativeDay(entry.day), "account" to named(account(entry.account)?.name.orEmpty())), entry = entry)
    }
    val single = said.rows.map { it.name }.distinct().size == 1
    return Answer(said.text.orEmpty(), said.rows.map { answerRow(it, single) }, sourcesSaid(said.from))
}

/** Several months of one thing are told apart by the month, anything else by its name. */
private fun Books.answerRow(r: ReplyRow, single: Boolean): AnswerRow {
    val name = when (r.kind) {
        RowKind.Month -> if (r.month != null && single) monthName(r.month) else named(r.name)
        RowKind.More, RowKind.Usual -> named(r.name)
        else -> r.name
    }
    val value = when (r.kind) {
        RowKind.More -> t("{sum} more", "sum" to euros(r.amount))
        RowKind.Usual -> t("usually {sum}", "sum" to euros(r.amount))
        RowKind.Contract -> "${money(r.amount)} ${contract(r.name)?.rhythm?.per.orEmpty()}".trim()
        RowKind.Payee -> t("{sum} since {month}", "sum" to money(r.amount), "month" to monthName(r.month!!))
        else -> euros(r.amount)
    }
    return if (r.kind == RowKind.Payee) AnswerRow(name, value, r.category, since = r.month) else AnswerRow(name, value, r.category, r.month)
}

private fun sourcesSaid(from: Sources): String {
    val bookings = "bookings" to count(from.bookings)
    val contracts = "contracts" to plural(from.contracts, "1 contract|based on", "{n} contracts|based on")
    val month = "month" to from.since?.let(::monthName)
    return when {
        from.contracts == 0 -> if (from.since == null) t("Based on {bookings}", bookings) else t("Based on {bookings} since {month}", bookings, month)
        from.since == null -> t("Based on {bookings} and {contracts}", bookings, contracts)
        else -> t("Based on {bookings} and {contracts} since {month}", bookings, contracts, month)
    }
}

/** Less than this above the usual is not worth a word. */
private const val WORTH_SAYING = 1000

private fun Books.above(month: String): List<Change> = data.categories.filter { it.kind == null }
    .mapNotNull { c -> usual(c.name)?.let { Change(c.name, spentOn(c.name, month) - it) } }.filter { it.more >= WORTH_SAYING }.sortedByDescending { it.more }

/** Whether the money lasts and what cost more than usual, worked out here without the assistant. */
fun Books.headline(): String {
    if (free.from == null) return t("I need an account for that first.")
    val sum = "sum" to euros(abs(free.atPayday))
    val lasts = when {
        free.atPayday >= 0 -> if (paid) t("Your money will last until payday, with about {sum} left over.", sum) else t("Your money will last until the end of the month, with about {sum} left over.", sum)
        paid -> t("It gets tight before payday, you'd be about {sum} short.", sum)
        else -> t("It gets tight before the end of the month, you'd be about {sum} short.", sum)
    }
    val above = above(data.today.take(7))
    if (above.isEmpty()) return lasts
    val first = "first" to named(above[0].name)
    val more = if (above.size == 1) t("More than usual went on {first}.", first) else t("More than usual went on {first} and {second}.", first, "second" to named(above[1].name))
    return "$lasts $more"
}

/** A month in one or two sentences, for when the assistant has nothing to say about it. */
fun Books.review(month: String): Answer {
    val list = inMonth(month)
    val more = above(month)
    val out = "out" to euros(spentAll(monthRange(month)))
    val name = "month" to monthName(month)
    val sums = if (month == data.today.take(7)) t("You've spent {out} in {month} so far.", out, name)
    else t("In {month} you spent {out} and took in {income}.", name, out, "income" to euros(total(list.filter { kindOf(it.category) == Kind.In })))
    val most = more.firstOrNull()?.let { t("{category} is furthest above the usual, by {sum}.", "category" to named(it.name), "sum" to euros(it.more)) } ?: t("No category is noticeably above the usual.")
    return Answer("$sums $most", more.take(3).map { AnswerRow(named(it.name), t("{sum} more", "sum" to euros(it.more)), it.name) }, t("Based on {bookings}", "bookings" to count(list.size)))
}
