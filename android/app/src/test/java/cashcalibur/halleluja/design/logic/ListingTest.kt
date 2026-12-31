package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Held
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

private val DAYS = listOf("2027-01-02", "2026-12-30", "2026-12-24", "2026-12-01", "2026-11-30", "2026-10-01", "2026-09-30", "2026-07-01", "2026-06-30", "2026-01-01", "2025-12-31", "2025-03-05")

class ListingTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private val books = reply().copy(accounts = listOf(account()), categories = listOf(Category(name = "Essen")), bookings = DAYS.mapIndexed { i, day -> booking("$i", "Markt", day, category = if (i % 2 == 1) "Essen" else null) }).books()

    private fun days(f: Filter) = books.listed(Listing(f)).map { it.day }

    @Test
    fun `without a choice the list shows everything, planned bookings as well`() {
        assertEquals(Stretch.All, stretchOf(Filter.NONE))
        assertEquals(DAYS, days(Filter.NONE))
    }

    @Test
    fun `the last months count the running one, with what is planned in it`() {
        val shown = listOf(Stretch.Month, Stretch.Three, Stretch.Six, Stretch.Year).map { days(books.stretched(Filter.NONE, it)) }
        assertEquals(listOf(4, 6, 8, 10).map { DAYS.subList(1, it) }, shown)
    }

    @Test
    fun `one choice takes the place of the other and leaves the rest of the filter alone`() {
        var f = Filter(category = "Essen")
        for (s in listOf(Stretch.Month, Stretch.Three, Stretch.Six, Stretch.Year, Stretch.Own, Stretch.All)) {
            f = books.stretched(f, s)
            assertEquals(s to "Essen", stretchOf(f) to f.category)
        }
    }

    @Test
    fun `a stretch of one's own starts with the days that are shown`() {
        assertEquals(Range(Reach.Own, "2026-10-01", "2026-12-31"), books.stretched(books.stretched(Filter.NONE, Stretch.Three), Stretch.Own).range)
        assertEquals(Filter(range = Range(Reach.Own, "2026-07-01", "2026-07-31")), books.stretched(Filter(month = "2026-07"), Stretch.Own))
        assertEquals(Range(Reach.Own, "2026-12-01", "2026-12-31"), books.stretched(Filter.NONE, Stretch.Own).range)
    }

    @Test
    fun `a single month keeps the one that is shown and starts with the running one`() {
        assertEquals("2026-07", books.stretched(Filter(month = "2026-07"), Stretch.One).month)
        assertEquals(Filter(month = "2026-12"), books.stretched(books.stretched(Filter.NONE, Stretch.Year), Stretch.One))
        assertEquals(Stretch.One, stretchOf(Filter(month = "2026-07")))
    }

    @Test
    fun `days from the evaluation count as a stretch of one's own where the list has no name for them`() =
        assertEquals(listOf(Stretch.Six, Stretch.Own), listOf(Reach.Six, Reach.Twelve).map { stretchOf(Filter(range = books.last(it))) })

    @Test
    fun `the wheels reach to the end of the year of the last planned booking`() =
        assertEquals(listOf("2027-12-31", "2026-12-31"), listOf(books, reply().books()).map { it.latest })

    @Test
    fun `every part of a filter can be taken away by its name`() {
        val f = Filter("Freizeit & Reisen", "Kino", range = thisYear(), guarantee = true, tax = true)
        assertEquals(listOf("Freizeit & Reisen", "Kino", "Dieses Jahr", "Mit Garantie", "Für die Steuer"), f.marks.map { it.first })
        assertEquals(f.copy(category = null, sub = null), f.marks[0].second)
        assertEquals(f.copy(tax = false), f.marks.last().second)
    }

    @Test
    fun `a month adds up what was spent, or what the category in the filter moved`() {
        val books = reply().copy(categories = listOf(Category(name = "Essen"), Category(name = "Umbuchung", kind = Kind.Move), Category(name = "Einkommen", kind = Kind.In))).books()
        val list = listOf(booking("1", "Markt", category = "Essen"), booking("2", "Gehalt", amount = 5000, category = "Einkommen"))
        assertEquals("10,00 €", books.sumSaid(Filter.NONE, list).plain())
        assertEquals("+50,00 €", books.sumSaid(Filter("Einkommen"), list.drop(1)).plain())
        val move = listOf(-2000L, 2000L).map { booking("$it", "Sparen", amount = it, category = "Umbuchung") }
        assertEquals("-20,00 €", books.sumSaid(Filter("Umbuchung"), move).plain().replace('\u2212', '-'))
    }

    @Test
    fun `an empty list says why`() {
        val shelved = account("2").copy(archived = true)
        fun said(list: Listing, vararg accounts: Account) = reply().copy(accounts = accounts.toList()).books().nothingSaid(list)
        assertEquals("Deine Buchungen liegen im Archiv.", said(Listing(), shelved))
        assertEquals("Tipp oben ein Konto an.", said(Listing(off = setOf("1")), account()))
        assertEquals("Nichts gefunden zu „Kino“.", said(Listing(find = " Kino "), account()))
        assertEquals("Zu diesem Filter passt keine Buchung.", said(Listing(Filter(tax = true)), account()))
        assertEquals("Hier gibt es noch keine Buchungen.", said(Listing(), account()))
    }

    @Test
    fun `accounts with coins have nothing to switch, and archived ones come with the archive`() {
        val books = reply().copy(accounts = listOf(account(), account("2").copy(archived = true), account("3").copy(coins = listOf(Held("BTC", 1.0))))).books()
        assertEquals(listOf(listOf("1"), listOf("1", "2")), listOf(false, true).map { on -> books.choice(Listing(archive = on)).map { it.id } })
    }
}
