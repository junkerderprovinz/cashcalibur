package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.asset
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Hit
import cashcalibur.halleluja.design.data.Sub
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class CategoryEditsTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private val catalog = Catalog(asset("catalog.json"))
    private val leisure = Category("7", "Freizeit", 5000, art = "kino", hue = JsonPrimitive(2), subs = listOf(Sub("Kino", "kino"), Sub("Sport", tax = true)))

    @Test
    fun `a saved category keeps what another device has changed meanwhile`() {
        val opened = draftOf(leisure)
        val saved = onlyChanges(opened, opened.copy(name = "Spaß", limit = null), draftOf(leisure.copy(limit = 7000, words = "Billard")))
        assertEquals(opened.copy(name = "Spaß", limit = null, words = "Billard"), saved)
        assertEquals("7", saved.id)
    }

    @Test
    fun `a subcategory stays known by its old name`() =
        assertEquals(listOf(SubDraft("Kino", "kino", false, "Kino"), SubDraft("Sport", null, true, "Sport")), draftOf(leisure).subs)

    @Test
    fun `two subcategories cannot share a name`() {
        val parts = partsOf(leisure)
        assertFalse(parts.hasTwins)
        assertTrue((parts + SubPart(9, name = "kino")).hasTwins)
        assertEquals(listOf("Kino", "Sport", "Zoo"), (parts + SubPart(8, name = "  ") + SubPart(9, name = " Zoo ")).filled.map { it.name })
    }

    @Test
    fun `a name is taken by any other category in either language and by those without one`() {
        speak(Language.English)
        val books = reply().copy(categories = listOf(leisure, Category("8", "Lebensmittel"))).books()
        assertEquals(listOf(true, true, false, false), listOf("groceries", "Ohne Kategorie", "Freizeit", " ").map { books.isTaken(it, "7") })
        assertTrue(books.isTaken("Freizeit", null))
    }

    @Test
    fun `the tax return names the subcategories that count`() {
        val parts = partsOf(leisure)
        assertEquals(listOf("Alles", "Nur Sport", "Nichts davon"), listOf(taxSaid(true, parts), taxSaid(false, parts), taxSaid(false, parts.take(1))))
    }

    @Test
    fun `a deleted category says where its bookings went`() {
        assertEquals("Freizeit ist gelöscht.", goneSaid("Freizeit", Gone(0, 0), null, false))
        assertEquals("Freizeit ist gelöscht. 2 Buchungen liegen jetzt ohne Kategorie da.", goneSaid("Freizeit", Gone(2, 2), null, false))
        assertEquals("Freizeit ist gelöscht. 1 Buchung liegt jetzt bei Auto.", goneSaid("Freizeit", Gone(1, 0), Place("Auto"), false))
        assertEquals("Freizeit ist gelöscht, 3 Buchungen neu verteilt.", goneSaid("Freizeit", Gone(3, 0), null, true))
        assertEquals("Freizeit ist gelöscht. 1 Buchung bleibt ohne Kategorie.", goneSaid("Freizeit", Gone(3, 1), null, true))
    }

    @Test
    fun `what fits a category goes back to the server as it came`() {
        val answer = Json.parseToJsonElement("""{"words":["Billard"],"hits":[{"name":"Kinopolis","category":"Freizeit","sub":"Kino","count":3,"from":"Sonstiges"},{"name":"Zoo","category":"Freizeit","count":1}]}""")
        val hits = hitsIn(answer)
        assertEquals(listOf(Hit("Kinopolis", Place("Freizeit", "Kino"), 3, "Sonstiges"), Hit("Zoo", Place("Freizeit"), 1, null)), hits)
        assertEquals(Json.parseToJsonElement("""{"do":"sortIn","hits":[{"name":"Kinopolis","category":"Freizeit","sub":"Kino","count":3,"from":"Sonstiges"},{"name":"Zoo","category":"Freizeit","count":1}]}"""), sortIn(hits))
        assertEquals(listOf("3 Buchungen, bisher Sonstiges, dann Kino", "1 Buchung, bisher ohne Kategorie"), hits.map(::fittingSaid))
    }

    @Test
    fun `a new category takes the next colour and the picture that fits its name`() {
        val form = reply().copy(categories = listOf(leisure)).books().formOf(null)
        val draft = catalog.draftOf(form.copy(name = " Auto ", limit = "80", subs = listOf(SubPart(1, name = "Garten", guessed = true), SubPart(2))))
        assertEquals(CategoryDraft(null, "Auto", 8000, false, catalog.guess("Auto"), JsonPrimitive(1), listOf(SubDraft("Garten", catalog.guess("Garten"), false, null)), null, ""), draft)
    }

    @Test
    fun `a form nobody touched changes nothing`() {
        val books = reply().copy(categories = listOf(leisure)).books()
        val draft = catalog.draftOf(books.formOf(leisure))
        assertEquals(draftOf(leisure), onlyChanges(draft, draft, draftOf(leisure)))
    }

    @Test
    fun `taking a part out of a taxed category leaves the others in`() {
        val all = CategoryForm("Freizeit", null, false, JsonPrimitive(0), "", "", partsOf(leisure), tax = true, was = "Freizeit")
        val without = all.gathering(0, false)
        assertEquals(false to listOf(false, true), without.tax to without.subs.map { it.tax })
        assertEquals(listOf(true, true), without.gathering(0, true).subs.map { it.tax })
    }
}
