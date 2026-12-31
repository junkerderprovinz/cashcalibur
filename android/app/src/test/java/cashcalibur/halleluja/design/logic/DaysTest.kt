package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Period
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class DaysTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    @Test
    fun `the 31st falls on the last day of a shorter month`() {
        assertEquals("2027-02-28", dayIn("2027-02", 31))
        assertEquals("2027-02-28", shift("2026-12-31", "2m", 1))
        assertEquals("2026-11-30", shift("2026-12-31", "1m", -1))
    }

    @Test
    fun `a day moves by days and weeks`() = assertEquals(listOf("2027-01-07", "2026-12-23"), listOf(shift("2026-12-24", "2w", 1), shift("2026-12-24", "1", -1)))

    @Test
    fun `a whole calendar month is that month however it was chosen`() {
        assertEquals("2026-11", ownRange("2026-11-01", "2026-11-30").month)
        assertEquals("2026-12", ownRange("2026-12-01", "2026-12-24").month)
        assertNull(ownRange("2026-11-01", "2026-11-29").month)
    }

    @Test
    fun `more than two months are read month by month`() {
        assertFalse(ownRange("2026-10-05", "2026-12-05").isLong)
        assertTrue(ownRange("2026-10-04", "2026-12-05").isLong)
    }

    @Test
    fun `a range cuts out its part of a month`() = assertEquals(Range(Reach.Own, "2026-12-10", "2026-12-31"), ownRange("2026-12-10", "2027-01-05").within("2026-12"))

    @Test
    fun `the week of the widget begins on Monday`() {
        val week = daysOf(Period("week"))
        assertEquals(listOf("2026-12-21", "2026-12-24", "this week"), listOf(week.from, week.to, week.label))
        assertEquals("this year", daysOf(Period("year")).label)
    }
}
