package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Rule
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class EnteringTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private val food = Place("Lebensmittel")
    private val bread = Entered("1", amount = "3,50", name = " Bäcker ", place = food)
    private val books = reply().copy(rules = listOf(Rule("1", "Rewe", category = "Lebensmittel"))).books()

    @Test
    fun `an expense needs an amount, an account and a category, and an income no category`() {
        assertTrue(bread.isReady)
        assertEquals(listOf(false, false, false), listOf(bread.copy(amount = "0"), bread.copy(account = null), bread.copy(place = null)).map { it.isReady })
        assertTrue(bread.copy(out = false, place = null).isReady)
    }

    @Test
    fun `a rule fills in the category until somebody picks one`() {
        val ruled = books.renamed(Entered("1"), "Rewe Markt")
        assertEquals(food to true, ruled.place to ruled.ruled)
        assertEquals(null, books.renamed(ruled, "Zoo").place)
        val own = ruled.placed(Place("Haushalt"))
        assertEquals(own.copy(name = "Rewe"), books.renamed(own, "Rewe"))
        assertFalse(books.renamed(Entered("1", out = false), "Rewe").ruled)
    }

    @Test
    fun `a receipt keeps what it does not show`() {
        assertEquals(bread.copy(amount = "12,30", picked = "2026-12-20"), bread.with(Reading(1230, "2026-12-20")))
        assertEquals(bread.copy(name = "Rewe", place = Place("Haushalt")), bread.with(Reading(0, shop = "Rewe", place = Place("Haushalt"))))
    }

    @Test
    fun `a sentence can also be about money that came in`() {
        val e = Entered("1").with(Dictated("Flohmarkt", 2500, account = "1", day = "2026-12-23"))
        assertEquals(Entered("1", out = false, amount = "25,00", name = "Flohmarkt", picked = "2026-12-23"), e)
    }

    @Test
    fun `a single booking goes out as one command`() {
        assertEquals(listOf(Json.parseToJsonElement("""{"do":"addBooking","name":"Bäcker","amount":-350,"category":"Lebensmittel","account":"1","day":"2026-12-24"}""")), bread.commands())
        val income = Json.parseToJsonElement("""{"do":"addBooking","name":"Einnahme","amount":350,"category":"Einkommen","account":"1","day":"2026-12-24"}""")
        assertEquals(listOf(income), bread.copy(name = "", out = false, place = null, every = 1).commands())
    }

    @Test
    fun `one that comes again opens its contract first`() {
        val (contract, booking) = bread.copy(name = "Miete", every = 3).commands()
        assertEquals(
            Json.parseToJsonElement("""{"do":"putContract","was":null,"contract":{"name":"Miete","amount":350,"day":24,"category":"Lebensmittel","sub":null,"from":"2026-12","every":3,"notice":"","remind":false}}"""),
            contract,
        )
        assertEquals("\"Miete\"", booking["contract"].toString())
    }
}
