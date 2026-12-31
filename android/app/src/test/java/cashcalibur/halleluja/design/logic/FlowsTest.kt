package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.CASH
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.SplitOf
import cashcalibur.halleluja.design.data.TRANSFER
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

private const val FOOD = "Lebensmittel"
private const val GIFTS = "Geschenke"
private const val SAVE = "Rücklage"

class FlowsTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private var ids = 1000
    private fun line(day: String, name: String, amount: Long, category: String? = null, account: String = "1") =
        Booking(id = "${ids--}", day = day, name = name, amount = amount, category = category, account = account)

    private fun coming(day: String, name: String, amount: Long, category: String?, contract: String? = null) = Expected(day, day, name, amount, category, contract = contract, account = "1")

    private fun books(vararg bookings: Booking, upcoming: List<Expected> = emptyList(), contracts: List<String> = emptyList()) = reply().copy(
        bookings = bookings.toList(),
        upcoming = upcoming,
        contracts = contracts.map { Contract(it, it, 0) },
        accounts = listOf(account(), account("2", "Tagesgeld").copy(kind = "sparen"), account("3", "Haushalt"), account("4", "Depot").copy(kind = "depot")),
        categories = listOf(Category(name = FOOD), Category(name = GIFTS), EARNED, Category(name = SAVE, kind = Kind.Save), Category(name = TRANSFER, kind = Kind.Move)),
    ).books()

    private val november = monthRange("2026-11")
    private val december = monthRange("2026-12")

    /** What came in has to fill the bands it is drawn into. */
    private fun balanced(f: Flow) = assertEquals(f.income + f.back + f.own, f.spent.sumOf { it.sum } + maxOf(0, f.saved) + maxOf(0, f.left))

    @Test
    fun `the categories with money back and those with spending add up to the whole`() {
        val books = books(line("2026-10-20", "Markt", -20_010, FOOD), line("2026-11-05", "Markt", -50_000, FOOD), line("2026-11-06", "Laden", 27_315, GIFTS), line("2026-11-07", "Kiosk", -480))
        fun parts(r: Range) = books.spentParts(r) + books.backParts(r)
        assertEquals(listOf(Part(FOOD, 50_000), Part(null, 480), Part(GIFTS, -27_315)), parts(november))
        for (r in listOf(november, ownRange("2026-10-01", "2026-11-30"), ownRange("2026-11-06", "2026-11-06"))) assertEquals(books.spentAll(r), parts(r).sumOf { it.sum })
    }

    @Test
    fun `money back in a category without spending counts`() {
        val f = books(line("2026-11-02", "Gehalt", 200_000, INCOME), line("2026-11-05", "Markt", -50_000, FOOD), line("2026-11-06", "Laden", 30_000, GIFTS), line("2026-11-07", "Sparplan", -10_000, SAVE)).run {
            assertEquals(spentAll(november), flowOf(november).out)
            flowOf(november)
        }
        assertEquals(Flow(200_000, 30_000, 0, listOf(Part(FOOD, 50_000)), 20_000, 0, 10_000, 170_000), f)
        balanced(f)
    }

    @Test
    fun `a month adds up when more came back than was spent`() {
        val f = books(line("2026-11-05", "Markt", -5000, FOOD), line("2026-11-06", "Laden", 30_000, GIFTS)).flowOf(november)
        assertEquals(listOf(-25_000L, 0L, 25_000L), listOf(f.out, f.fixed, f.left))
        balanced(f)
    }

    @Test
    fun `a category that came back to the cent is left out`() {
        val f = books(line("2026-11-02", "Gehalt", 10_000, INCOME), line("2026-11-05", "Laden", -10, GIFTS), line("2026-11-06", "Laden", -20, GIFTS), line("2026-11-07", "Laden", 30, GIFTS)).flowOf(november)
        assertEquals(Flow(10_000, 0, 0, emptyList(), 0, 0, 0, 10_000), f)
    }

    @Test
    fun `a month adds up when savings had to help out`() {
        val f = books(line("2026-11-02", "Gehalt", 10_000, INCOME), line("2026-11-05", "Markt", -50_000, FOOD), line("2026-11-06", "Tagesgeld", 20_000, SAVE)).flowOf(november)
        assertEquals(listOf(-20_000L, 40_000L), listOf(f.left, f.own))
        balanced(f)
    }

    @Test
    fun `an expected salary is income although the employer paid something else since`() {
        val f = books(line("2026-12-10", "Muster GmbH", 24_000, GIFTS), line("2026-11-28", "Muster GmbH", 300_000, INCOME), upcoming = listOf(coming("2026-12-28", "Muster GmbH", 300_000, INCOME))).flowOf(december)
        assertEquals(listOf(300_000L, 24_000L, 324_000L), listOf(f.income, f.back, f.left))
    }

    @Test
    fun `an expected debit goes where its contract was debited last`() {
        val books = books(
            line("2026-12-20", "Abo", -6500, FOOD), line("2026-11-27", "Abo", -900, GIFTS).copy(contract = "Abo"),
            upcoming = listOf(coming("2026-12-27", "Abo", -900, FOOD, "Abo")), contracts = listOf("Abo"),
        )
        assertEquals(listOf(Part(FOOD, 6500), Part(GIFTS, 900)), books.flowOf(december).spent)
    }

    @Test
    fun `an expected debit stays a move where its contract is paid by transfers`() {
        val books = books(
            line("2026-11-27", "Sparplan", -10_000, TRANSFER).copy(contract = "Sparplan"),
            upcoming = listOf(coming("2026-12-27", "Sparplan", -10_000, GIFTS, "Sparplan")), contracts = listOf("Sparplan"),
        )
        assertEquals(Flow(0, 0, 10_000, emptyList(), 0, 0, 10_000, -10_000), books.flowOf(december))
    }

    @Test
    fun `what is expected follows its name only while it has no category`() {
        val books = books(line("2026-12-20", "Bäcker", -500, FOOD))
        assertEquals(listOf(FOOD, GIFTS), listOf(null, GIFTS).map { books.placeOf(coming("2026-12-28", "Bäcker", -500, it)).category })
    }

    @Test
    fun `a divided debit belongs to its contract with every part`() {
        fun rent(month: String) = SplitOf(month, -100_000).let { split ->
            arrayOf(line("$month-03", "Lindenhof", -60_000, GIFTS).copy(id = month, contract = "Lindenhof", split = split), line("$month-03", "Lindenhof", -40_000, FOOD).copy(split = split))
        }
        val books = books(*rent("2026-12"), line("2026-12-04", "Markt", -2400, FOOD), *rent("2026-11"), contracts = listOf("Lindenhof"))
        assertEquals(listOf(100_000L, 100_000L), books.flowOf(november).run { listOf(out, fixed) })
        assertEquals(listOf("2026-12-04" to 2400L), books.byDay(december).filter { it.sum > 0 }.map { it.day to it.sum })
        assertEquals(100L * books.free.days, books.free.left - books.free.atPayday)
    }

    @Test
    fun `a booking dated ahead is not spent before its day`() {
        val books = books(line("2026-12-28", "Werkstatt", -50_000, GIFTS), line("2026-12-10", "Laden", -2400, GIFTS))
        assertEquals(List(4) { 2400L }, listOf(books.spentAll(december), books.course(december).last(), books.spentIn(GIFTS, december), books.byDay(december).maxOf { it.sum }))
        assertEquals(listOf(Part(GIFTS, 2400)), books.spentParts(december))
        assertEquals(52_400L, books.flowOf(december).out)
    }

    private fun saved(vararg bookings: Booking) = books(*bookings).run { savedIn(data.bookings) }
    private fun moved(name: String, amount: Long, vararg route: String, account: String = "1") =
        line("2026-11-10", name, amount, TRANSFER, account).copy(route = route.toList().ifEmpty { null })

    @Test
    fun `a transfer to savings is put aside, less what came back`() =
        assertEquals(20_000L, saved(moved("Rücklage", -30_000, "1", "2"), moved("Rücklage", 30_000, "1", "2", account = "2"), moved("Auto", 10_000, "2", "1")))

    @Test
    fun `cash and money for another everyday account are not put aside`() {
        assertEquals(0L, saved(moved("Automat", -10_000).copy(sub = CASH), moved("Haushaltsgeld", -20_000, "1", "3")))
        assertEquals(0L, saved(moved("Haushaltsgeld", -20_000), moved("Haushaltsgeld", 20_000, account = "3")))
    }

    @Test
    fun `savings count once when a depot buys with the money it got`() {
        val paid = arrayOf(moved("Broker", -10_000, "1", "4"), moved("Broker", 10_000, "1", "4", account = "4"))
        assertEquals(10_000L, saved(*paid))
        assertEquals(10_000L, saved(*paid, line("2026-11-10", "Weltfonds", -10_000, SAVE, account = "4")))
    }

    @Test
    fun `only the own share of a common expense was spent, though all of it left the account`() {
        val books = books(line("2026-12-20", "Markthalle Süd", -6000, FOOD).copy(others = 4800), line("2026-12-19", "Bio-Eck", -1000, FOOD))
        assertEquals(listOf(2200L, 2200L), listOf(books.spentAll(december), books.spentIn(FOOD, december)))
        assertEquals(listOf(-2200L, -7000L), listOf(total(books.data.bookings), moved(books.data.bookings)))
    }

    @Test
    fun `an ordinary month is the average of the finished ones, and a short one keeps its last day`() {
        val books = books(line("2026-11-30", "Markt", -100, FOOD), line("2026-11-01", "Markt", -1000, FOOD), line("2026-10-01", "Markt", -1001, FOOD))
        val usual = books.ordinary("2026-12")
        assertEquals(31, usual.size)
        assertEquals(listOf(1001L, 1051L, 1051L), listOf(usual[0], usual[29], usual[30]))
        assertEquals(1001L, books.ordinary("2026-11").last())
        assertEquals(emptyList<Long>(), books(line("2026-12-02", "Markt", -100)).ordinary("2026-12"))
    }

    @Test
    fun `a change counts from ten euros on, the biggest first`() {
        val before = arrayOf(line("2026-11-28", "Markt", -90_000, FOOD), line("2026-11-05", "Markt", -5000, FOOD), line("2026-11-01", "Laden", -4000, GIFTS))
        val now = arrayOf(line("2026-12-05", "Markt", -6000, FOOD), line("2026-12-06", "Laden", -9000, GIFTS))
        assertEquals(listOf(Change(GIFTS, 5000), Change(FOOD, 1000)), books(*now, *before).changes(december))
        assertEquals(listOf(Change(GIFTS, 5000)), books(now[0].copy(amount = -5999), now[1], *before).changes(december))
    }

    @Test
    fun `a longer time is compared per month with the one before`() {
        val books = books(line("2026-12-10", "Markt", -20_000, FOOD), line("2026-11-25", "Markt", -10_000, FOOD), line("2026-11-01", "Laden", -100, GIFTS))
        assertEquals(listOf(Change(FOOD, 30_440)), books.changes(ownRange("2026-12-05", "2026-12-14")))
    }
}
