package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Expected
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.data.Reply
import cashcalibur.halleluja.design.data.TRANSFER
import cashcalibur.halleluja.design.data.Worth
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val SAVE = "Rücklage"

class YearTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private var ids = 1000
    private fun line(day: String, name: String, amount: Long, category: String?, account: String = "1") = booking("${ids--}", name, day, amount, category).copy(account = account)
    private fun year(vararg lines: Booking, more: Reply.() -> Reply = { this }) = reply().copy(
        bookings = lines.toList(),
        accounts = listOf(account(balance = 50_000), account("2", "Tagesgeld").copy(kind = "sparen")),
        categories = listOf(Category(name = "Wohnen"), EARNED, Category(name = SAVE, kind = Kind.Save), Category(name = TRANSFER, kind = Kind.Move)),
    ).more().books().slides(Now.year)

    private fun List<Slide>.big(id: String) = single { it.id == id }.big.plain()

    @Test
    fun `counts what was put aside in the running month, but nothing that is only expected`() {
        val slides = year(line("2026-12-10", "Tagesgeld", -20_000, TRANSFER), line("2026-12-10", "Girokonto", 20_000, TRANSFER, "2"), line("2026-11-07", "Sparplan", -10_000, SAVE)) {
            copy(upcoming = listOf(Expected("2026-12-28", "2026-12-28", "Sparplan", -10_000, SAVE)))
        }
        assertEquals("300 €", slides.big("sparen"))
    }

    @Test
    fun `has the first savings of a new year in January`() {
        settle("2027-01-12")
        assertEquals("150 €", year(line("2027-01-05", "Sparplan", -15_000, SAVE), line("2026-12-10", "Sparplan", -10_000, SAVE)).big("sparen"))
    }

    @Test
    fun `the rent makes nobody a regular`() {
        val rent = arrayOf(line("2026-12-01", "Lindenhof", -80_000, "Wohnen").copy(contract = "Lindenhof"), line("2026-11-03", "Lindenhof", -80_000, "Wohnen").copy(contract = "Lindenhof"))
        assertTrue(year(*rent).none { it.id == "laden" })
        assertEquals("Kiosk", year(line("2026-12-02", "Kiosk", -500, "Wohnen"), line("2026-12-01", "Kiosk", -500, "Wohnen"), *rent).big("laden"))
    }

    @Test
    fun `the wealth is compared with the turn of the year, or with its first known month`() {
        fun grown(vararg worth: Worth) = year { copy(worth = worth.toList()) }.single { it.id == "sparen" }.text.plain()
        assertEquals("Hier beginnt die Aufzeichnung.", grown())
        assertEquals("Dein Vermögen ist seit Januar um 100 € gewachsen.", grown(Worth("2025-12", 40_000), Worth("2026-03", 45_000)))
        assertEquals("Dein Vermögen ist seit März um 50 € geschrumpft.", grown(Worth("2026-03", 55_000)))
    }
}
