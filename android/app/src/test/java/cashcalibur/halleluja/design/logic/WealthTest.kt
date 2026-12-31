package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.data.Coin
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Held
import cashcalibur.halleluja.design.data.Me
import cashcalibur.halleluja.design.data.Worth
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class WealthTest {
    private val empty = reply(1, Me("1", "Jane"))
    private val giro = account("1", "Hafenbank", 150_000)

    @Before
    fun begin() = settle()

    @Test
    fun `the trend ends with today`() {
        val trend = Books(empty.copy(accounts = listOf(giro), worth = listOf(Worth("2026-11", 100_000)))).trend
        assertEquals(listOf("November" to 100_000L, "heute" to 150_000L), trend.map { it.label to it.sum })
        assertEquals("500 € mehr als im November", sinceThen(trend[0], trend[1]).plain())
        assertEquals("500 € weniger als im heute", sinceThen(trend[1], trend[0]).plain())
    }

    @Test
    fun `even the smallest part has its percent`() {
        assertEquals(listOf("1 %", "50 %", "100 %"), listOf(1L, 500, 1000).map { percentOf(it, 1000).plain() })
    }

    @Test
    fun `a ring is closed by its parts, and one alone has no gap`() {
        assertEquals(listOf(Arc(0f, 360f)), arcsOf(listOf(7), 6f))
        assertEquals(listOf(Arc(0f, 264f), Arc(270f, 84f)), arcsOf(listOf(300, 100), 6f))
        assertEquals(1.4f, arcsOf(listOf(100_000, 1), 6f)[1].sweep, 0f)
    }

    @Test
    fun `a payment counts as large from a hundred on, on the day it goes off`() {
        val days = listOf(Ahead("2027-01-02", 0, listOf(Expected("2026-12-30", name = "Miete", amount = -80_000), Expected("2027-01-02", name = "Strom", amount = -9_999), Expected("2027-01-02", name = "Gehalt", amount = 300_000))))
        assertEquals(listOf("Miete" to "2027-01-02"), largeIn(days).map { it.name to it.day })
    }

    @Test
    fun `only an everyday account with bookings is looked ahead on`() {
        val books = Books(empty.copy(accounts = listOf(giro), bookings = listOf(booking("9", "Rewe", "2026-12-01", -500))))
        assertTrue(books.looksAhead(giro))
        assertFalse(books.looksAhead(giro.copy(id = "2")))
        assertFalse(books.looksAhead(giro.copy(archived = true)))
        assertFalse(books.looksAhead(giro.copy(sort = "kreditkarte")))
        assertFalse(books.looksAhead(giro.copy(kind = "sparen")))
    }

    @Test
    fun `coins are ordered by worth, and one without a price keeps its sign`() {
        val books = Books(empty.copy(coins = mapOf("BTC" to Coin("Bitcoin", 90_000.0), "ETH" to Coin("Ethereum", 3_000.0))))
        val purse = books.purseOf(giro.copy(coins = listOf(Held("XYZ", 5.0), Held("ETH", 1.0), Held("BTC", 0.5))))
        assertEquals(listOf("Bitcoin", "Ethereum", "XYZ"), purse.map { it.name })
        assertEquals(null, purse.last().price)
    }

    @Test
    fun `an address shows its ends`() = assertEquals("bc1qxy…0wlh", shortened("bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh"))
}
