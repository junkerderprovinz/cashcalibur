package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.SALARY
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Idea
import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.data.Prefs
import cashcalibur.halleluja.design.data.Rule
import cashcalibur.halleluja.design.data.over
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class BooksTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun holding(balance: Long) = Books(reply().copy(accounts = listOf(account(balance = balance)), upcoming = listOf(SALARY), categories = listOf(EARNED)))

    @Test
    fun `money that is missing is not offered for spending`() {
        val short = holding(-20_000)
        assertEquals("Bis zum 28. Dezember fehlen dir", short.freeLabel)
        assertEquals("Dann kommt dein Gehalt.", short.freeLine)
        assertEquals("fehlen dir am Zahltag etwa 200 €", short.outlook.plain())
        assertEquals("sind am Zahltag noch etwa 0 € da", holding(-30).outlook.plain())
    }

    @Test
    fun `an account with money on it says what can be spent a day`() {
        val well = holding(40_000)
        assertEquals("Das kannst du bis 28. Dezember noch ausgeben", well.freeLabel)
        assertEquals("Dann kommt dein Gehalt. Bis dahin sind es 100 € am Tag.", well.freeLine.plain())
    }

    @Test
    fun `an open debit and what a yearly contract put aside are not free`() {
        val base = holding(100_000).data
        val books = Books(
            base.copy(
                upcoming = listOf(Expected("2026-12-27", "2026-12-27", "Strom", -8_000, contract = "Strom", account = "1"), SALARY),
                contracts = listOf(Contract("c1", "Strom", -8_000), Contract("c2", "Versicherung", -60_000, saved = 30_000)),
            ),
        )
        assertEquals(62_000L, books.free.left)
        assertEquals(15_500L, books.free.perDay)
    }

    @Test
    fun `without a salary the money lasts until the end of the month`() {
        val books = Books(reply().copy(accounts = listOf(account(balance = 8_000))))
        assertFalse(books.paid)
        assertEquals("2026-12-31", books.payday.day)
    }

    @Test
    fun `an account for the everyday comes before savings`() {
        val books = Books(reply().copy(accounts = listOf(account("1", "Tagesgeld").copy(kind = "sparen"), account("2"))))
        assertEquals("2", books.mainAccount?.id)
    }

    @Test
    fun `a short word of a rule has to stand alone`() {
        assertFalse(holds("Automobil GmbH", "Obi"))
        assertTrue(holds("OBI Markt", "Obi"))
        assertTrue(holds("Supermarkt", "markt"))
    }

    @Test
    fun `the rule with the longest word decides`() {
        val books = Books(reply().copy(rules = listOf(Rule("1", "Markt", category = "Lebensmittel"), Rule("2", "Baumarkt", category = "Wohnen"))))
        assertEquals("2", books.ruleFor("Baumarkt Nord")?.id)
    }

    @Test
    fun `of two words as long the first by the alphabet decides`() {
        val rules = listOf(Rule("1", "Praxis", category = "Gesundheit"), Rule("2", "Müller", category = "Garten"))
        val books = reply().copy(rules = rules, bookings = listOf(booking("1", "Praxis Müller"))).books()
        assertEquals("2", books.ruleFor("Praxis Müller")?.id)
        assertEquals(listOf(0, 1), listOf(books.ruleHits(listOf("Praxis"), "1").size, books.ruleHits(listOf("Müller"), "2").size))
    }

    @Test
    fun `transfers and refunds of other shops do not move along with a booking`() {
        val transfer = booking("3", "Mara Muster").copy(route = listOf("1", "2"))
        val books = reply().copy(
            accounts = listOf(account(), account("2", "Tagesgeld")),
            bookings = listOf(
                booking("1", "Mara Muster"), booking("2", "Mara Muster"), transfer, transfer.copy(id = "4", amount = 1000, account = "2"), booking("5", "Kiosk"),
                booking("6", "Mara Muster", amount = 500).copy(refundOf = "5"), booking("7", "Mara Muster", amount = 500).copy(refundOf = "2"),
            ),
        ).books()
        assertEquals(listOf(setOf("1", "2", "7"), setOf("3")), listOf("1", "3").map { id -> books.alike(books.booking(id)!!).map { it.id }.toSet() })
    }

    @Test
    fun `the way of a transfer tells a hidden account from a deleted one`() {
        val books = reply().copy(accounts = listOf(account())).books()
        assertEquals(listOf("Girokonto > Anderes Konto", "Girokonto > Gelöschtes Konto"), listOf(null, "9").map { books.routeOf(booking("1", "Umbuchung").copy(route = listOf("1", it))) })
    }

    @Test
    fun `a booking from long before anybody was born does not begin the record`() {
        fun recorded(vararg days: String) = reply().copy(bookings = days.map { booking(it, "Markt", it) }).books().run { history to finished }
        assertEquals(listOf("2026-10", "2026-11", "2026-12") to listOf("2026-10", "2026-11"), recorded("0001-01-01", "2026-10-02"))
        assertEquals(listOf("2026-12") to emptyList<String>(), recorded("0001-01-01"))
        assertEquals(listOf("2026-12"), recorded("2027-01-02").first)
    }

    @Test
    fun `the picked month cuts the range while it lies in it`() {
        val books = reply().copy(bookings = listOf(booking("1", "Markt", "2026-10-02"))).books()
        val r = ownRange("2026-10-10", "2026-12-24")
        assertEquals(listOf(monthRange("2026-11"), r, r), listOf("2026-11", "2026-09", null).map { books.shown(r, it) })
        assertEquals(listOf(Filter(month = "2026-11"), Filter(range = r)), listOf(monthRange("2026-11"), r).map(::filterOf))
    }

    @Test
    fun `moves between accounts are not spent`() {
        val books = Books(
            reply().copy(
                categories = listOf(EARNED, Category(name = "Lebensmittel")),
                bookings = listOf(booking("1", "Markt", category = "Lebensmittel"), booking("2", "Gehalt", amount = 200_000, category = EARNED.name), booking("3", "Umzug").copy(aside = true)),
            ),
        )
        assertEquals(listOf("1"), books.spending(books.data.bookings).map { it.id })
        assertEquals(1000L, books.spentOn("Lebensmittel", "2026-12"))
    }

    @Test
    fun `changes go on top of the bookings that are known`() {
        val old = reply().copy(bookings = listOf(booking("2", "Kiosk"), booking("1", "Markt")))
        val news = reply(rev = 2, full = false).copy(bookings = listOf(booking("3", "Bäcker", "2026-12-20"), booking("1", "Supermarkt")), gone = listOf("2"))
        assertEquals(listOf("Bäcker", "Supermarkt"), news.over(old).bookings.map { it.name })
        assertEquals(listOf("Bäcker", "Supermarkt"), news.copy(full = true).over(old).bookings.map { it.name })
    }

    @Test
    fun `a card the server does not know yet comes last and a foreign one goes`() {
        val cards = reply().copy(prefs = Prefs(cards = listOf("ziele", "neu"))).over(null).prefs.cards
        assertEquals("ziele", cards.first())
        assertEquals(Prefs.CARDS.sorted(), cards.sorted())
    }

    @Test
    fun `suggestions are gathered by name and category, the most common first`() {
        fun loose(id: String, name: String, idea: Idea?) = booking(id, name).copy(category = null, sub = null, idea = idea)
        val cinema = Idea("Freizeit", "Kino")
        val bookings = listOf(
            loose("1", "Lindenhof", Idea("Wohnen")), loose("2", "Basar", cinema), loose("3", "Basar", cinema), loose("4", "Basar", Idea("Freizeit")),
            loose("5", "Kiosk", null), booking("6", "Basar").copy(category = "Wohnen", idea = cinema),
        )
        val base = reply().copy(bookings = bookings)
        assertEquals(
            listOf(Suggested("Basar", Place("Freizeit", "Kino"), listOf("2", "3")), Suggested("Basar", Place("Freizeit"), listOf("4")), Suggested("Lindenhof", Place("Wohnen"), listOf("1"))),
            Books(base.copy(ki = Ki(on = true))).suggested,
        )
        assertEquals(emptyList<Suggested>(), Books(base.copy(ki = Ki(on = true, sort = false))).suggested)
    }
}
