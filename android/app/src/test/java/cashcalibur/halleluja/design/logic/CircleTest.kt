package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.SALARY
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlin.math.PI
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class CircleTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun books(categories: Int, balance: Long = 50_000) = reply().copy(
        accounts = listOf(account(balance = balance)),
        categories = List(categories) { Category(name = "K$it") } + EARNED,
        bookings = List(categories) { booking("$it", "Laden $it", amount = -1000L * (it + 1), category = "K$it") } + booking("99", "Kiosk", amount = -500),
        upcoming = listOf(Expected("2026-12-26", "2026-12-26", "Strom", -8000, account = "1"), SALARY),
    ).books()

    @Test
    fun `the circle holds what is free, what goes off soon and what was spent`() {
        val arcs = books(2).arcs
        assertEquals(listOf(42_000L, 8000L, 2000L, 1000L, 500L), arcs.map { it.sum })
        assertEquals(listOf(Leads.Free, Leads.Free, Leads.Category, Leads.Category, Leads.Category), arcs.map { it.leads })
        assertTrue(arcs.first().isFree)
    }

    @Test
    fun `the smallest categories share one part`() {
        val arcs = books(9).arcs
        assertEquals(10, arcs.size)
        assertEquals(Leads.Month, arcs.last().leads)
        assertEquals(1000L + 2000 + 500, arcs.last().sum)
    }

    @Test
    fun `nothing is free in a circle of a month that is short of money`() = assertTrue(books(2, balance = 5000).arcs.none { it.isFree })

    @Test
    fun `the parts fill the circle`() {
        val sectors = sectorsOf(listOf(50, 30, 20))
        assertEquals(listOf(0f, 0.5f, 0.8f), sectors.map { it.start })
        assertEquals(1f, sectors.last().start + sectors.last().length, 0.001f)
    }

    @Test
    fun `pictures of small parts keep their distance`() {
        val angles = anglesOf(sectorsOf(listOf(9000, 10, 10, 10, 900)))
        assertTrue(angles.zipWithNext { a, b -> b - a }.all { it > 0.36f })
        assertTrue(angles.first() + 2 * PI.toFloat() - angles.last() > 0.36f)
        assertEquals(PI.toFloat(), anglesOf(sectorsOf(listOf(5))).single(), 0.001f)
    }

    @Test
    fun `a finger finds the part it points at`() {
        val sectors = sectorsOf(listOf(25, 25, 50))
        assertEquals(listOf(0, 1, 2), listOf(sectorAt(sectors, 5f, -5f), sectorAt(sectors, 5f, 5f), sectorAt(sectors, -5f, 0f)))
    }
}
