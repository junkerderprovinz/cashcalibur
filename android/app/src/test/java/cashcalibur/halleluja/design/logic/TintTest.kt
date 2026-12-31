package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private fun luma(rgb: Int) = 0.21 * (rgb shr 16 and 0xFF) + 0.72 * (rgb shr 8 and 0xFF) + 0.07 * (rgb and 0xFF)

class TintTest {
    @Test
    fun `a light gold stays lighter than a deep one in every colour`() {
        for (accent in listOf(0x339AF0, 0x40C057, 0xFA5252, 0x9775FA, 0x22B8CF)) assertTrue(luma(tint(0xFFE9A8, accent)) > luma(tint(0xB8860B, accent)))
    }

    @Test
    fun `a blue accent makes gold blue`() {
        val blue = tint(0xE6BC59, 0x339AF0)
        assertTrue((blue and 0xFF) > (blue shr 16 and 0xFF))
    }

    @Test
    fun `a grey accent makes gold grey`() {
        val grey = tint(0xE6BC59, 0x888888)
        val channels = listOf(16, 8, 0).map { grey shr it and 0xFF }
        assertEquals(0.0, (channels.max() - channels.min()).toDouble(), 2.0)
    }
}
