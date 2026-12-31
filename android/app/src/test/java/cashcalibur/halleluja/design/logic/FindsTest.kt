package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.SALARY
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Before as Earlier
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class FindsTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    private val earlier = listOf(booking("2", "Markt", "2026-11-05", -1000, "Essen"), booking("1", "Markt", "2026-10-01", -1000, "Essen"))
    private fun books(vararg new: Booking, contracts: List<Contract> = emptyList(), old: List<Booking> = earlier) =
        reply().copy(bookings = new.toList() + old, contracts = contracts, categories = listOf(Category(name = "Essen"), Category(name = "Auto"), EARNED)).books()

    @Test
    fun `a contract that costs more than a few months ago stands out`() {
        val power = Contract(id = "7", name = "Strom", amount = 9500, before = Earlier(8000, "2026-10"))
        val find = books(contracts = listOf(power, power.copy(id = "8", name = "Gas", before = Earlier(8000, "2026-08")), power.copy(id = "9", name = "Netz", amount = 7000))).finds(emptyList()).single()
        assertEquals("teurer-Strom", find.id)
        assertEquals("Strom has got more expensive", find.name)
        assertEquals("€15.00 more a month", find.sub.plain())
        assertEquals(Sheet.ContractCard("7"), find.to)
    }

    @Test
    fun `the same sum twice on a day at one shop stands out once`() {
        val finds = books(booking("5", "Markt", amount = -1200), booking("4", "Markt", amount = -1200), booking("3", "Markt", amount = -900)).finds(emptyList())
        assertEquals(listOf("doppelt-4"), finds.map { it.id })
        assertEquals("Markt twice?", finds.single().name)
    }

    @Test
    fun `a larger sum at a new place stands out once there are months to compare with`() {
        val large = booking("5", "Optiker", amount = -4000)
        assertEquals(listOf("neu-5"), books(large, booking("4", "Kiosk", amount = -3999)).finds(emptyList()).map { it.id })
        assertEquals(emptyList<Find>(), books(large, old = emptyList()).finds(emptyList()))
    }

    @Test
    fun `what was put away stays away`() = assertEquals(emptyList<Find>(), books(booking("5", "Optiker", amount = -4000)).finds(listOf("neu-5")))

    @Test
    fun `the headline says how long the money lasts and what cost more than usual`() {
        val base = books(booking("5", "Tankstelle", amount = -5000, category = "Auto"), booking("4", "Markt", amount = -2000, category = "Essen")).data
        assertEquals("I need an account for that first.", base.books().headline())
        val rich = base.copy(accounts = listOf(account(balance = 100_000)), upcoming = listOf(SALARY)).books()
        assertEquals("Your money will last until payday, with about €988 left over. More than usual went on Auto and Essen.", rich.headline().plain())
        val poor = base.copy(accounts = listOf(account(balance = 0)), bookings = earlier + booking("3", "Markt", amount = -1500, category = "Essen")).books()
        assertEquals("It gets tight before the end of the month, you'd be about €4 short.", poor.headline().plain())
    }
}
