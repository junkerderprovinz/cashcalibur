package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Expense
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.data.Portion
import cashcalibur.halleluja.design.data.Pot
import cashcalibur.halleluja.design.data.Settlement
import cashcalibur.halleluja.design.data.Transfer
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private val THREE = listOf("1", "2", "3")

class PotTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private fun books(pot: Pot? = Pot(), bookings: List<Booking> = emptyList()) = Books(
        reply().copy(
            people = listOf(Person("3", "Kim"), Person("1", "Alex"), Person("2", "Mara"), Person("4", "Jo", joined = false)),
            accounts = listOf(account("1"), account("2").copy(holder = "2")),
            bookings = bookings,
            pot = pot,
        ),
    )

    private fun owing(vararg transfers: Transfer) = books(Pot(transfers = transfers.toList()))

    @Test
    fun `an even split adds up and gives the odd cents to the same people every time`() {
        assertEquals(List(5) { 1200L }, evenly(6000, 5, 7))
        assertEquals(listOf(334L, 333L, 333L), evenly(1000, 3, 0))
        assertEquals(listOf(333L, 334L, 333L), evenly(1000, 3, 1))
        assertEquals(listOf(2L, 1L, 2L), evenly(5, 3, 2))
        assertEquals(listOf(1L, 0L, 0L, 1L), evenly(2, 4, 3))
    }

    @Test
    fun `a cent more does not make a split uneven`() {
        assertTrue(isEven(listOf(334, 333, 333)))
        assertTrue(isEven(listOf(1200)))
        assertTrue(isEven(emptyList()))
        assertFalse(isEven(listOf(335, 333)))
    }

    @Test
    fun `whoever has no amount of their own bears an even part of what is left`() {
        assertEquals(Shares(mapOf("1" to 3000, "2" to 3000, "3" to 3000), 0), shareOut(9000, THREE, emptyList(), 0))
        assertEquals(Shares(mapOf("1" to 5000, "2" to 2000, "3" to 2000), 0), shareOut(9000, THREE, listOf("1" to 5000), 0))
        assertEquals(Shares(mapOf("1" to 500, "2" to 0, "3" to 500), 0), shareOut(1000, THREE, listOf("2" to 0), 0))
    }

    @Test
    fun `once everybody has an amount the one typed first makes up the rest`() {
        assertEquals(Shares(mapOf("1" to 3000, "2" to 7000), 0), shareOut(10_000, listOf("1", "2"), listOf("1" to 4000, "2" to 7000), 0))
        assertEquals(Shares(mapOf("1" to 5000, "2" to 3000, "3" to 1000), 0), shareOut(9000, THREE, listOf("3" to 1000, "1" to 5000, "2" to 3000), 0))
    }

    @Test
    fun `a split says how much of it is too much or missing`() {
        assertEquals(Shares(mapOf("1" to 12_050, "2" to 0), -2050), shareOut(10_000, listOf("1", "2"), listOf("1" to 12_050), 0))
        assertEquals(Shares(mapOf("2" to 4000), 6000), shareOut(10_000, listOf("2"), listOf("2" to 4000), 0))
        assertEquals(Shares(emptyMap(), 10_000), shareOut(10_000, emptyList(), emptyList(), 0))
    }

    @Test
    fun `an amount of somebody who is left out does not count`() =
        assertEquals(Shares(mapOf("1" to 5000, "2" to 5000), 0), shareOut(10_000, listOf("1", "2"), listOf("3" to 4000), 0))

    @Test
    fun `an even split goes out as names alone and any other one with its amounts`() {
        assertEquals(listOf(mapOf("person" to "1"), mapOf("person" to "2")), portionsOf(mapOf("1" to 501, "2" to 500)))
        assertEquals(listOf(mapOf("person" to "1", "amount" to 700L), mapOf("person" to "3", "amount" to 300L)), portionsOf(mapOf("1" to 700, "2" to 0, "3" to 300)))
    }

    @Test
    fun `the odd cents go around among those who are here in the order they came`() =
        assertEquals(THREE, books().bearers.map { it.id })

    @Test
    fun `one line says how somebody stands`() {
        assertEquals("Alles ausgeglichen", books().potLine)
        val due = owing(Transfer("2", "1", 2000), Transfer("3", "1", 1600))
        assertEquals("Du bekommst 36,00 €", due.potLine.plain())
        assertEquals("von Mara und Kim", due.withWhom)
        val owes = owing(Transfer("1", "3", 1200))
        assertEquals("Du schuldest 12,00 €", owes.potLine.plain())
        assertEquals("an Kim", owes.withWhom)
    }

    @Test
    fun `what others owe each other leaves somebody even`() {
        val books = owing(Transfer("2", "3", 500))
        assertEquals(0L, books.owed)
        assertEquals("Alles ausgeglichen", books.potLine)
    }

    @Test
    fun `transfers are named from the side of the reader`() {
        assertEquals(listOf("Mara gibt dir", "Du gibst Mara", "Kim gibt Mara"), listOf("2" to "1", "1" to "2", "3" to "2").map { (from, to) -> books().giveLine(Transfer(from, to, 1)) })
        assertEquals(listOf("Mara hat dir gegeben", "Du hast Mara gegeben"), listOf("2" to "1", "1" to "2").map { (from, to) -> books().givenLine(Transfer(from, to, 1)) })
    }

    @Test
    fun `the own transfers come first`() {
        val theirs = Transfer("2", "3", 500)
        val mine = Transfer("3", "1", 700)
        assertEquals(listOf(mine, theirs), owing(theirs, mine).orderedTransfers)
    }

    private fun came(id: String, name: String, amount: Long, day: String = "2026-12-20") = booking(id, name, day, amount)

    @Test
    fun `money is offered that fits by its amount or by its sender`() {
        val books = books(
            bookings = listOf(
                came("9", "Mara Lindner", 2000), came("8", "Lohnbüro", 3600, "2026-12-19"), came("7", "Mara Lindner", 3600, "2026-12-18"), came("6", "Lohnbüro", 1200, "2026-12-17"),
                came("5", "Mara Lindner", 4000, "2026-12-16"), came("4", "Mara Lindner", 3600, "2026-09-01"), came("3", "Mara Lindner", -3600, "2026-12-15"),
            ),
        )
        assertEquals(listOf("7", "8", "9"), books.arrived(Transfer("2", "1", 3600)).map { it.id })
        assertEquals(emptyList<Booking>(), books.arrived(Transfer("1", "2", 3600)))
    }

    @Test
    fun `money that has another meaning already is not offered`() {
        val fit = came("1", "Mara", 3600)
        val others = listOf(
            fit.copy(route = listOf("1", "2")), fit.copy(refundOf = "9"), fit.copy(sub = "Gehalt"), fit.copy(account = "2"), fit.copy(fix = true), fit.copy(id = "6"), fit.copy(aside = true),
        )
        val pot = Pot(settlements = listOf(Settlement("1", "2", "1", 3600, "2026-12-20", booking = "6")))
        for (b in others) assertEquals("$b", emptyList<Booking>(), books(pot, listOf(b)).arrived(Transfer("2", "1", 3600)))
    }

    private fun paid(id: String, day: String, amount: Long) = Expense(id, day, "Markt", amount, "1", mine = 100)

    @Test
    fun `common expenses lie under their months with what they come to`() {
        val months = books(Pot(expenses = listOf(paid("3", "2026-12-20", 1010), paid("2", "2026-12-02", 2020), paid("1", "2026-11-30", 500)))).potMonths
        assertEquals(listOf("2026-12" to 3030L, "2026-11" to 500L), months.map { it.month to it.sum })
        assertEquals(listOf(listOf("3", "2"), listOf("1")), months.map { month -> month.expenses.map { it.id } })
    }

    @Test
    fun `an expense says how it is shared`() {
        assertEquals("Aus", books().sharedLine(null))
        assertEquals("3 Personen, je 3,33 €", books().sharedLine(listOf(Portion("1", 334), Portion("2", 333), Portion("3", 333))).plain())
        assertEquals("2 Personen, du trägst 7,00 €", books().sharedLine(listOf(Portion("1", 700), Portion("2", 300))).plain())
        assertEquals("2 Personen, du trägst nichts", books().sharedLine(listOf(Portion("2", 700), Portion("3", 300))))
    }

    @Test
    fun `only what somebody has paid from their own account can be shared`() {
        val spent = booking("5", "Markt")
        assertTrue(books().isShareable(spent))
        assertFalse(books(pot = null).isShareable(spent))
        for (b in listOf(spent.copy(amount = 1000), spent.copy(account = "2"), spent.copy(fix = true), spent.copy(route = listOf("1", null)))) assertFalse("$b", books().isShareable(b))
    }

    @Test
    fun `an expense that was paid back stays open to change while it is shared`() {
        val spent = booking("5", "Markt")
        val back = booking("6", "Markt", amount = 1000).copy(refundOf = "5")
        assertFalse(books(bookings = listOf(back, spent)).isShareable(spent))
        val shared = Pot(expenses = listOf(paid("1", spent.day, 0).copy(booking = "5", with = listOf(Portion("1", 0), Portion("2", 0)))))
        assertTrue(books(shared, listOf(back, spent)).isShareable(spent))
    }

    @Test
    fun `a contract can be shared while it still takes debits from an own account`() {
        val contract = Contract("7", "Strom", 8000, next = "2027-01-03")
        assertTrue(books().isShareable(contract))
        assertTrue(books().isShareable(contract.copy(account = "1")))
        assertFalse(books().isShareable(contract.copy(account = "2")))
        assertFalse(books().isShareable(contract.copy(next = null)))
        assertFalse(books(pot = null).isShareable(contract))
    }
}
