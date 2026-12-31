package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class BankTimesTest {
    private val bank = Bank("Hafenbank", via = "enable")
    private val now: Instant = LocalDateTime.of(2026, 5, 20, 15, 0).atZone(ZoneId.systemDefault()).toInstant()
    private fun before(minutes: Long) = fetched(bank.copy(synced = now.minus(minutes, ChronoUnit.MINUTES).toString()), now.toEpochMilli())

    @Before
    fun settle() {
        speak(Language.German)
        Now.today = "2026-05-20"
    }

    @Test
    fun `an access is only mentioned in its last week`() {
        val said = listOf(null, "2026-05-28", "2026-05-27", "2026-05-21", "2026-05-20", "2026-05-19").map { soon(bank.copy(until = it)) }
        assertEquals(listOf(null, null, "noch 7 Tage", "noch 1 Tag", "nur noch heute", "abgelaufen"), said)
    }

    @Test
    fun `the last fetch gets vaguer the longer ago it was`() {
        assertEquals("noch nie", fetched(bank, now.toEpochMilli()))
        assertEquals(listOf("gerade eben", "vor 15 Minuten", "heute, 12:00", "gestern, 15:00"), listOf(1L, 15, 180, 24 * 60).map(::before))
        assertEquals("am 15. Mai", before(5 * 24 * 60))
    }

    @Test
    fun `a balance the bank has brought is never said to be typed in`() {
        val there = account().copy(bank = "Hafenbank")
        assertEquals("abgerufen noch nie", balanceFrom(there, bank))
        assertEquals("nicht mehr verbunden", balanceFrom(there, null))
        assertEquals("von dir eingetragen", balanceFrom(account(), null))
    }

    @Test
    fun `a bank is cut off once only the user can help`() {
        assertTrue(bank.copy(trouble = "access_missing").isCut)
        assertFalse(bank.copy(trouble = "service_busy").isCut)
        assertFalse(bank.isCut)
    }

    @Test
    fun `an access that is cut or ends soon can be renewed, a public address cannot`() {
        val ending = bank.copy(until = "2026-05-21")
        assertEquals(listOf(false, true, true, false), listOf(bank, ending, bank.copy(trouble = "pin_wrong"), ending.copy(via = "address")).map(::mayRenew))
    }

    @Test
    fun `a card says first when an access ends, then that there is none`() {
        val said = listOf(null, bank.copy(until = "2026-05-21"), bank.copy(trouble = "pin_wrong"), bank).map(::accessTo)
        assertEquals(listOf("nicht mehr verbunden", "Zugriff noch 1 Tag", "Zugriff fehlt", "noch nie"), said)
    }
}
