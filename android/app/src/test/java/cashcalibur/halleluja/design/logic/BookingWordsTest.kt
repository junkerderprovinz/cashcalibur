package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.account
import cashcalibur.halleluja.design.booking
import cashcalibur.halleluja.design.books
import cashcalibur.halleluja.design.data.SplitOf
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.reply
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

class BookingWordsTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    private val cinema = Place("Freizeit", "Kino")

    @Test
    fun `deleting a part says that the whole booking goes`() {
        val part = booking("1", "Werkstatt Peters").copy(split = SplitOf("1", -4600))
        assertEquals(listOf("Alle Teile löschen?", "Werkstatt Peters ist mit allen Teilen gelöscht, zusammen 46,00 €."), listOf(dropAsk(part), dropSaid(part).plain()))
        assertEquals(listOf("Wirklich löschen?", "Kiosk ist gelöscht."), booking("2", "Kiosk").let { listOf(dropAsk(it), dropSaid(it)) })
    }

    @Test
    fun `sorting several bookings only counts those that moved`() {
        assertEquals("1 Buchung zählt jetzt zu Kino.", sortedSaid(1, 1, cinema))
        assertEquals("3 Buchungen zählen jetzt zu Kino. Eine Erstattung bleibt bei ihrem Einkauf.", sortedSaid(3, 4, cinema))
        assertEquals("1 Buchung zählt jetzt zu Kino. 2 Erstattungen bleiben bei ihrem Einkauf.", sortedSaid(1, 3, cinema))
    }

    @Test
    fun `only spending still has to say what it was for`() {
        assertNull(categoryWord(null, true))
        assertEquals(listOf("Freizeit", "Kino", "Einkommen"), listOf(categoryWord(Place("Freizeit"), true), categoryWord(cinema, true), categoryWord(null, false)))
    }

    @Test
    fun `a day close by goes by its word, any other by its date`() =
        assertEquals(listOf("Heute", "Morgen", "9. März 2020"), listOf("2026-12-24", "2026-12-25", "2020-03-09").map(::dayWord))

    @Test
    fun `editing a booking sorts it only where its category has changed`() {
        val own = booking("1", "Kiosk", category = "Freizeit")
        fun sent(place: Place?) = editing(own, "Kiosk am See", 400, "2026-11-03", "1", place)
        val edit = Json.parseToJsonElement("""{"do":"editBooking","id":"1","name":"Kiosk am See","amount":400,"day":"2026-11-03","account":"1"}""")
        assertEquals(listOf(edit), sent(Place("Freizeit")))
        assertEquals(listOf(edit), sent(null))
        assertEquals(listOf(edit, Json.parseToJsonElement("""{"do":"sort","id":"1","place":{"category":"Freizeit","sub":"Kino"},"always":false}""")), sent(cinema))
        assertEquals(Json.parseToJsonElement("""{"do":"sort","id":"1","place":{"category":"Auto"},"always":false}"""), sent(Place("Auto")).last())
    }

    @Test
    fun `sorting a transfer does not claim to have moved earlier ones`() {
        val transfer = booking("1", "Mara Muster").copy(route = listOf("1", "2"))
        val kiosk = booking("3", "Kiosk")
        val books = reply().copy(accounts = listOf(account(), account("2")), bookings = listOf(transfer, transfer.copy(id = "2"), kiosk, kiosk.copy(id = "4"))).books()
        assertEquals("Mara Muster zählt jetzt zu Urlaub.", books.sortSaid(transfer, Place("Urlaub"), true))
        assertEquals("Kiosk zählt jetzt zu Urlaub, auch früher.", books.sortSaid(kiosk, Place("Urlaub"), true))
        assertEquals("Kiosk zählt jetzt zu Urlaub.", books.sortSaid(kiosk, Place("Urlaub"), false))
    }
}
