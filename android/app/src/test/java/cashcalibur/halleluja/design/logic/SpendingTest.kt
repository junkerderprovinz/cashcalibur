package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class SpendingTest {
    private val food = Category(name = "Lebensmittel", limit = 20_000)

    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun books(vararg spent: Pair<String, Long>) = reply().copy(
        bookings = spent.mapIndexed { i, (day, sum) -> booking("${100 - i}", "Markt", day, -sum, food.name) },
        categories = listOf(food, EARNED),
    ).books()

    private val november = monthRange("2026-11")
    private val december = monthRange("2026-12")

    @Test
    fun `a finished month says what was left over`() {
        val books = books("2026-11-05" to 10_000L)
        assertEquals("100 € mehr raus als rein", books.spentLine(november).plain())
        assertEquals("bis heute", books.spentLine(december))
    }

    @Test
    fun `a category is held against its limit in a month`() {
        val books = books("2026-12-05" to 15_000L, "2026-11-05" to 25_000L, "2026-10-01" to 100L)
        assertEquals("noch 50 € bis zum Limit", books.categoryLine(food, december, 15_000, 24).plain())
        assertEquals("50 € über deinem Limit", books.categoryLine(food, november, 25_000, 30).plain())
    }

    @Test
    fun `without a limit it is held against what is usual`() {
        val books = books("2026-12-05" to 15_000L, "2026-11-01" to 25_000L)
        assertEquals("sonst etwa 250 € im Monat", books.categoryLine(food.copy(limit = null), december, 15_000, 24).plain())
    }

    @Test
    fun `less than a euro beside the usual counts as usual`() {
        assertEquals("so viel wie sonst", courseLine(10_050, 10_000, 5, whole = false))
        assertEquals("50 € weniger als sonst bis dahin", courseLine(5000, 10_000, 5, whole = false).plain())
        assertEquals("50 € mehr als sonst im Monat", courseLine(15_000, 10_000, 5, whole = true).plain())
        assertEquals("20 € am Tag", courseLine(10_000, null, 5, whole = false).plain())
    }

    @Test
    fun `the months of a long stretch are named by the most and the least`() {
        val books = books("2026-12-05" to 90_000L, "2026-11-05" to 10_000L, "2026-10-01" to 30_000L)
        assertEquals("Am meisten im Oktober, am wenigsten im November", books.extremes(books.last(Reach.Three)))
    }
}
