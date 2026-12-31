package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Debit
import cashcalibur.halleluja.design.data.Extra
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class LoansTest {
    @Before
    fun december() = settle("2026-12-22")

    private val empty by lazy { reply().books() }
    private val car = Loan("1", "Auto", "auto", 120_000, 0.0, 10_000, "2026-07")
    private val future = car.copy(sum = 600_000, pay = 20_000, from = "2027-06")
    private val house = car.copy(sum = 30_000_000, rate = 1.0, pay = 50_000, from = "2027-01")

    private fun Loan.with(day: String, amount: Long, mode: String) = copy(extras = extras + Extra(day, amount, mode))
    private fun LoanNow.short() = listOf(left, end, months, next)

    @Test
    fun `a loan ends with its last payment`() = assertEquals(listOf(60_000L, "2027-06", 6, "2027-01"), empty.loanNow(car).short())

    @Test
    fun `an extra payment ends the loan sooner or lowers the rate`() {
        fun after(mode: String) = empty.loanNow(car.with("2026-12-10", 30_000, mode)).run { listOf(left, end, pay) }
        assertEquals(listOf(30_000L, "2027-03", 10_000L), after("sooner"))
        assertEquals(listOf(30_000L, "2027-06", 5000L), after("less"))
    }

    @Test
    fun `a loan that is paid off has nothing ahead`() = assertEquals(listOf(0L, "2025-12", 0, null), empty.loanNow(car.copy(from = "2025-01")).short())

    @Test
    fun `an extra payment before the first rate lowers the loan`() {
        fun now(l: Loan) = empty.loanNow(l).run { listOf(left, end, pay) }
        assertEquals(listOf(600_000L, "2029-11", 20_000L), now(future))
        assertEquals(listOf(500_000L, "2029-11", 16_667L), now(future.with("2026-12-10", 100_000, "less")))
        assertEquals(listOf(500_000L, "2029-06", 20_000L), now(future.with("2026-12-10", 100_000, "sooner")))
    }

    @Test
    fun `an extra payment of everything before the first rate pays the loan off`() {
        val now = empty.loanNow(future.with("2026-12-10", 600_000, "less"))
        assertEquals(listOf<Any?>(0L, null, 0, null), now.short())
        assertEquals(1.0, now.share, 0.0)
    }

    @Test
    fun `interest is counted to the cent each month`() {
        val now = empty.loanNow(house)
        assertEquals(Step("2027-01", 29_975_000, 25_000, 50_000), now.ahead[0])
        assertEquals(Step("2027-02", 29_949_979, 24_979, 50_000), now.ahead[1])
        assertEquals(now.ahead.sumOf { it.interest }, now.interest)
    }

    @Test
    fun `a loan of seventy years ends when it is paid off`() {
        val now = empty.loanNow(house)
        assertEquals(listOf(833, "2096-05", 0L), listOf(now.months, now.end, now.ahead.last().left))
    }

    @Test
    fun `a loan that takes more than a hundred years names no end`() = assertNull(empty.loanNow(house.copy(pay = 25_100)).end)

    @Test
    fun `a payment has to be more than the interest`() {
        assertFalse(covers(30_000_000, 1.0, 25_000))
        assertTrue(covers(30_000_000, 1.0, 25_001))
        assertEquals(listOf(10_000L, 8561L), listOf(paymentFor(120_000, 0.0, 12), paymentFor(100_000, 5.0, 12)))
    }

    @Test
    fun `several loans are followed from next month to the latest end`() {
        val list = listOf(car.copy(sum = 600_000, pay = 20_000, from = "2027-01"), car.copy(sum = 480_000, pay = 20_000, from = "2027-12"))
        for (loans in listOf(list, list.reversed())) {
            val all = empty.debts(loans)
            assertEquals(listOf(1_080_000L, "2029-11", 35), listOf(all.left, all.end, all.ahead.size))
            assertEquals(listOf(Owed("2027-01", 1_060_000), Owed("2029-11", 0)), listOf(all.ahead.first(), all.ahead.last()))
        }
    }

    @Test
    fun `loans are followed for a hundred years at most`() {
        val all = empty.debts(listOf(car, car.copy(id = "2", sum = 10_000, from = "9990-01")))
        assertEquals(listOf(70_000L, "9990-01", 1200), listOf(all.left, all.end, all.ahead.size))
    }

    @Test
    fun `without loans nothing is owed`() = assertEquals(Debts(0, 0, null, emptyList()), empty.debts())

    @Test
    fun `a debit that is picked goes along with the loan`() {
        val sent = empty.putLoan(car, Debit("Nordkredit Bank", 10_150, "2026-12-15"))
        val said = """{"do":"putLoan","loan":{"id":"1","name":"Auto","art":"auto","sum":120000,"rate":0.0,"pay":10000,"from":"2026-07","extras":[]},
            "now":{"pay":10000,"end":"2027-06"},"debit":{"name":"Nordkredit Bank","amount":10150,"day":"2026-12-15"}}"""
        assertEquals(Json.parseToJsonElement(said), sent)
        assertFalse("debit" in empty.putLoan(car))
    }

    @Test
    fun `a new loan has no id, and one without an end says so`() {
        val sent = empty.putLoan(house.copy(id = "", pay = 25_100).with("2026-12-10", 100, "sooner"))
        assertEquals(JsonNull, sent.getValue("loan").jsonObject["id"])
        assertEquals(Json.parseToJsonElement("""[{"day":"2026-12-10","amount":100,"mode":"sooner"}]"""), sent.getValue("loan").jsonObject["extras"])
        assertEquals("", sent.getValue("now").jsonObject["end"]?.jsonPrimitive?.content)
    }

    /** The loan with a contract that is next debited on this day. */
    private fun paidBy(l: Loan, next: String?, account: String? = "1") =
        reply().copy(contracts = listOf(Contract("7", l.name, l.pay, day = 27, next = next, from = l.from, account = account)), loans = listOf(l)).books()

    @Test
    fun `a rate the contract still waits for is owed`() {
        assertEquals(listOf(70_000L, "2027-06", 7, "2026-12"), paidBy(car, "2026-12-27").loanNow(car).short())
        assertEquals(listOf(60_000L, "2027-06", 6, "2027-01"), paidBy(car, "2027-01-27").loanNow(car).short())
        assertEquals(listOf(80_000L, "2027-06", 8, "2026-11"), paidBy(car, "2026-11-30").loanNow(car).short())
    }

    @Test
    fun `a loan goes by the calendar until its first debit is known`() = assertEquals(60_000L, paidBy(car, "2026-12-27", account = null).loanNow(car).left)

    @Test
    fun `a loan keeps its contract until the last rate has gone off`() {
        val last = car.copy(sum = 60_000)
        val open = paidBy(last, "2026-12-27")
        assertEquals(listOf(10_000L, "2026-12", 1, "2026-12"), open.loanNow(last).short())
        assertEquals(Json.parseToJsonElement("""{"pay":10000,"end":"2026-12"}"""), open.putLoan(last.copy(name = "Kombi"))["now"])
        assertEquals(JsonNull, paidBy(last, null).putLoan(last)["now"])
    }

    @Test
    fun `an extra payment is taken off at once while a rate is open`() {
        val open = paidBy(car, "2026-12-27")
        assertEquals(listOf(40_000L, "2027-03", 4, "2026-12"), open.loanNow(car.with("2026-12-10", 30_000, "sooner")).short())
        assertEquals(5000L, open.loanNow(car.with("2026-12-10", 30_000, "less")).pay)
        val over = car.with("2026-12-22", 70_000, "less")
        assertEquals(0L, open.loanNow(over).left)
        assertNull(open.loanNow(over).next)
        assertEquals(JsonNull, open.putLoan(over)["now"])
    }

    @Test
    fun `the running month is among those ahead while a rate is open`() {
        val all = paidBy(car, "2026-12-27").debts(listOf(car, car.copy(id = "2", name = "Haus", from = "2027-01")))
        assertEquals(listOf(Owed("2026-12", 180_000), Owed("2027-01", 160_000)), all.ahead.take(2))
        assertEquals(listOf<Any>(190_000L, 13), listOf<Any>(all.left, all.ahead.size))
    }

    @Test
    fun `the form tells a loan that is never paid off from one that takes too long`() {
        fun said(l: Loan) = empty.check(l).run { listOf(now != null, endless, long) }
        assertEquals(listOf(true, false, false), said(car))
        assertEquals(listOf(false, true, false), said(house.copy(pay = 25_000)))
        assertEquals(listOf(false, false, true), said(house.copy(pay = 25_100)))
        for (open in listOf(car.copy(sum = 0), car.copy(pay = 0), car.copy(rate = -1.0))) assertEquals(listOf(false, false, false), said(open))
    }

    @Test
    fun `interest that is saved is named from one euro on`() {
        val now = empty.loanNow(car.copy(rate = 5.0))
        assertEquals(listOf(null, 100L), listOf(99L, 100L).map { interestSaved(now, now.copy(interest = now.interest - it)) })
    }

    @Test
    fun `the next payment names its day once the contract knows it`() {
        speak(Language.English)
        assertEquals("27 January", paidBy(car, "2027-01-27").nextPayment(car, "2027-01"))
        assertEquals("January 2027", paidBy(car, "2027-01-27", account = null).nextPayment(car, "2027-01"))
    }

    @Test
    fun `the first loan brings the category for its payments along`() {
        val catalog = Catalog(asset("catalog.json"))
        assertEquals("Kredite", empty.missingLoanCategory(catalog)?.name)
        fun has(c: Category) = reply().copy(categories = listOf(c)).books().missingLoanCategory(catalog) == null
        assertEquals(listOf(true, true, false), listOf(Category(name = "Kredite"), Category(name = "Raten", art = LOAN_ART), Category(name = "Wohnen")).map(::has))
    }

    @Test
    fun `a rate reads and is typed in the language of the app`() {
        speak(Language.German)
        assertEquals(listOf("3", "4,25"), listOf(3.0, 4.25).map(::rateAsTyped))
        assertEquals("3,46\u00a0%", percent(3.455).replace(' ', '\u00a0'))
        speak(Language.English)
        assertEquals(listOf("3", "4.25"), listOf(3.0, 4.25).map(::rateAsTyped))
        assertEquals("3%", percent(3.0))
    }
}
