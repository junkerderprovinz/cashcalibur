package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.SALARY
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.data.Offer
import cashcalibur.halleluja.design.data.Pot
import cashcalibur.halleluja.design.data.Prefs
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.Worth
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

class HomeCardsTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    private val all = Prefs(hidden = emptyList())

    @Test
    fun `cards without anything to say are left out`() {
        assertEquals(listOf("vermoegen", "grenzen", "ziele", "kredite", "jahr"), reply().books().shownCards(Prefs()))
        val full = reply().copy(pot = Pot(), ki = Ki(on = true), upcoming = listOf(SALARY), bookings = listOf(booking("1", "Kiosk"))).books()
        assertEquals(listOf("vermoegen", "ki", "grenzen", "offen", "kommt", "kasse", "ziele", "kredite", "jahr", "monat", "wofuer", "zuletzt", "projekte"), full.shownCards(all))
    }

    @Test
    fun `an offer is asked even where its card is off`() {
        val off = Prefs(hidden = listOf("offen"))
        val loose = reply().copy(bookings = listOf(booking("1", "Kiosk")))
        assertFalse("offen" in loose.books().shownCards(off))
        assertTrue("offen" in loose.copy(offers = listOf(Offer("9", "Haushalt", "2"))).books().shownCards(off))
    }

    @Test
    fun `the assistant and the shared pot can only be chosen where there are any`() {
        assertEquals(Prefs.CARDS - "ki" - "kasse", reply().books().cardChoice(Prefs()))
        assertEquals(Prefs.CARDS, reply().copy(ki = Ki(on = true), pot = Pot()).books().cardChoice(Prefs()))
    }

    @Test
    fun `a card takes the place of another one past those that do not show`() {
        val cards = listOf("a", "b", "c", "d")
        assertEquals(listOf("b", "c", "d", "a"), movedCard(cards, listOf("a", "c", "d"), 0, 2))
        assertEquals(listOf("d", "a", "b", "c"), movedCard(cards, listOf("a", "c", "d"), 2, 0))
    }

    @Test
    fun `the order counts as changed once a card has moved or been switched`() {
        assertFalse(Prefs().isArranged)
        assertFalse(Prefs(hidden = Prefs.MORE_CARDS.reversed()).isArranged)
        assertTrue(Prefs(cards = Prefs.CARDS.reversed()).isArranged)
        assertTrue(all.isArranged)
    }

    @Test
    fun `a bank asks to be renewed before its access ends`() {
        val banks = listOf(Bank("A", until = "2026-12-31"), Bank("B", until = "2027-01-01"), Bank("C", trouble = "pin_wrong"), Bank("D", trouble = "service_down"), Bank("E", until = "2026-12-24"), Bank("F", until = "2026-12-25"), Bank("G", until = "2026-12-20"))
        val books = reply().copy(banks = banks).books()
        assertEquals(listOf("A", "C", "E", "F", "G"), books.ending.map { it.name })
        assertEquals("Access expires in 7 days", books.endLine(banks[0]))
        assertEquals(listOf("Access expires today", "Access expires tomorrow", "Access has expired"), banks.drop(4).map(books::endLine))
    }

    @Test
    fun `an expected debit opens its contract where it has one`() {
        val books = reply().copy(contracts = listOf(Contract(id = "7", name = "Strom", amount = 100))).books()
        val debit = Expected("2026-12-26", "2026-12-26", "Strom", -100, contract = "Strom")
        assertEquals(Sheet.ContractCard("7"), books.windowOf(debit))
        assertEquals(Sheet.Coming("2026-12-26 Strom"), books.windowOf(debit.copy(contract = null)))
    }

    @Test
    fun `the wealth is held against the end of the last month`() {
        val reply = reply().copy(accounts = listOf(account(balance = 100_000)))
        assertEquals("in one account", reply.books().worthLine)
        assertEquals("€200 more than at the end of November", reply.copy(worth = listOf(Worth("2026-11", 80_000))).books().worthLine.plain())
        assertEquals("€100 less than at the end of November", reply.copy(worth = listOf(Worth("2026-11", 110_000))).books().worthLine.plain())
    }

    @Test
    fun `a month is held against what was usual by the same day`() {
        val usual = listOf(1000L, 5000L, 9000L)
        assertEquals("spent, about the same as usual", MonthSoFar(5999, usual, day = 2).line)
        assertEquals("spent, €10 more than usual", MonthSoFar(6000, usual, day = 2).line.plain())
        assertEquals("spent, €30 less than usual", MonthSoFar(2000, usual, day = 2).line.plain())
        assertEquals("spent", MonthSoFar(2000, emptyList(), day = 2).line)
        assertEquals(9000L, MonthSoFar(0, usual, day = 2).whole)
    }

    @Test
    fun `payouts are held against the year before`() {
        assertEquals("this year", paidLine(5000, 0))
        assertEquals("this year, €20 less than last year", paidLine(5000, 7000).plain())
        assertEquals("this year, €10 more than last year", paidLine(8000, 7000).plain())
    }
}
