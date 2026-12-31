package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.SALARY
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expected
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
}
