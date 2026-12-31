package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.data.Backup
import cashcalibur.halleluja.design.data.KeptBackups
import cashcalibur.halleluja.design.data.Plan
import cashcalibur.halleluja.design.data.Restored
import cashcalibur.halleluja.design.data.Unguarded
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class BackupsTest {
    private val now = LocalDateTime.parse("2026-12-24T18:00")
    private fun next(everyDays: Int, at: String, latest: String?) = nextBackup(Plan(everyDays = everyDays, at = at), latest?.let(LocalDateTime::parse), now).toString()

    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    @Test
    fun `the next backup follows the last one by the days of the plan`() {
        assertEquals("2026-12-26T03:00", next(3, "03:00", "2026-12-23T03:00"))
        assertEquals("2026-12-24T20:30", next(1, "20:30", "2026-12-23T20:30"))
    }

    @Test
    fun `a backup that is overdue comes at the next chance`() {
        assertEquals("2026-12-25T03:00", next(1, "03:00", "2026-11-01T03:00"))
        assertEquals("2026-12-24T20:30", next(7, "20:30", "2026-11-01T20:30"))
        assertEquals("2026-12-25T03:00", next(7, "03:00", null))
    }

    @Test
    fun `the line tells the last backup and the next one`() {
        val at = Instant.parse("2026-12-24T18:00:00Z")
        fun line(plan: Plan, latest: String?) = backupLine(plan, latest?.let { Backup("a", it, 1) }, at, ZoneOffset.UTC)
        assertEquals("Backed up 3 minutes ago \u00b7 next tomorrow at 03:00", line(Plan(), "2026-12-24T17:57:00Z"))
        assertEquals("No backup yet \u00b7 next today at 20:30", line(Plan(at = "20:30"), null))
        assertEquals("Backed up on 22 December \u00b7 next on 29 Dec at 03:00", line(Plan(everyDays = 7), "2026-12-22T03:00:00Z"))
        assertEquals("No backup yet", line(Plan(on = false), null))
    }

    @Test
    fun `the bar shows what is kept and where the next one goes`() {
        fun bar(stored: Int, keep: Int, on: Boolean = true) = backupSlots(stored, Plan(on = on, keep = keep)).joinToString("") { it.name.take(1) }
        assertEquals("KKNFF", bar(2, 5))
        assertEquals("KKFFF", bar(2, 5, on = false))
        assertEquals("KKK", bar(9, 3))
        assertEquals("K".repeat(15) + "N" + "F".repeat(14), bar(50, 100))
    }

    @Test
    fun `receipts that got lost are named until there are too many`() {
        val books = Books(reply().copy(bookings = List(4) { booking("$it", "Bakery $it") }))
        assertEquals(
            listOf("The receipt for Bakery 1 from 5 December can no longer be read and is missing from the backup."),
            books.backupFailures(KeptBackups(trouble = "folder_unusable", lost = listOf("1"))),
        )
        assertEquals(
            listOf("The server's storage is almost full, and there isn't enough left for this. Deleting still works.", "4 receipts can no longer be read and are missing from the backup."),
            books.backupFailures(KeptBackups(trouble = "disk_full", lost = List(4) { "$it" })),
        )
    }

    @Test
    fun `a restore names those whose second factor stayed behind`() {
        assertEquals("The backup has been restored.", restoredLine(Restored()))
        speak(Language.German)
        assertEquals(
            "Bei dir und Mara ist die Zwei-Faktor-Authentifizierung jetzt aus. Neu einrichten lässt sie sich unter Einstellungen > Sperre.",
            restoredLine(Restored(unguarded = listOf(Unguarded("Lina", true), Unguarded("Mara")))).substringAfter(". "),
        )
    }
}
