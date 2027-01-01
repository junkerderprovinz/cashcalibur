package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.TRANSFER
import cashcalibur.halleluja.design.data.Worth
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val SAVE = "Rücklage"

class YearInReviewTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private var ids = 1000
    private fun line(day: String, name: String, amount: Long, category: String?, account: String = "1") = booking("${ids--}", name, day, amount, category).copy(account = account)
    private fun year(vararg lines: Booking, more: Reply.() -> Reply = { this }) = reply().copy(
        bookings = lines.toList(),
        accounts = listOf(account(balance = 50_000), account("2", "Tagesgeld").copy(kind = "sparen")),
        categories = listOf(Category(name = "Wohnen"), EARNED, Category(name = SAVE, kind = Kind.Save), Category(name = TRANSFER, kind = Kind.Move)),
    ).more().books().yearSlides(Now.year)

    private fun List<Slide>.big(id: String) = single { it.id == id }.big.plain()

    @Test
    fun `counts what was put aside in the running month, but nothing that is only expected`() {
        val slides = year(line("2026-12-10", "Tagesgeld", -20_000, TRANSFER), line("2026-12-10", "Girokonto", 20_000, TRANSFER, "2"), line("2026-11-07", "Sparplan", -10_000, SAVE)) {
            copy(upcoming = listOf(Expected("2026-12-28", "2026-12-28", "Sparplan", -10_000, SAVE)))
        }
        assertEquals("300 €", slides.big("sparen"))
    }

    @Test
    fun `has the first savings of a new year in January`() {
        settle("2027-01-12")
        assertEquals("150 €", year(line("2027-01-05", "Sparplan", -15_000, SAVE), line("2026-12-10", "Sparplan", -10_000, SAVE)).big("sparen"))
    }

    @Test
    fun `the rent makes nobody a regular`() {
        val rent = arrayOf(line("2026-12-01", "Lindenhof", -80_000, "Wohnen").copy(contract = "Lindenhof"), line("2026-11-03", "Lindenhof", -80_000, "Wohnen").copy(contract = "Lindenhof"))
        assertTrue(year(*rent).none { it.id == "laden" })
        assertEquals("Kiosk", year(line("2026-12-02", "Kiosk", -500, "Wohnen"), line("2026-12-01", "Kiosk", -500, "Wohnen"), *rent).big("laden"))
    }

    @Test
    fun `the wealth is compared with the turn of the year, or with its first known month`() {
        fun grown(vararg worth: Worth) = year { copy(worth = worth.toList()) }.single { it.id == "sparen" }.text.plain()
        assertEquals("Hier beginnt die Aufzeichnung.", grown())
        assertEquals("Dein Vermögen ist seit Januar um 100 € gewachsen.", grown(Worth("2025-12", 40_000), Worth("2026-03", 45_000)))
        assertEquals("Dein Vermögen ist seit März um 50 € geschrumpft.", grown(Worth("2026-03", 55_000)))
    }
}

class MonthInReviewTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    private var ids = 1000
    private fun line(day: String, name: String, amount: Long, category: String? = null) = booking("${ids--}", name, day, amount, category)
    private fun contract(name: String, amount: Long, next: String) = Contract(id = name, name = name, amount = amount, next = next, from = "2026-01")
    private fun kept(vararg lines: Booking, more: Reply.() -> Reply = { this }): Books {
        val names = listOf("Lebensmittel", "Freizeit", "Auto", "Haus")
        return reply().copy(
            bookings = lines.sortedByDescending { it.day },
            accounts = listOf(account(balance = 100_000)),
            categories = names.mapIndexed { i, name -> Category(name = name, hue = JsonPrimitive(i + 1)) } + EARNED,
        ).more().books()
    }
    private fun Books.slide(month: String, id: String) = monthSlides(month).find { it.id == id }
    private fun Slide.said() = listOf(over, big.plain(), text.plain())

    /** The same shopping three months in a row, so the next one has something to be compared with. */
    private val usual get() = listOf("2026-08", "2026-09", "2026-10").flatMap { listOf(line("$it-01", "Bäckerei", -10_000, "Lebensmittel"), line("$it-20", "Kino", -5_000, "Freizeit")) }.toTypedArray()

    @Test
    fun `a month says what went out, what came in and how that compares`() {
        val books = kept(*usual, line("2026-11-02", "Markt", -30_000, "Lebensmittel"), line("2026-11-03", "Gehalt", 200_000, INCOME))
        assertEquals(listOf("Your month", "November", "p-laterne"), books.slide("2026-11", "auf")!!.run { listOf(over, big, art) })
        assertEquals(listOf("You spent", "€300", "That's €150 more than usual. You took in €2,000."), books.slide("2026-11", "aus")!!.said())
    }

    @Test
    fun `the running month is compared with the same day of the others`() {
        settle("2026-11-10")
        assertEquals(listOf("You spent", "€40", "That's €60 less than you usually spend by this day. You took in €0."), kept(*usual, line("2026-11-02", "Markt", -4_000, "Lebensmittel")).slide("2026-11", "aus")!!.said())
    }

    @Test
    fun `the assistant can explain a month where it is allowed to`() {
        val market = line("2026-11-02", "Markt", -4_000)
        assertNull(kept(market).slide("2026-11", "aus")!!.explains)
        assertEquals("2026-11", kept(market) { copy(ki = Ki(on = true, review = true)) }.slide("2026-11", "aus")!!.explains)
    }

    @Test
    fun `a booking dated ahead is not spent yet`() {
        settle("2026-12-10")
        assertEquals("€40", kept(line("2026-12-02", "Markt", -4_000), line("2026-12-28", "Werkstatt", -90_000)).slide("2026-12", "aus")!!.big)
    }

    @Test
    fun `the biggest category comes with the next three as bars`() {
        val books = kept(line("2026-11-02", "a", -40_000, "Auto"), line("2026-11-02", "b", -30_000, "Haus"), line("2026-11-02", "c", -20_000, "Freizeit"), line("2026-11-02", "d", -10_000, "Lebensmittel"))
        val slide = books.slide("2026-11", "wofuer")!!
        assertEquals(JsonPrimitive(3), slide.tint)
        assertEquals(listOf(30_000L to 0.75, 20_000L to 0.5, 10_000L to 0.25), slide.bars.map { it.sum to it.share })
        assertEquals(JsonPrimitive(4), slide.bars[0].tint)
    }

    @Test
    fun `what stands out is not the biggest category again`() {
        val slide = kept(*usual, line("2026-11-02", "Markt", -30_000, "Lebensmittel"), line("2026-11-09", "Konzert", -15_000, "Freizeit")).slide("2026-11", "anders")!!
        assertEquals("More than usual went on" to "€150 this time, €100 more than usual.", slide.over to slide.text)
        assertEquals(JsonPrimitive(2), slide.tint)
    }

    @Test
    fun `the most expensive day names its biggest purchase and leaves contracts out`() {
        val books = kept(
            line("2026-11-01", "Lindenhof", -90_000, "Haus").copy(contract = "Miete"),
            line("2026-11-14", "Möbelhaus", -25_000, "Haus"),
            line("2026-11-14", "Markt", -5_000, "Lebensmittel"),
            line("2026-11-20", "Kino", -2_000, "Freizeit"),
        ) { copy(contracts = listOf(contract("Miete", 90_000, "2026-12-01"))) }
        assertEquals(listOf("Your most expensive day was", "14 November", "€300 went out that day, €250 of it at Möbelhaus."), books.slide("2026-11", "tag")!!.said())
    }

    @Test
    fun `a day with a single purchase says where it was`() {
        assertEquals("€250 went out that day, all of it at Möbelhaus.", kept(line("2026-11-14", "Möbelhaus", -25_000, "Haus"), line("2026-11-20", "Kino", -2_000, "Freizeit")).slide("2026-11", "tag")!!.text)
    }

    @Test
    fun `a month looks ahead to the contracts of the next one`() {
        val books = kept(line("2026-12-02", "Markt", -4_000)) {
            copy(
                contracts = listOf(
                    contract("Miete", 90_000, "2027-01-02"),
                    contract("Strom", 8_000, "2027-01-15"),
                    contract("Handy", 2_000, "2027-01-20"),
                    contract("Musik", 1_000, "2027-01-09"),
                    contract("Versicherung", 40_000, "2027-03-01").copy(every = 12),
                    contract("Verein", 6_000, "2027-01-05").copy(every = 3),
                    contract("Fitness", 3_000, "2026-12-28").copy(until = "2026-12"),
                ),
            )
        }
        val slide = books.slide("2026-12", "kommt")!!
        assertEquals(listOf("Contracts in January 2027", "€1,070", "5 contracts are due. These three cost the most."), slide.said())
        assertEquals(listOf("Miete" to 90_000L, "Strom" to 8_000L, "Verein" to 6_000L), slide.bars.map { it.name to it.sum })
        assertEquals(1.0, slide.bars[0].share, 0.0)
    }

    @Test
    fun `a contract that has already gone off this month still belongs to it`() {
        settle("2026-12-05")
        assertEquals("€900", kept(line("2026-11-02", "Markt", -4_000)) { copy(contracts = listOf(contract("Miete", 90_000, "2027-01-02"))) }.slide("2026-11", "kommt")!!.big)
    }

    @Test
    fun `a month from long ago looks ahead to nothing that is over`() {
        assertNull(kept(*usual, line("2026-12-02", "Markt", -4_000)) { copy(contracts = listOf(contract("Miete", 90_000, "2027-01-02"))) }.slide("2026-09", "kommt"))
    }

    @Test
    fun `an empty month has nothing but its cover, its sum and what was saved`() {
        assertEquals(listOf("auf", "aus", "sparen"), kept(line("2026-10-02", "Markt", -4_000), line("2026-12-02", "Markt", -4_000)).monthSlides("2026-11").map { it.id })
    }

    @Test
    fun `the wealth is compared with the end of the month before`() {
        val books = kept(line("2026-11-02", "Markt", -4_000)) { copy(worth = listOf(Worth("2026-10", 90_000), Worth("2026-11", 80_000))) }
        fun grown(month: String) = books.slide(month, "sparen")!!.text
        assertEquals("This is where your record begins.", grown("2026-10"))
        assertEquals("Your net worth shrank by €100.", grown("2026-11"))
        assertEquals("Your net worth grew by €200.", grown("2026-12"))
    }

    @Test
    fun `the first week of a month looks back at the one before`() {
        fun shown(today: String) = settle(today).let { kept(line("2026-11-02", "Markt", -4_000)).monthToShow }
        assertEquals("2026-11", shown("2026-12-07"))
        assertEquals("2026-12", shown("2026-12-08"))
    }

    @Test
    fun `the very first month has none before it`() {
        settle("2026-12-03")
        assertEquals("2026-12", kept(line("2026-12-01", "Markt", -4_000)).monthToShow)
    }

    @Test
    fun `January looks back at the year before`() {
        fun shown(today: String) = settle(today).let { kept(line("2026-11-02", "Markt", -4_000)).yearToShow }
        assertEquals("2026", shown("2027-01-31"))
        assertEquals("2027", shown("2027-02-01"))
    }

    @Test
    fun `the very first year has none before it`() {
        settle("2027-01-10")
        assertEquals("2027", kept(line("2027-01-05", "Markt", -4_000)).yearToShow)
    }

    @Test
    fun `a year that is over ends with its December`() {
        settle("2027-01-10")
        val slides = kept(line("2026-01-02", "Markt", -24_000, "Lebensmittel"), line("2026-12-02", "Gehalt", 120_000, INCOME), line("2027-01-05", "Werkstatt", -90_000, "Auto")) {
            copy(worth = listOf(Worth("2025-12", 50_000), Worth("2026-12", 80_000), Worth("2027-01", 100_000)))
        }.yearSlides("2026").associateBy { it.id }
        assertEquals(listOf("You spent", "€240", "You took in €1,200. On average, €20 went out each month."), slides.getValue("aus").said())
        assertEquals("Your net worth grew by €300.", slides.getValue("sparen").text)
        assertEquals("2027", slides.getValue("neu").big)
    }

    @Test
    fun `the insights offer the month they show, or the one to look at now, if anything was booked`() {
        val books = kept(line("2026-10-02", "Markt", -4_000), line("2026-12-02", "Markt", -4_000))
        assertEquals("2026-10", books.reviewFor("2026-10"))
        assertNull(books.reviewFor("2026-11"))
        assertEquals("2026-12", books.reviewFor("2026-12"))
        assertEquals("2026-12", books.reviewFor(null))
    }
}
