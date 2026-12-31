package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.EARNED
import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Before as Earlier
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val FOOD = "Lebensmittel"

class AnswersTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private var ids = 1000
    private fun line(day: String, name: String, amount: Long, category: String? = null) = booking("${ids--}", name, day, amount, category)
    private fun filled(vararg lines: Booking) = reply().copy(accounts = listOf(account(balance = 100_000)), bookings = lines.toList(), categories = listOf(Category(name = FOOD), EARNED))
    private fun books(vararg lines: Booking) = filled(*lines).books()
    private fun told(said: String, books: Books = books()) = books.told(WIRE.decodeFromString(said))

    private val from = """"from":{"bookings":1,"contracts":0,"since":null}"""
    private fun missing(what: String) = told("""{"rows":[],$from,"missing":"$what"}""").text

    @Test
    fun `an answer names where it comes from in the singular and the plural`() {
        assertEquals("Aus 1 Buchung", told("""{"text":"Ja.","rows":[],$from}""").from)
        assertTrue(told("""{"text":"Ja.","rows":[],"from":{"bookings":12,"contracts":1,"since":"2025-11"}}""").from.startsWith("Aus 12 Buchungen und 1 Vertrag seit November"))
    }

    @Test
    fun `an answer tells the months of one category apart by the month`() {
        val rows = listOf("2026-11", "2026-10").joinToString { """{"kind":"month","name":"$FOOD","amount":31200,"category":"$FOOD","month":"$it"}""" }
        assertEquals(listOf("November", "Oktober"), told("""{"text":"","rows":[$rows],$from}""").rows.map { it.name })
    }

    @Test
    fun `an answer asks for what is missing`() {
        assertTrue("Wie viel war es denn" in missing("amount"))
        assertTrue("ein Konto, das du von Hand führst" in missing("account"))
        assertTrue("Den Tag habe ich nicht verstanden." in missing("day"))
    }

    @Test
    fun `an answer says since when a shop's sum counts and leads to all of those months`() {
        val row = told("""{"text":"","rows":[{"kind":"payee","name":"Rewe","amount":31250,"category":"$FOOD","month":"2026-10"}],$from}""").rows.single()
        assertEquals("312,50 € seit Oktober", row.value.plain())
        assertEquals(null to "2026-10", row.month to row.since)
    }

    @Test
    fun `an unnamed entry is called what it is`() {
        fun entry(amount: Int) = told("""{"rows":[],$from,"entry":{"name":null,"amount":$amount,"account":"1","day":"2026-12-24"}}""")
        assertEquals(listOf("Einnahme", "Ausgabe"), listOf(3000, -3000).map { entry(it).entry?.name })
        assertEquals("Heute, auf Girokonto", entry(-3000).from)
    }

    @Test
    fun `the examples name the currency the accounts are in`() {
        Now.currency = "CHF"
        assertTrue("Trag 12 CHF beim Bäcker ein" in questions())
        assertTrue("„Trag 12 CHF beim Bäcker ein“" in missing("amount"))
    }

    @Test
    fun `a dictated sentence becomes an order unless it is one`() {
        assertEquals("Trag Buchhandlung 12 Euro ein", asOrder("Buchhandlung 12 Euro"))
        assertEquals("Trag Schreibwaren 5 Euro ein", asOrder("Schreibwaren 5 Euro"))
        assertEquals("Trag Notebook 5 pounds ein", asOrder("Notebook 5 pounds"))
        for (order in listOf("Trag 5 Euro beim Bäcker ein", "Bitte notiere 5 Euro für Kaffee", "schreib 5 Euro auf", "Add £12 at the bakery", "Please note £5 for coffee")) assertEquals(order, asOrder(order))
    }

    private val usual get() = arrayOf(line("2026-11-05", "Markt", -10_000, FOOD), line("2026-10-05", "Markt", -10_000, FOOD), line("2026-09-01", "Markt", -10_000, FOOD))

    @Test
    fun `a review names the category that lies above the usual`() {
        val books = books(line("2026-12-05", "Markt", -15_000, FOOD), *usual)
        val said = books.review("2026-12")
        assertEquals("Bis heute hast du im Dezember 150 € ausgegeben. Am meisten über dem Üblichen liegt Lebensmittel mit 50 €.", said.text.plain())
        assertEquals(listOf(FOOD), said.rows.map { it.category })
        assertTrue("Mehr als sonst ging für Lebensmittel weg." in books.headline())
    }

    @Test
    fun `a review includes the income of a month that is over`() {
        val said = books(line("2026-11-28", "Gehalt", 294_000, INCOME), *usual).review("2026-11")
        assertEquals("Im November hast du 100 € ausgegeben und 2.940 € eingenommen. Keine Kategorie liegt nennenswert über dem Üblichen.", said.text.plain())
    }

    @Test
    fun `the headline asks for an account while there is none`() = assertEquals("Dafür brauche ich erst ein Konto.", reply().books().headline())

    private fun Books.names() = finds(emptyList()).map { it.name }

    @Test
    fun `finds point at the same payment twice on one day`() {
        assertEquals(listOf("Zweimal Kino?"), books(line("2026-12-06", "Kino", -1200), line("2026-12-05", "Kino", -1200), line("2026-12-05", "Kino", -1200)).names())
    }

    @Test
    fun `finds greet a new place only once a month is over`() {
        val shop = line("2026-12-05", "Möbelhaus", -8000)
        assertEquals(emptyList<String>(), books(shop).names())
        assertEquals(listOf("Zum ersten Mal Möbelhaus"), books(shop, line("2026-11-01", "Markt", -1000)).names())
    }

    @Test
    fun `finds name a contract that has got more expensive within the last months`() {
        fun dearer(until: String) = filled().copy(contracts = listOf(Contract("1", "Strom", 9000, before = Earlier(8000, until)))).books().names()
        assertEquals(listOf("Strom ist teurer geworden"), dearer("2026-09"))
        assertEquals(emptyList<String>(), dearer("2026-08"))
    }

    @Test
    fun `finds stay away once they were closed`() {
        val books = books(booking("2", "Kino", amount = -1200), booking("1", "Kino", amount = -1200))
        assertEquals(emptyList<Find>(), books.finds(listOf("doppelt-1", "doppelt-2")))
    }

    @Test
    fun `finds come a hundred at once`() {
        val many = Array(300) { line("2026-12-20", "Laden $it", -5000) }
        assertEquals(100, books(*many, line("2026-10-02", "Markt", -1000)).names().size)
    }

    @Test
    fun `a question goes out with the four answers before it, without bookings that were entered`() {
        val talk = (1..5).map { Turn("Frage $it", Answer("Antwort $it", from = "")) } + Turn("Trag ein", Answer("So?", from = "", entry = Draft("Markt", -100, account = "1", day = "2026-12-24")))
        assertEquals(
            listOf("Frage 2", "Frage 3", "Frage 4", "Frage 5"),
            asking("Und jetzt?", talk).getValue("before").jsonArray.map { it.jsonObject.getValue("question").jsonPrimitive.content },
        )
        assertEquals("""{"question":"Hallo","before":[]}""", asking("Hallo", emptyList()).toString())
    }
}
