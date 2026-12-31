package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.data.Rule
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

class RuleEditsTest {
    @Before
    fun english() {
        settle()
        speak(Language.English)
    }

    private val food = Rule("1", "Rewe", listOf("Bäckerei"), "Lebensmittel")
    private val cinema = Rule("2", "Kinopolis", category = "Freizeit", sub = "Kino")
    private val books = reply().copy(
        rules = listOf(food, cinema),
        projects = listOf(Project("1", "Peru", from = "2026-01-01", to = "2026-02-01", words = listOf("Lima")), Project("2", "Umzug", from = "2026-01-01", to = "2026-02-01")),
        bookings = listOf(booking("1", "Bäckerei Huber"), booking("2", "Rewe Markt")),
    ).books()

    @Test
    fun `a search finds a rule by any keyword and by both names of its category`() =
        assertEquals(listOf(listOf(food), listOf(food), listOf(food), listOf(cinema), listOf(food, cinema)), listOf("bäck", "groceries", "Lebensmittel", " KINO", "").map { books.rulesAbout(it) })

    @Test
    fun `only collections with keywords gather bookings`() =
        assertEquals(listOf(listOf("Peru"), listOf("Peru"), emptyList()), listOf("", "lima", "umzug").map { q -> books.gatheringAbout(q).map { it.name } })

    @Test
    fun `a keyword belongs to one rule`() {
        assertEquals("rewe", books.takenWord(listOf("Zoo", "rewe"), "2"))
        assertNull(books.takenWord(listOf("rewe"), "1"))
    }

    @Test
    fun `keywords say what they find`() {
        assertEquals("Fits 1 transaction.", books.hitsSaid(listOf("Bäckerei"), "1"))
        assertEquals("One of them in the name is enough. Fits 2 transactions.", books.hitsSaid(listOf("Bäckerei", "Rewe"), "1"))
        assertEquals("No transaction has a name like that so far.", books.hitsSaid(listOf("Zoohandlung"), null))
    }
}
