package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class PlacesTest {
    private val places = Places(listOf(100f, 200f, 60f), gap = 10f)

    @Test
    fun `a part lands where it covers half of what lies there`() {
        assertEquals(listOf(0, 0, 1, 1, 2), listOf(0f, 105f, 115f, 235f, 260f).map { places.landing(0, it) })
        assertEquals(listOf(2, 1, 0), listOf(-90f, -120f, -290f).map { places.landing(2, it) })
    }

    @Test
    fun `the others make room for it`() {
        assertEquals(listOf(0f, -110f, -110f), List(3) { places.room(it, from = 0, to = 2) })
        assertEquals(listOf(0f, 70f, 0f), List(3) { places.room(it, from = 2, to = 1) })
    }

    @Test
    fun `it goes as far as those it passes are high`() {
        assertEquals(listOf(280f, 210f, 0f), listOf(2, 1, 0).map { places.way(0, it) })
        assertEquals(-320f, places.way(2, 0))
    }
}
