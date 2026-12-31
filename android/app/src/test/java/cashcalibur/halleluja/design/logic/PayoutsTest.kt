package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Pays
import cashcalibur.halleluja.design.data.Position
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

class PayoutsTest {
    @Before
    fun december() = settle("2026-12-05")

    private fun depot(id: String, archived: Boolean = false) = account(id, "Depot $id").copy(kind = "depot", archived = archived)
    private fun share(id: String, account: String, vararg months: Int, pieces: Double = 100.0) = Position(id, account, id, pieces = pieces, price = 10.0, pays = Pays(months.toList(), 0.5))
    private fun payout(position: String, day: String, amount: Long) = booking(day, "Broker", day, amount).copy(position = position)
    private fun books(accounts: List<Account>, positions: List<Position>, vararg payouts: Booking) = reply().copy(accounts = accounts, positions = positions, bookings = payouts.toList()).books()

    private val quarterly = listOf(share("a", "1", 3, 6, 9, 12))

    @Test
    fun `a payout of this month is announced until it is there`() {
        val there = payout("a", "2026-12-20", 5000)
        assertEquals(Payout("2026-12", 5000), books(listOf(depot("1")), quarterly).nextPayout())
        assertEquals("2027-03", books(listOf(depot("1")), quarterly, there).nextPayout()?.month)
        assertEquals("2026-12", books(listOf(depot("1")), quarterly, there, payout("a", "2026-12-21", -5000)).nextPayout()?.month)
    }

    @Test
    fun `a share that pays once a year is announced for the next one after that`() =
        assertEquals("2027-12", books(listOf(depot("1")), listOf(share("a", "1", 12)), payout("a", "2026-12-04", 5000)).nextPayout()?.month)

    @Test
    fun `sold shares and archived depots announce no payout`() {
        val shares = listOf(share("a", "1", 12), share("b", "2", 1, pieces = 0.0), share("c", "2", 2))
        assertEquals(Payout("2027-02", 5000), books(listOf(depot("1", archived = true), depot("2")), shares).nextPayout())
        assertNull(books(listOf(depot("1", archived = true)), shares).nextPayout())
    }

    @Test
    fun `a reversed payout is taken off the year`() {
        val books = books(listOf(depot("1")), quarterly, payout("a", "2026-03-02", 500), payout("a", "2026-03-03", -500), payout("a", "2026-03-04", 400), payout("a", "2025-03-04", 700))
        assertEquals(listOf(400L, 700L, 0L), listOf(books.paidOut(), books.paidOut("2025"), books.paidOut("2026-04")))
        assertEquals(0L, books.paidOut(among = listOf(share("b", "1", 3))))
    }

    @Test
    fun `the card leads to the depot in use that paid the most`() {
        val shares = listOf(share("a", "1", 3), share("b", "2", 3), share("c", "3", 3))
        val payouts = arrayOf(payout("a", "2026-03-02", 50_000), payout("c", "2026-03-03", 12_000))
        assertEquals("3", books(listOf(depot("1", archived = true), depot("2"), depot("3")), shares, *payouts).bestDepot?.id)
        assertEquals("1", books(listOf(depot("1", archived = true)), shares, *payouts).bestDepot?.id)
    }
}
