package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class ProjectsTest {
    private val trip = Project("1", "Peru", from = "2026-12-01", to = "2026-12-10", words = listOf("Hotel"))

    @Before
    fun start() {
        settle()
        speak(Language.German)
    }

    private fun books(vararg bookings: Booking) = reply().copy(bookings = bookings.toList(), projects = listOf(trip), categories = listOf(Category(name = "Reisen"), EARNED)).books()

    @Test
    fun `a collection costs what was spent in it, less what came back`() {
        val books = books(
            booking("4", "Hotel", amount = -50_000, category = "Reisen").copy(project = "1"), booking("3", "Hotel", amount = 5000, category = "Reisen").copy(project = "1"),
            booking("2", "Gehalt", amount = 200_000, category = INCOME).copy(project = "1"), booking("1", "Kino"),
        )
        assertEquals(45_000L, books.costOf("1"))
        assertEquals(listOf("4", "3", "2"), books.collected("1").map { it.id })
        assertEquals(0L, books.costOf("2"))
    }

    @Test
    fun `its words take in what was paid until its last day, and with deposits also from before the first`() {
        val books = books()
        fun Project.takes(b: Booking) = books.gathers(this, b)
        assertTrue(trip.takes(booking("1", "HOTEL Lima")))
        assertTrue(trip.takes(booking("1", "Booking").copy(purpose = "Hotel in Lima")))
        assertFalse(trip.takes(booking("1", "Kino")))
        assertFalse(trip.takes(booking("1", "Hotel", amount = 1000)))
        assertFalse(trip.takes(booking("1", "Hotel").copy(contract = "Hotel")))
        val deposit = booking("1", "Hotel", "2026-10-01")
        assertEquals(listOf(false, true), listOf(trip, trip.copy(early = true)).map { it.takes(deposit) })
        assertFalse(trip.copy(early = true).takes(booking("1", "Hotel", "2026-12-11")))
    }

    @Test
    fun `it is on from its first day to its last`() {
        assertEquals(listOf(false, true, true, false), listOf("2026-11-30", "2026-12-01", "2026-12-10", "2026-12-11").map { settle(it); trip.isOn })
    }

    @Test
    fun `a new one is sent with nothing where it has no budget and no number`() {
        assertEquals("""{"name":"Peru","art":"","from":"2026-12-01","to":"2026-12-10","budget":null,"words":["Hotel"],"early":false,"id":null}""", trip.copy(id = "").sent.toString())
        assertTrue(""""budget":5000,"words":["Hotel"],"early":false,"id":"1"""" in trip.copy(budget = 5000).sent.toString())
    }

    @Test
    fun `without a search the bookings around its days are offered, and those in it stay`() {
        val books = books(booking("5", "Taxi", "2026-12-14"), booking("4", "Taxi", "2026-12-13"), booking("3", "Miete").copy(contract = "Miete"), booking("2", "Gehalt", amount = 500), booking("1", "Flug", "2026-06-01").copy(project = "1"))
        assertEquals(listOf("4", "1"), books.offeredFor(trip, "").map { it.id })
        assertEquals(listOf("5", "4"), books.offeredFor(trip, " taxi ").map { it.id })
    }
}
