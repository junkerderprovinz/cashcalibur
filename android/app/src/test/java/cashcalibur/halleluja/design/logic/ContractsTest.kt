package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Before as Price
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class ContractsTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    private val power = Contract("1", "Power", 8400, day = 3, from = "2026-01", next = "2027-01-03", account = "1")
    private val insurance = Contract("2", "Insurance", 60_000, day = 15, from = "2025-03", every = 12, next = "2027-03-15", account = "1")
    private val gone = Contract("3", "Gym", 3000, from = "2025-01", until = "2026-05", account = "1")

    private fun debit(name: String, day: String, category: String? = null) = booking(day.filter(Char::isDigit), name, day, -8400, category).copy(contract = name)
    private fun books(vararg contracts: Contract, bookings: List<Booking> = emptyList(), loans: List<Loan> = emptyList()) =
        reply().copy(contracts = contracts.toList(), bookings = bookings, loans = loans).books()

    @Test
    fun `contracts add up by what they come to in a month`() {
        assertEquals(13_400.0, books(power, insurance, gone).contractsPerMonth, 0.0)
        assertEquals(3333.33, power.copy(amount = 10_000, every = 3).perMonth, 0.01)
    }

    @Test
    fun `the next debit comes first and the contract that ended first comes last`() {
        val stopped = gone.copy(id = "4", name = "Phone", until = null)
        val all = books(gone, insurance, stopped, power, bookings = listOf(debit("Phone", "2026-08-02")))
        assertEquals(listOf("Power", "Insurance", "Phone", "Gym"), all.contractsInOrder.map { it.name })
    }

    @Test
    fun `a contract says when it is debited or how it ended`() {
        val all = books(power, insurance, gone, bookings = listOf(debit("Phone", "2026-08-02")))
        assertEquals(listOf("3 January", "15 March, every year"), listOf(power, insurance).map(all::whenLine))
        assertEquals("15 January 2028, every year", all.whenLine(insurance.copy(next = "2028-01-15")))
        assertEquals("ended in May", all.whenLine(gone))
        assertEquals("ends in December", all.whenLine(gone.copy(until = "2026-12")))
        assertEquals("last debited in August", all.whenLine(gone.copy(name = "Phone", until = null)))
    }

    @Test
    fun `a loan without a debit only knows the month of the next one`() {
        val car = power.copy(name = "Car", account = null)
        assertEquals("January 2027", books(car, loans = listOf(Loan("1", "Car", "auto", 100_000, 0.0, 8400, "2027-01"))).whenLine(car))
    }

    @Test
    fun `a price that went up lately is worth a word`() {
        val dearer = power.copy(before = Price(8000, "2026-10"))
        assertEquals("got more expensive", books(dearer).copyWithHistory().priceLine(dearer))
        assertNull(books().copyWithHistory().priceLine(power))
        assertNull(books().copyWithHistory().priceLine(power.copy(before = Price(9000, "2026-10"))))
        assertEquals("€50 a month", books().priceLine(insurance))
        assertEquals("Has cost €4.00 more since November.", changeLine(dearer))
        assertEquals("Has cost €6.00 less since November.", changeLine(power.copy(before = Price(9000, "2026-10"))))
        assertNull(changeLine(power))
    }

    /** The same with bookings since August, so that there are months to look back on. */
    private fun Books.copyWithHistory() = data.copy(bookings = listOf(booking("9", "Shop", "2026-08-01"))).books()

    @Test
    fun `a contract takes the old price until it changes and nothing outside its time`() {
        val c = power.copy(from = "2026-03", until = "2026-11", before = Price(8000, "2026-06"))
        assertEquals(listOf(0L, 8000, 8000, 8400, 8400, 0), listOf("2026-02", "2026-03", "2026-06", "2026-07", "2026-11", "2026-12").map(c::paidIn))
    }

    @Test
    fun `the window says what a contract costs in all`() {
        assertEquals("a month, €1,008 a year", costLine(power))
        assertEquals("a year, which makes €50.00 a month", costLine(insurance))
        assertEquals("every quarter since January", spottedLine(power.copy(every = 3)))
    }

    @Test
    fun `the rhythm says whether it follows the debits`() {
        fun said(c: Contract, vararg days: String) = books(c, bookings = days.map { debit(c.name, it) }).rhythmLine(c)
        assertTrue(said(power, "2026-12-03").startsWith("After the second debit"))
        assertTrue(said(power, "2026-12-03", "2026-11-03").startsWith("Worked out from your debits."))
        assertEquals("Changed by you. Going by the debits it's every quarter.", said(power, "2026-12-03", "2026-09-03"))
    }

    @Test
    fun `whoever begins to save in the middle of a year has less ready the first time`() {
        assertEquals("That adds up to €200.00 by the next debit, and to the full €600.00 every time after that. In return you have €50.00 less to spend every month.", reserveLine(insurance).plain())
        assertTrue(reserveLine(insurance.copy(saved = 45_000)).startsWith("That way the money is ready when the €600.00 is debited."))
        assertEquals("No more debits are coming, so nothing more is set aside.", reserveLine(gone))
    }

    @Test
    fun `a contract goes where it was debited last`() {
        val all = books(power, bookings = listOf(debit("Power", "2026-12-03", "Wohnen")))
        assertEquals(Place("Wohnen"), all.placeFor(power.copy(category = "Freizeit")))
        assertEquals(Place("Freizeit"), all.placeFor(power.copy(id = null, category = "Freizeit")))
    }

    @Test
    fun `the beginning is guessed from the first debit`() {
        assertEquals("2026-01-03", books(power).firstDebit(power))
        assertEquals("2025-12-30", books(power, bookings = listOf(debit("Power", "2026-02-03"), debit("Power", "2025-12-30"))).firstDebit(power))
    }

    @Test
    fun `the terms say when somebody could get out today`() {
        fun said(notice: String) = termsLine(power.copy(notice = notice, until = "2026-12"))
        assertEquals("You can cancel at any time, there's no notice period.", said("Jederzeit"))
        assertEquals("If you cancel today, the contract ends on 24 January 2027.", said("1 Monat, jederzeit"))
        assertEquals("You can cancel until 30 November 2027, and the contract then ends on 31 December 2027.", said("1 Monat zum Jahresende"))
    }

    @Test
    fun `the cancellation says by when it has to be there`() {
        val yearly = power.copy(notice = "1 Monat zum 31. Januar")
        assertEquals("Your cancellation has to reach Power by 31 December 2026. The contract then ends on 31 January 2027.", cancelLine(yearly))
        assertTrue(isUrgent(yearly))
        assertFalse(isUrgent(power.copy(notice = "1 Monat zum Jahresende")))
        assertEquals("You can cancel at any time. If you send it today, the contract ends around 24 January 2027.", cancelLine(power.copy(notice = "1 Monat, jederzeit")))
        assertEquals("You can cancel at any time, there's no notice period.", cancelLine(power.copy(notice = "Jederzeit")))
        assertEquals("The notice period isn't noted here. It's best to look in your contract.", cancelLine(power))
        assertEquals("The contract ended in May.", cancelLine(gone))
        assertEquals("The contract ends in February 2027.", cancelLine(gone.copy(until = "2027-02")))
    }

    @Test
    fun `a reminder says when it comes and what it is about`() {
        val asked = power.copy(remind = true, remindFrom = "2026-12-24")
        assertEquals("You'll get a notification on your phone on 24 March 2027.", reminderLine(asked))
        assertEquals("You'll get a notification on your phone on 30 October 2027. You can cancel until 30 November 2027.", reminderLine(asked.copy(notice = "1 Monat zum Jahresende")))
        assertEquals("You can cancel at any time.", reminderLine(asked.copy(notice = "Jederzeit")).substringAfter(". "))
        assertEquals("The reminder was due on 1 December 2026.", reminderLine(asked.copy(remindFrom = "2026-11-01", remindIn = "1m")))
    }
}
