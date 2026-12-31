package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class StretchTest {
    private val days = listOf("2027-01-02", "2026-12-30", "2026-12-24", "2026-12-01", "2026-11-30", "2026-10-01", "2026-09-30", "2026-07-01", "2026-06-30", "2026-01-01", "2025-12-31", "2025-03-05")
    private lateinit var books: Books

    @Before
    fun german() {
        settle()
        speak(Language.German)
        books = reply().copy(bookings = days.mapIndexed { i, day -> booking("${20 - i}", "Markt", day, category = if (i % 2 == 1) "Essen" else null) }, categories = listOf(Category(name = "Essen"))).books()
    }

    private fun shown(f: Filter) = books.listed(Listing(f)).map { it.day }
    private fun chosen(stretch: Stretch, from: Filter = Filter()) = books.stretched(from, stretch)

    @Test
    fun `without a choice the list shows everything, planned bookings as well`() {
        assertEquals(Stretch.All, stretchOf(Filter()))
        assertEquals(days, shown(Filter()))
    }

    @Test
    fun `the last months count the running one, with what is planned in it`() {
        assertEquals(days.subList(1, 4), shown(chosen(Stretch.Month)))
        assertEquals(days.subList(1, 6), shown(chosen(Stretch.Three)))
        assertEquals(days.subList(1, 8), shown(chosen(Stretch.Six)))
        assertEquals(days.subList(1, 10), shown(chosen(Stretch.Year)))
        assertEquals(days, shown(chosen(Stretch.All)))
    }

    @Test
    fun `one choice takes the place of the other and leaves the rest of the filter alone`() {
        var filter = Filter(category = "Essen")
        for (stretch in Stretch.entries - Stretch.One) {
            filter = chosen(stretch, filter)
            assertEquals(stretch, stretchOf(filter))
            assertEquals("Essen", filter.category)
        }
        assertEquals(listOf("2026-12-30", "2026-12-01", "2026-10-01"), shown(chosen(Stretch.Three, filter)))
    }

    @Test
    fun `a stretch of one's own starts with the days that are shown`() {
        fun own(from: Filter) = chosen(Stretch.Own, from)
        assertEquals(Filter(range = Range(Reach.Own, "2026-10-01", "2026-12-31")), own(chosen(Stretch.Three)))
        assertEquals(Filter(range = Range(Reach.Own, "2026-07-01", "2026-07-31")), own(Filter(month = "2026-07")))
        assertEquals(Filter(range = Range(Reach.Own, "2026-12-01", "2026-12-31")), own(Filter()))
    }

    @Test
    fun `a single month keeps the one that is shown and starts with the running one`() {
        assertEquals(days.subList(1, 4), shown(chosen(Stretch.One)))
        val july = Filter(category = "Essen", month = "2026-07")
        assertEquals(Stretch.One, stretchOf(july))
        assertEquals(july, chosen(Stretch.One, july))
        assertEquals(Filter(category = "Essen", month = "2026-12"), chosen(Stretch.One, chosen(Stretch.Year, july)))
    }

    @Test
    fun `a range the list has no name for counts as a stretch of one's own`() {
        assertEquals(listOf(Stretch.Six, Stretch.Own), listOf(Reach.Six, Reach.Twelve).map { stretchOf(Filter(range = books.last(it))) })
    }

    @Test
    fun `the button that takes the filter away again names the time`() {
        assertEquals(listOf("3 Monate", "6 Monate", "Dieses Jahr"), listOf(Stretch.Three, Stretch.Six, Stretch.Year).map { nameOf(chosen(it).range!!) })
    }
}
