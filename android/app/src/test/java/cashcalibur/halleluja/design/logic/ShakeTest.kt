package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class ShakeTest {
    /** Hands over one reading along the first axis every 20 milliseconds and counts the shakes. */
    private fun count(readings: List<Float>): Int {
        val shake = Shake()
        return readings.withIndex().count { (i, x) -> shake.moved(x, 0f, 0f, 10_000L + i * 20) }
    }

    /** To and fro so many [times], each way for 100 milliseconds. */
    private fun wave(times: Int, strength: Float) = List(times * 5) { if (it / 5 % 2 == 0) strength else -strength }
    private fun still(length: Int) = List(length) { 0f }

    @Test
    fun `a phone moved hard to and fro was shaken once`() = assertEquals(1, count(wave(4, 20f)))

    @Test
    fun `one long shake counts once and the next after a rest counts again`() {
        assertEquals(1, count(wave(9, 20f)))
        assertEquals(2, count(wave(5, 20f) + still(80) + wave(5, 20f)))
    }

    @Test
    fun `walking, a bump and a single swing are no shake`() {
        assertEquals(0, count(wave(30, 8f)))
        assertEquals(0, count(still(5) + 40f + still(20)))
        assertEquals(0, count(wave(1, 25f) + still(60) + wave(1, 25f)))
    }

    @Test
    fun `bumps in the same direction are no shake`() = assertEquals(0, count(List(5) { listOf(25f) + still(5) }.flatten()))
}
