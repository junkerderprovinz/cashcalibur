package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Look
import org.junit.Assert.assertEquals
import org.junit.Test

class HsvTest {
    @Test
    fun `every colour of the palette comes back from the picker as it went in`() {
        for (hex in Look.PALETTE + listOf("#000000", "#FFFFFF", "#7F7F7F", "#0A0B0C")) assertEquals(hex, Hsv.of(hex).hex)
    }

    @Test
    fun `the field and the band lead to the colour under the finger`() {
        assertEquals("#FF0000", Hsv(0f, 1f, 1f).hex)
        assertEquals("#00FF80", Hsv(150f, 1f, 1f).hex)
        assertEquals("#808080", Hsv(200f, 0f, 0.5f).hex)
        assertEquals("#FF0004", Hsv(359f, 1f, 1f).hex)
    }
}
