package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Sub
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class TaxTest {
    private val categories = listOf(
        Category(name = "Spenden", tax = true, subs = listOf(Sub("Verein"))),
        Category(name = "Wohnen", subs = listOf(Sub("Handwerker", tax = true), Sub("Miete"))),
        Category(name = "Freizeit"),
    )

    @Before
    fun start() = settle()

    private fun books(vararg bookings: Booking) = reply().copy(bookings = bookings.toList(), categories = categories).books()
    private fun bought(id: String, category: String?, amount: Long = -1200, day: String = "2026-12-20") = booking(id, id, day, amount, category)

    @Test
    fun `a booking goes by its category or subcategory until it says otherwise itself`() {
        val books = books(
            bought("1", "Spenden").copy(sub = "Verein"), bought("2", "Spenden").copy(tax = false), bought("3", "Spenden").copy(aside = true),
            bought("4", "Wohnen").copy(sub = "Handwerker"), bought("5", "Wohnen").copy(sub = "Miete"), bought("6", "Wohnen"),
            bought("7", "Freizeit").copy(tax = true), bought("8", null), bought("9", null).copy(tax = true),
        )
        assertEquals(listOf("9", "7", "4", "1"), books.data.bookings.filter(books::countsForTax).map { it.id })
        assertEquals(listOf("9", "7", "4", "1"), books.listed(Listing(Filter(tax = true))).map { it.id })
    }

    @Test
    fun `money back lowers the sum of its purchase, and what others bear is left out`() {
        val books = books(
            bought("1", "Freizeit", -24_900).copy(tax = true, receipt = true), bought("2", "Freizeit", 4900).copy(refundOf = "1"), bought("3", "Freizeit", -100),
            bought("4", "Spenden", -10_000).copy(others = 4000), bought("5", "Spenden", -500, "2025-12-31"),
        )
        assertEquals(listOf(Gathered("Spenden", -6000, 1, 0), Gathered("Freizeit", -20_000, 2, 1)), books.gathered("2026"))
        assertEquals(listOf(Gathered("Spenden", -500, 1, 0)), books.gathered("2025"))
    }

    @Test
    fun `the year on offer is the last one until the summer, where there is anything of it`() {
        val old = bought("1", null, day = "2025-05-01")
        assertEquals("2026", books(old).usualTaxYear)
        settle("2026-04-01")
        assertEquals("2025", books(old).usualTaxYear)
        assertEquals("2026", books(bought("1", null, day = "2026-02-01")).usualTaxYear)
    }
}
