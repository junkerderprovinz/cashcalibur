package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Spot
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.plain
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

private fun message(code: String, values: String) = WIRE.decodeFromString<Message>("""{"code":"$code","tag":"$code:1","values":$values}""")

class MessagesTest {
    @Before
    fun start() {
        settle()
        speak(Language.English)
    }

    private fun said(code: String, values: String) = message(code, values).said()?.run { title to body.plain() }

    @Test
    fun `every message says what happened`() {
        assertEquals("Money is getting tight" to "You'll probably be €12.50 short by 28 December.", said("low", """{"left":-1250,"until":"2026-12-28","currency":"EUR"}"""))
        assertEquals("Limit for Groceries reached" to "You've spent €409.99 of €400.00 this month.", said("limit", """{"category":"Lebensmittel","limit":40000,"spent":40999,"currency":"EUR"}"""))
        assertEquals("Netzwerk Nord has become more expensive" to "You now pay €39.95 instead of €34.95.", said("price", """{"contract":"Netzwerk Nord","amount":3995,"before":3495,"currency":"EUR"}"""))
        assertEquals("Bank access is about to expire" to "The access to Sparbank is valid until 30 December. After that you need to connect the bank again.", said("access", """{"bank":"Sparbank","until":"2026-12-30T08:00:00Z"}"""))
        assertEquals("Cancel Gym?" to "You can still cancel until 31 December.", said("remind", """{"contract":"Gym","by":"2026-12-31"}"""))
        assertEquals("Cancel Gym?" to "You wanted to be reminded of this.", said("remind", """{"contract":"Gym","by":null}"""))
        assertEquals("A warranty expires soon" to "Toaster is under warranty only until 31 December.", said("guarantee", """{"name":"Toaster","until":"2026-12-31"}"""))
        assertEquals("New in the shared pot" to "Pizza: Mara paid €30.00, your share is €15.00.", said("pot", """{"by":"Mara","name":"Pizza","mine":1500,"amount":3000,"currency":"EUR"}"""))
        assertEquals("Your monthly review is here" to "This is how your November went.", said("review", """{"month":"2026-11"}"""))
    }

    @Test
    fun `figures that are covered in the app stay covered`() {
        Now.hide = true
        assertEquals("You now pay €••• instead of €•••.", said("price", """{"contract":"Netzwerk Nord","amount":3995,"before":3495,"currency":"EUR"}""")?.second)
    }

    @Test
    fun `a kind of message only a newer server knows is left out`() {
        assertNull(said("weather", """{"rain":true}"""))
        assertNull(said("price", """{"cost":1}"""))
    }

    @Test
    fun `a message leads to what it is about`() {
        assertEquals(Spot(Page.Category, "Lebensmittel"), message("limit", """{"category":"Lebensmittel"}""").spot)
        assertEquals(Spot(Page.Contracts), message("remind", """{"contract":"Gym"}""").spot)
        assertEquals(Spot(Page.Pot), message("pot", "{}").spot)
        assertEquals(Spot(Page.Review, "2026-11"), message("review", """{"month":"2026-11"}""").spot)
    }
}
