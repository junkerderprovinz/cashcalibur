package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class MonthLineTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun months(n: Int, from: String = "2023-01") = List(n) { monthAfter(from, it) }
    private fun List<Tick>.labels() = map { it.label }

    @Test
    fun `the days of a month stand below the days of the week`() {
        assertEquals(listOf("Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"), weekdays)
        assertEquals(listOf(1, 6, 0), listOf("2026-12-01", "2026-11-01", "2026-12-07").map(::leadOf))
    }

    @Test
    fun `a year names every month`() = assertEquals(months(12).map(::monthShort), ticks(months(12)).labels())

    @Test
    fun `a longer line names a few months, and January by its year`() {
        assertEquals(listOf("2023", "Apr", "Jul", "Okt", "2024", "Apr", "Jul", "Okt"), ticks(months(24)).labels())
        assertEquals(listOf("2023", "Jul", "2024", "Jul", "2025", "Jul"), ticks(months(36)).labels())
        assertEquals(listOf(0, 12, 24, 36, 48), ticks(months(60)).map { it.at })
    }

    @Test
    fun `the picked month is named and the names beside it give way`() {
        assertEquals(listOf(0, 3, 7, 12, 15, 18, 21), ticks(months(24), picked = 7).map { it.at })
        assertEquals("Jan", ticks(months(24), picked = 12).first { it.at == 12 }.label)
    }

    @Test
    fun `a line has the days of its months that lie in the range`() {
        val books = reply().copy(bookings = listOf(booking("3", "Markt", "2026-12-05"), booking("2", "Markt", "2026-11-20"), booking("1", "Markt", "2026-11-02"))).books()
        assertEquals(listOf(1000L, 1000L), books.valuesOf(ownRange("2026-11-10", "2026-12-24"), books::spentAll))
    }

    @Test
    fun `the running month is still open`() {
        assertEquals(listOf(1, 2), listOf("2026-10", "2026-09").map { lastClosed(months(3, it)) })
        assertEquals(listOf(100L, 500L, 900L), listOf(topOf(listOf(listOf(0, -5))), topOf(listOf(listOf(500), listOf(20))), topOf(listOf(listOf(500)), limit = 900)))
    }
}
