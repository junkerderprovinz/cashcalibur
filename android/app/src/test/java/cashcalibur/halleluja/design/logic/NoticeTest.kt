package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import java.io.File
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

class NoticeTest {
    @Before
    fun german() {
        settle("2026-12-22")
        speak(Language.German)
    }

    private fun contract(notice: String, remindIn: String? = null, remindFrom: String? = null) =
        Contract(name = "Strom", amount = 8400, day = 31, from = "2025-01", notice = notice, remindIn = remindIn, remindFrom = remindFrom)

    private val yearly = contract("1 Monat, jederzeit").copy(start = "2026-03-15", term = 12)

    @Test
    fun `a notice leads to its next chance`() {
        val ways = mapOf(
            "1 Monat zum Jahresende" to WayOut("2027-11-30", "2027-12-31"),
            "Zum Jahresende" to WayOut("2026-12-31", "2026-12-31"),
            "1 Monat zum 15. März" to WayOut("2027-02-15", "2027-03-15"),
            "Zum 15. März" to WayOut("2027-03-15", "2027-03-15"),
            "3 Monate zum 31. Mai" to WayOut("2027-02-28", "2027-05-31"),
            "1 Monat zum 30. Juni" to WayOut("2027-05-31", "2027-06-30"),
            "Jederzeit" to WayOut(null, "2026-12-22", true),
            "Zum Monatsende" to WayOut("2026-12-31", "2026-12-31", true),
            "Bis zum 10. des Vormonats" to WayOut("2027-01-10", "2027-01-31", true),
            "1 Monat, jederzeit" to WayOut(null, "2027-01-22", true),
            "365 Tage zum Jahresende" to WayOut("2026-12-31", "2027-12-31"),
            "1200 Monate zum Monatsende" to WayOut("2026-12-31", "2126-12-31", true),
            "1201 Monate zum Monatsende" to WayOut(),
            "99999 Tage zum Jahresende" to WayOut(),
            "5201 Wochen, jederzeit" to WayOut(),
            "Endet mit der letzten Rate" to null,
            "" to WayOut(),
        )
        assertEquals(ways, ways.mapValues { (notice) -> wayOut(contract(notice)) })
    }

    @Test
    fun `a day that a month does not have falls on its last one, and one that none has is not read`() {
        assertEquals(WayOut("2027-02-14", "2027-02-28"), wayOut(contract("2 Wochen zum 29. Februar")))
        assertEquals(WayOut(), wayOut(contract("2 Wochen zum 45. März")))
        assertEquals(WayOut(), wayOut(contract("99999999999 Tage zum 99999999999. März")))
    }

    @Test
    fun `a period is written down and read again`() {
        val spelled = mapOf(
            Notice("0m", "any") to "Jederzeit", Notice("2m", "any") to "2 Monate, jederzeit", Notice("1m", "month") to "1 Monat zum Monatsende", Notice("0m", "month") to "Zum Monatsende",
            Notice("3m", "year") to "3 Monate zum Jahresende", Notice("1m", "03-15") to "1 Monat zum 15. März", Notice("0m", "12-01") to "Zum 1. Dezember",
            Notice("6w", "year") to "6 Wochen zum Jahresende", Notice("1w", "any") to "1 Woche, jederzeit", Notice("14d", "03-15") to "14 Tage zum 15. März", Notice("1d", "month") to "1 Tag zum Monatsende",
        )
        assertEquals(spelled, spelled.mapValues { (notice) -> spellNotice(notice) })
        assertEquals(spelled.keys.toList(), spelled.values.map(::readNotice))
    }

    @Test
    fun `a notice of another kind is left to the person`() =
        assertEquals(List(3) { null }, listOf("Bis zum 10. des Vormonats", "", "1201 Monate zum Monatsende").map(::readNotice))

    @Serializable
    private data class Case(
        @SerialName("case") val name: String,
        val today: String,
        val notice: String,
        val start: String? = null,
        val term: Int? = null,
        val by: String? = null,
        val end: String? = null,
    )

    @Test
    fun `the server and the app agree on every notice`() {
        val cases = Json.decodeFromString<List<Case>>(File("../../server/src/notice-cases.json").readText())
        val found = cases.map { c ->
            settle(c.today)
            val way = wayOut(contract(c.notice).copy(start = c.start, term = c.term))
            c.copy(by = way?.by?.takeIf { !way.often }, end = way?.end)
        }
        assertEquals(cases, found)
    }

    @Test
    fun `a contract cancelled to the end of its minimum term keeps that end`() {
        settle("2027-02-20")
        assertEquals(WayOut("2027-02-14", "2027-03-14"), wayOut(yearly.copy(until = "2027-03")))
        assertEquals("2027-03", lastMonth(yearly))
        assertNull(wayOut(yearly.copy(notice = "Endet mit der letzten Rate")))
    }

    @Test
    fun `the notice is for the time after a minimum term that still runs`() {
        assertEquals("1 Monat, danach jederzeit", noticeOf(yearly))
        val said = listOf("Zum Jahresende", "3 Monate zum 15. März", "").map { noticeOf(yearly.copy(notice = it)) }
        assertEquals(listOf("Danach zum Jahresende", "3 Monate, danach zum 15. März", ""), said)
        assertEquals("1 Monat, jederzeit", noticeOf(yearly.copy(start = "2024-03-15")))
    }

    @Test
    fun `a reminder for the end of the minimum term is over with its last day to cancel`() {
        val asked = yearly.copy(remindIn = "1m", remindFrom = "2026-05-01")
        assertEquals(Reminder("2027-02-14", listOf("7", "14", "1m", "2m"), "1m", "2027-01-14", false), reminderOf(asked))
        settle("2027-02-15")
        assertEquals(Reminder(null, listOf("1m", "3m", "6m", "12m"), "1m", "2027-01-14", true), reminderOf(asked))
        assertEquals("2027-03-15" to false, reminderOf(asked.copy(remindFrom = "2027-02-15")).run { day to sent })
    }

    @Test
    fun `a notice without a deadline ends as many months on`() {
        val ends = listOf(Triple("2026-12-25", "12 Monate", "2027-12-25"), Triple("2027-07-01", "6 Monate", "2028-01-01"), Triple("2027-01-31", "1 Monat", "2027-02-28"))
        for ((today, period, end) in ends) {
            settle(today)
            assertEquals(WayOut(null, end, true), wayOut(contract("$period, jederzeit")))
        }
    }

    @Test
    fun `the last month of a contract follows from its notice period alone`() =
        assertEquals(listOf(null, null, "2026-12", "2027-12"), listOf("", "Siehe Vertrag", "Jederzeit", "3 Monate zum Jahresende").map { lastMonth(contract(it)) })

    private fun dayAndSent(notice: String, remindIn: String, from: String) = reminderOf(contract(notice, remindIn, from)).run { day to sent }

    @Test
    fun `a reminder has gone out once its day is over`() {
        assertEquals("2026-12-10" to true, dayAndSent("1 Monat zum 10. Februar", "1m", "2026-11-01"))
        assertEquals("2026-12-10" to false, dayAndSent("1 Monat zum 10. Februar", "1m", "2026-12-22"))
        assertEquals("2026-12-22" to false, dayAndSent("Jederzeit", "3m", "2026-09-22"))
        assertEquals("2026-04-01" to true, dayAndSent("Jederzeit", "3m", "2026-01-01"))
    }

    private fun atAndDay(notice: String, remindIn: String) = reminderOf(contract(notice, remindIn, "2026-12-01")).run { at to day }

    @Test
    fun `a reminder comes after a time of the person's own`() {
        assertEquals("-3w" to "2026-12-20", atAndDay("1 Monat zum 10. Februar", "-3w"))
        assertEquals("+5m" to "2027-05-01", atAndDay("Jederzeit", "+5m"))
    }

    @Test
    fun `a time that was picked for a deadline does not count once there is none`() {
        assertEquals("3m" to "2027-03-01", atAndDay("Jederzeit", "-3w"))
        assertEquals("3m" to "2027-03-01", atAndDay("Jederzeit", "2m"))
        assertEquals("1m" to "2026-12-10", atAndDay("1 Monat zum 10. Februar", "+5m"))
    }

    @Test
    fun `only chances that come once a year are deadlines, the closest first`() {
        val contracts = listOf("Zum 15. März", "1 Monat, jederzeit", "Zum Jahresende", "").map { contract(it) } + contract("Zum Jahresende").copy(until = "2026-12")
        assertEquals(listOf("2026-12-31", "2027-03-15"), reply().copy(contracts = contracts).books().deadlines.map { it.by })
    }

    @Test
    fun `a debit that is late is expected tomorrow`() =
        assertEquals(listOf("2026-12-31", "2026-12-23", null), listOf("2026-12-31", "2026-12-16", null).map { contract("").copy(next = it).nextDebit })

    @Test
    fun `a debit can come after any number of months`() {
        assertEquals("Alle 4 Monate" to "alle 4 Monate", rhythmFor(4).run { label to per })
        assertEquals("Alle 3 Jahre" to "alle 3 Jahre", rhythmFor(36).run { label to per })
        assertEquals("Jeden Monat", contract("").rhythm.label)
    }

    @Test
    fun `a stored notice reads in English`() {
        speak(Language.English)
        val said = mapOf(
            "3 Monate zum Jahresende" to "3 months to the end of the year", "6 Wochen zum 15. März" to "6 weeks to 15 March", "1 Tag zum Monatsende" to "1 day to the end of the month",
            "1 Monat, jederzeit" to "1 month, at any time", "Jederzeit" to "At any time", "Zum 1. Dezember" to "To 1 December",
        )
        assertEquals(said, said.mapValues { (stored) -> sayNotice(stored) })
        val others = listOf("", "Siehe Vertrag", "Bis zum 10. des Vormonats", "3 Monate zum Jahresende, nur per Brief")
        assertEquals(others, others.map(::sayNotice))
    }

    @Test
    fun `a picked notice is stored in German also in English`() {
        speak(Language.English)
        assertEquals("6 Wochen zum 15. März" to "6 weeks", spellNotice(Notice("6w", "03-15")) to spellPeriod("6w"))
    }

    @Test
    fun `the notice after a minimum term is in English too`() {
        speak(Language.English)
        assertEquals("3 months, then to 15 March", noticeOf(yearly.copy(notice = "3 Monate zum 15. März")))
        assertEquals("Then to the end of the year", noticeOf(yearly.copy(notice = "Zum Jahresende")))
        assertEquals("1 month, at any time", noticeOf(contract("1 Monat, jederzeit")))
    }
}
