package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.Crossing
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

class CrossingsTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private val asked = Crossing("1", "2", bookings = listOf("7", "8"))
    private fun books(name: String = "Mara") = reply().copy(
        people = listOf(Person("1", "Alex"), Person("2", name)),
        accounts = listOf(account("1", "Giro"), account("2", "Haushalt").copy(holder = "2")),
        crossings = listOf(asked, Crossing("1", "3", false, listOf("9"))),
    ).books()

    @Test
    fun `a pair of accounts is asked about once, however many payments there are`() {
        assertEquals(listOf(asked), books().unclear)
        assertEquals("Von Giro an Haushalt", books().between(asked))
        assertEquals("Ist das eine Ausgabe, etwa für die Miete, oder nur eine Umbuchung? Haushalt ist von Mara.", books().question(asked))
        assertEquals("Umbuchung an Haushalt", books().transferTo(asked))
    }

    @Test
    fun `the question goes without a name where the holder has none`() =
        assertEquals("Ist das eine Ausgabe, etwa für die Miete, oder nur eine Umbuchung?", books("").question(asked))

    @Test
    fun `what was said about a payment is found`() {
        assertEquals(false, books().crossingOf(booking("9", "Mara"))?.moves)
        assertNull(books().crossingOf(booking("5", "Mara")))
    }

    @Test
    fun `an answer goes out for the pair and is said again`() {
        assertEquals(Json.parseToJsonElement("""{"do":"crossing","account":"1","other":"2","moves":false}"""), settleCrossing(asked, false))
        assertEquals("Zahlungen an Haushalt sind Umbuchungen, auch die bisherigen.", books().crossingSaid(asked, true))
        assertEquals("Zahlungen an Haushalt zählen als Ausgaben, auch die bisherigen.", books().crossingSaid(asked, false))
    }
}
