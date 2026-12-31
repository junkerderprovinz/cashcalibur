package cashcalibur.halleluja.design.logic

import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

class WheelsTest {
    private fun within(year: Int, month: Int, day: Int) = dayWithin(year, month, day, "2024-03-10", "2026-12-24")

    @Test
    fun `the 31st falls on the last day of a shorter month`() {
        assertEquals("2025-02-28", within(2025, 2, 31))
        assertEquals("2024-04-30", within(2024, 4, 31))
    }

    @Test
    fun `a day stays within the first and the last one`() {
        assertEquals("2024-03-10", within(2024, 1, 5))
        assertEquals("2026-12-24", within(2026, 12, 31))
        assertEquals("2025-07-09", within(2025, 7, 9))
    }

    @Test
    fun `a day of every year is never the 29th of February`() {
        assertEquals("02-28", yearDay(2, 29))
        assertEquals("12-31", yearDay(12, 31))
    }

    @Test
    fun `the other end of a stretch comes along`() {
        assertEquals("2026-05-01" to "2026-05-01", startAt("2026-05-01", "2026-04-02"))
        assertEquals("2026-03-01" to "2026-04-02", startAt("2026-03-01", "2026-04-02"))
        assertEquals("2026-02-01" to "2026-02-01", endAt("2026-03-01", "2026-02-01"))
        assertEquals("2026-03-01" to "2026-04-02", endAt("2026-03-01", "2026-04-02"))
    }

    @Test
    fun `days are written in plain digits on every phone`() {
        val before = Locale.getDefault()
        Locale.setDefault(Locale.forLanguageTag("ar-EG-u-nu-arab"))
        try {
            assertEquals("2026-02-05", dayIn("2026-02", 5))
        } finally {
            Locale.setDefault(before)
        }
    }

    @Test
    fun `a number of the person's own stops at the most a unit takes`() {
        assertEquals("6w", periodOf(6, Span.Weeks))
        assertEquals("52w", periodOf(99, Span.Weeks))
        assertEquals("1d", periodOf(0, Span.Days))
    }

    @Test
    fun `a period names its unit`() {
        assertEquals(Span.Weeks, spanOf("6w", listOf(Span.Months, Span.Weeks)))
        assertEquals(Span.Months, spanOf("6d", listOf(Span.Months, Span.Weeks)))
    }

    @Test
    fun `a small step moves on by one entry`() {
        assertEquals(1, stepped(0.05f, 0))
        assertEquals(0, stepped(0.95f, 1))
        assertEquals(3, stepped(3f, 2))
        assertEquals(2, stepped(2f, 2))
    }
}
