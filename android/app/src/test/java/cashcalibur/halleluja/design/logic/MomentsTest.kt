package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.speak
import cashcalibur.halleluja.design.words.Language
import java.time.Instant
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Test

class MomentsTest {
    @Test
    fun `a moment names its day and its time in the language of the app`() {
        speak(Language.English)
        assertEquals("21 Oct 2026, 04:05", moment(Instant.parse("2026-10-21T04:05:59Z"), ZoneOffset.UTC))
        speak(Language.German)
        assertEquals("21. Okt. 2026, 04:05", moment(Instant.parse("2026-10-21T04:05:59Z"), ZoneOffset.UTC))
    }
}
