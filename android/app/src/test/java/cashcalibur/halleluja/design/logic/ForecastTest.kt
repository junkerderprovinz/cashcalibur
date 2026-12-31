package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.SplitOf
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class ForecastTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private val giro = account(balance = 100_000)

    private fun contract(name: String, next: String?, amount: Long, account: String? = "1") =
        Contract(id = name, name = name, amount = amount, day = next?.substring(8)?.toInt() ?: 1, next = next, account = account, from = "2026-01")

    private fun debit(name: String, day: String, amount: Long) = Expected(day, day, name, -amount, contract = name, account = "1")
    private fun salary(day: String, name: String = "Gehalt", amount: Long = 300_000) = Expected(day, day, name, amount, INCOME, account = "1")
    private fun spent(day: String, name: String, amount: Long) = booking("$day $name", name, day, amount)
    private fun Reply.with(vararg bookings: Booking) = copy(accounts = accounts.ifEmpty { listOf(giro) }, categories = listOf(EARNED), bookings = bookings.toList()).books()
    private fun Books.events(id: String = "1") = ahead(account(id)!!).flatMap { (day, _, list) -> list.map { "$day ${it.name} ${it.amount / 100}" } }
    private fun List<Ahead>.on(vararg days: String) = days.map { day -> first { it.day == day }.balance }

    @Test
    fun `a contract leaves the account of its debits, or the main one while there are none`() {
        val two = listOf(giro, account("2", "Gemeinschaftskonto", 100_000))
        val books = reply().copy(accounts = two, contracts = listOf(contract("Autokredit", "2027-01-01", 16_943, null), contract("Strom", "2027-01-01", 16_943, "2"))).with(spent("2026-12-20", "Stadtwerke", -1200))
        assertEquals(listOf(setOf("Autokredit"), setOf("Strom")), two.map { a -> books.ahead(a).flatMap { it.list }.map { it.name }.toSet() })
    }

    @Test
    fun `a divided debit is expected once and is no daily spending`() {
        fun rent(day: String) = SplitOf(day, -100_000).let { split ->
            listOf(spent(day, "Lindenhof", -60_000).copy(id = day, contract = "Lindenhof", split = split), spent(day, "Lindenhof", -40_000).copy(split = split))
        }
        val books = reply().copy(contracts = listOf(contract("Lindenhof", "2027-01-03", 100_000))).with(*(rent("2026-12-03") + rent("2026-11-03")).toTypedArray())
        assertEquals(listOf(0L), books.ahead(giro).on("2027-01-03"))
    }

    @Test
    fun `a booking dated ahead leaves the account on its day and only once`() {
        val books = reply().copy(contracts = listOf(contract("Abo", "2026-12-27", 900)), upcoming = listOf(debit("Abo", "2026-12-27", 900), salary("2026-12-28")))
            .with(spent("2027-01-02", "Hotel", -10_000), spent("2026-12-28", "Werkstatt", -50_000), spent("2026-12-20", "Markt", -1200))
        assertEquals(160_000L, books.balanceToday(giro))
        val month = listOf("19", "20", "24", "26", "27", "28", "31").map { "2026-12-$it" }.toTypedArray()
        assertEquals(listOf(161_200L, 160_000L, 160_000L, 160_000L, 159_100L, 409_100L, 409_100L), books.monthOn(giro).on(*month))
        assertEquals(listOf(160_000L, 159_100L, 409_100L, 399_100L), books.ahead(giro).on("2026-12-24", "2026-12-27", "2026-12-28", "2027-01-02"))
        assertEquals(listOf("Werkstatt", "Gehalt"), books.monthOn(giro).first { it.day == "2026-12-28" }.list.map { it.name })
    }

    @Test
    fun `foreign money leaves the account at the rate of the balance`() {
        val a = giro.copy(rates = mapOf("USD" to 0.9))
        val books = reply().copy(accounts = listOf(a)).with(spent("2026-12-28", "Hotel", -8000).copy(raw = -10_000, currency = "USD"))
        assertEquals(109_000L, books.balanceToday(a))
        assertEquals(listOf(100_000L), books.ahead(a).on("2026-12-28"))
    }

    @Test
    fun `a transfer that is booked for this month already does not come again`() {
        fun move(day: String) = spent(day, "Tagesgeld", -10_000).copy(route = listOf("1", null))
        val books = reply().with(move("2026-12-28"), move("2026-11-28"), move("2026-10-28"), spent("2026-10-01", "Markt", 0))
        assertEquals(listOf("2026-12-28 Tagesgeld -100", "2027-01-28 Tagesgeld -100"), books.events().take(2))
    }

    @Test
    fun `every one of many transfers comes again on its day`() {
        fun moves(day: String) = List(300) { spent(day, "Sparen $it", -100).copy(route = listOf("1", "2")) }
        val books = reply().with(*(moves("2026-12-03") + moves("2026-11-28") + moves("2026-10-28") + spent("2026-10-01", "Markt", -100)).toTypedArray())
        assertEquals(listOf("2027-01-28" to 300, "2027-02-28" to 300), books.ahead(giro).filter { it.list.isNotEmpty() }.map { it.day to it.list.size })
    }

    @Test
    fun `a late debit is expected once tomorrow and then on its day`() {
        settle("2026-12-22")
        val books = reply().copy(contracts = listOf(contract("Kita", "2026-12-16", 30_000))).with()
        assertEquals(listOf("2026-12-23 Kita -300", "2027-01-16 Kita -300", "2027-02-16 Kita -300", "2027-03-16 Kita -300"), books.events())
    }

    @Test
    fun `a debit that came early is not repeated`() {
        settle("2026-12-22")
        val books = reply().copy(contracts = listOf(contract("Miete", "2027-02-01", 89_000))).with()
        assertEquals(listOf("2027-02-01 Miete -890", "2027-03-01 Miete -890"), books.events())
    }

    @Test
    fun `a contract ends with its last month and keeps the last day of a short one`() {
        settle("2026-12-22")
        val books = reply().copy(contracts = listOf(contract("Strom", "2026-12-31", 5000).copy(until = "2027-02"), contract("Handy", null, 1500))).with()
        assertEquals(listOf("2026-12-31 Strom -50", "2027-01-31 Strom -50", "2027-02-28 Strom -50"), books.events())
    }

    @Test
    fun `what went off an archived account goes on in the one that is left`() {
        settle("2026-12-22")
        val books = reply().copy(
            accounts = listOf(account("1", "Alt").copy(archived = true), account("2", "Neu", 100_000)),
            upcoming = listOf(debit("Miete", "2026-12-28", 89_000), salary("2026-12-30", "Muster GmbH", 294_000)),
            contracts = listOf(contract("Miete", "2026-12-28", 89_000)),
        ).with()
        assertEquals(listOf("2026-12-28 Miete -890", "2026-12-30 Muster GmbH 2940"), books.events("2").take(2))
        assertEquals(11_000L, books.free.left)
    }

    @Test
    fun `what is usual on an account is spread over its own months`() {
        settle("2026-12-22")
        val old = (4..9).map { spent("2026-0$it-02", "Laden", -1000) }.toTypedArray()
        val fresh = listOf("2026-11-20", "2026-11-02").map { spent(it, "Laden", -30_000).copy(account = "2") }.toTypedArray()
        val neu = account("2", "Neu", 100_000)
        assertEquals(40_000L, reply().copy(accounts = listOf(account(), neu)).with(*old, *fresh).ahead(neu)[30].balance)
    }

    @Test
    fun `the daily share is only rounded for the day that shows it`() {
        val books = reply().with(spent("2026-11-20", "Laden", -100), spent("2026-11-01", "Laden", 0))
        assertEquals(listOf(100_000L, 99_997L, 99_993L, 99_990L), books.ahead(giro).take(4).map { it.balance })
        assertEquals(99_900L, books.ahead(giro)[30].balance)
    }

    @Test
    fun `a transfer that is a contract counts once`() {
        settle("2026-12-22")
        fun save(day: String) = spent(day, "Bausparer", -10_000).copy(contract = "Bausparer", route = listOf("1", "2"))
        val books = reply().copy(contracts = listOf(contract("Bausparer", "2027-01-20", 10_000))).with(save("2026-11-20"), save("2026-10-20"), save("2026-09-02"))
        assertEquals(listOf("2027-01-20", "2027-02-20", "2027-03-20").map { "$it Bausparer -100" }, books.events())
    }
}
