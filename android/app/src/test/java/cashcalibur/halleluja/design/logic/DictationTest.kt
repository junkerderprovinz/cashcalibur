package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.settle
import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

class DictationTest {
    @Before
    fun german() {
        settle()
        speak(Language.German)
    }

    @Test
    fun `the assistant says what was missing`() {
        fun said(answer: String) = WIRE.decodeFromString<Understood>(answer).excuse
        assertEquals("Gern. Wie viel war es denn, und wo? Zum Beispiel „Trag 12 € beim Bäcker ein“.", said("""{"rows":[],"missing":"amount"}""").replace('\u00a0', ' '))
        assertEquals("Das habe ich nicht verstanden.", said("""{"rows":[],"text":""}"""))
        assertEquals("Ja.", said("""{"rows":[],"text":"Ja."}"""))
    }
}
