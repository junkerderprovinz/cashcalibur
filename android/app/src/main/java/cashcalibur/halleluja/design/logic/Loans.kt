package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Debit
import cashcalibur.halleluja.design.data.Extra
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.words.Language
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.t
import java.math.BigDecimal
import java.math.RoundingMode
import java.text.NumberFormat
import kotlin.math.ceil
import kotlin.math.ln
import kotlin.math.pow
import kotlin.math.roundToLong
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.encodeToJsonElement

/** The months in a hundred years. Nothing is followed for longer. */
const val CENTURY = 1200

/** The picture of a loan that has none of its own, and of the category for its payments. */
const val LOAN_ART = "kredit"

/** Less interest saved than this many cents is not worth a word. */
private const val WORTH_SAYING = 100L

/** A month of a loan: what is owed after its payment, and the interest in it. */
data class Step(val month: String, val left: Long, val interest: Long, val pay: Long)

/** Where a loan stands. [next] is missing once nothing is owed, and [end] where it is not paid off within a hundred years. */
data class LoanNow(val left: Long, val pay: Long, val next: String?, val end: String?, val months: Int, val interest: Long, val share: Double, val ahead: List<Step>)

data class Owed(val month: String, val left: Long)

/** All loans together, with what is left at the end of each month [ahead]. */
data class Debts(val left: Long, val pay: Long, val end: String?, val ahead: List<Owed>)

/** The monthly payment that clears a sum in so many months. */
fun paymentFor(sum: Long, rate: Double, months: Int): Long {
    val r = rate / 1200
    return (if (r == 0.0) sum.toDouble() / months else sum * r / (1 - (1 + r).pow(-months))).roundToLong()
}

private fun monthsFor(sum: Long, rate: Double, pay: Long): Int {
    val r = rate / 1200
    val months = if (r == 0.0) sum.toDouble() / pay else -ln(1 - sum * r / pay) / ln(1 + r)
    return maxOf(1, ceil(months - 0.03).toInt())
}

/** A payment that does not even cover the interest never ends the loan. */
fun covers(sum: Long, rate: Double, pay: Long): Boolean = pay > sum * rate / 1200

private class Plan(val left: Long, val pay: Long, val steps: List<Step>)

/** Month by month from the first payment to the last, and what was owed before it. An extra one counts after the payment of its month. */
private fun planOf(l: Loan): Plan {
    var left = l.sum
    var pay = l.pay
    fun payExtra(list: List<Extra>) {
        for (e in list) {
            if (left <= 0) break
            val months = monthsFor(left, l.rate, pay)
            left = maxOf(0, left - e.amount)
            if (e.mode == "less" && left > 0) pay = paymentFor(left, l.rate, months)
        }
    }
    val (early, later) = l.extras.sortedBy { it.day }.partition { it.day < l.from }
    payExtra(early)
    val start = left to pay
    val extras = later.groupBy { it.day.take(7) }
    val steps = buildList {
        var month = l.from
        while (left > 0 && size < CENTURY) {
            val interest = (left * l.rate / 1200).roundToLong()
            left = if (left + interest <= pay * 1.02) 0 else left + interest - pay
            payExtra(extras[month].orEmpty())
            add(Step(month, left, interest, pay))
            month = monthAfter(month)
        }
    }
    return Plan(start.first, start.second, steps)
}

/** The first month whose payment has not gone off yet. The contract knows, once it has had a debit, and a late one can belong to the month before. */
private fun Books.openFrom(l: Loan): String {
    val name = data.loans.find { it.id == l.id }?.name ?: l.name
    val next = data.contracts.find { it.name == name && !it.account.isNullOrEmpty() }?.next?.take(7)
    val after = monthAfter(data.today.take(7))
    return maxOf(l.from, if (next != null && next < after) next else after)
}

fun Books.loanNow(l: Loan): LoanNow {
    val plan = planOf(l)
    val open = openFrom(l)
    val before = plan.steps.lastOrNull { it.month < open }?.left ?: plan.left
    // An extra payment is there at once, even while the payment of its month is still to come.
    val left = maxOf(0, before - l.extras.filter { it.day >= open }.sumOf { it.amount })
    val ahead = if (left > 0) plan.steps.filter { it.month >= open } else emptyList()
    return LoanNow(
        left = left,
        pay = plan.steps.lastOrNull { it.month <= data.today.take(7) }?.pay ?: plan.pay,
        next = ahead.firstOrNull()?.month,
        end = plan.steps.lastOrNull()?.takeIf { it.left == 0L }?.month,
        months = ahead.size,
        interest = ahead.sumOf { it.interest },
        share = 1 - left.toDouble() / l.sum,
        ahead = ahead,
    )
}

/** Follows all loans until the last one is paid or a hundred years are over. The running month counts while a payment of it is still to come. */
fun Books.debts(loans: List<Loan> = data.loans): Debts {
    val all = loans.map(::loanNow).filter { it.left > 0 }
    val end = all.mapNotNull { it.end }.maxOrNull()
    val now = data.today.take(7)
    val first = if (all.any { it.next != null && it.next <= now }) now else monthAfter(now)
    val steps = all.map { loan -> loan to loan.ahead.associate { it.month to it.left } }
    fun leftIn(month: String) = steps.sumOf { (loan, left) -> left[month] ?: if (loan.end == null || loan.end < month) 0L else loan.left }
    val months = generateSequence(first) { monthAfter(it) }.take(CENTURY).takeWhile { end != null && it <= end }
    return Debts(all.sumOf { it.left }, all.sumOf { it.pay }, end, months.map { Owed(it, leftIn(it)) }.toList())
}

/** The interest that is saved going from one plan to another, where it is worth a word. */
fun interestSaved(now: LoanNow, then: LoanNow): Long? = (now.interest - then.interest).takeIf { it >= WORTH_SAYING }

/** What there is to say about a loan while it is typed. There is a [now] once everything is filled in and the payments lead to an end. They do not where the interest is more than the payment, which is [endless], or where they take more than a hundred years, which is [long]. */
class LoanCheck(val now: LoanNow?, val endless: Boolean, val long: Boolean)

fun Books.check(l: Loan): LoanCheck {
    val filled = l.sum > 0 && l.pay > 0 && l.rate >= 0
    val endless = filled && !covers(l.sum, l.rate, l.pay)
    val now = if (filled && !endless) loanNow(l) else null
    val long = now != null && now.left > 0 && now.end == null
    return LoanCheck(now.takeUnless { long }, endless, long)
}

/** When the next payment goes off. Until the first debit nobody knows its day. */
fun Books.nextPayment(l: Loan, month: String): String =
    data.contracts.find { it.name == l.name && !it.account.isNullOrEmpty() }?.nextDebit?.let(::shortDay) ?: farMonth(month)

/** The category for the payments of a loan, which count as spending, where there is none yet. */
fun Books.missingLoanCategory(catalog: Catalog): Category? =
    catalog.optional.first { it.art == LOAN_ART }.category.takeUnless { loan -> data.categories.any { it.name == loan.name || it.art == loan.art } }

/** Another person can have stored a rate with more digits than anybody reads. */
fun percent(rate: Double): String = t("{rate}%", "rate" to NumberFormat.getNumberInstance(Words.language.locale).apply {
    maximumFractionDigits = 2
    roundingMode = RoundingMode.HALF_UP
}.format(rate))

fun rateAsTyped(rate: Double): String =
    BigDecimal.valueOf(rate).stripTrailingZeros().toPlainString().let { if (Words.language == Language.German) it.replace('.', ',') else it }

/** The command that keeps a loan, where one without an id is new. The contract that pays it follows it, and one that is paid off has none. [debit] is the one that was picked for it. */
fun Books.putLoan(l: Loan, debit: Debit? = null): JsonObject {
    val now = loanNow(l)
    return command(
        "putLoan",
        "loan" to mapOf(
            "id" to l.id.ifEmpty { null },
            "name" to l.name,
            "art" to l.art,
            "sum" to l.sum,
            "rate" to l.rate,
            "pay" to l.pay,
            "from" to l.from,
            "extras" to WIRE.encodeToJsonElement(l.extras),
        ),
        "now" to if (now.left > 0) mapOf("pay" to now.pay, "end" to now.end.orEmpty()) else JsonNull,
        "debit" to debit?.let { WIRE.encodeToJsonElement(it) },
    )
}
