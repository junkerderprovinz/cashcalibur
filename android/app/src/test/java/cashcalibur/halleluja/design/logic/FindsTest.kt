package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Look
import io.github.junkerderprovinz.glimstone.GlimShape
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class FindsTest {
    @Test
    fun `five more presses on the chosen corner find the leaf`() {
        val taps = Taps(GlimShape.Square)
        var now = Look().shape
        val found = List(6) { taps.press(GlimShape.Square, now).also { now = GlimShape.Square } }
        assertEquals(listOf(false, false, false, false, false, true), found)
    }

    @Test
    fun `another choice in between starts the count again`() {
        val taps = Taps("wild")
        repeat(4) { assertFalse(taps.press("wild", "wild")) }
        assertFalse(taps.press("off", "wild"))
        assertFalse(taps.press("wild", "off"))
        assertEquals(listOf(false, false, false, false, true), List(5) { taps.press("wild", "wild") })
    }

    @Test
    fun `five quick changes to colourful find the disco`() {
        val flips = Flips()
        assertEquals(listOf(false, false, false, false, true, false), List(6) { flips.turnOn(it * 3000L) })
    }

    @Test
    fun `a pause between them starts the count again`() {
        val flips = Flips()
        repeat(4) { flips.turnOn(it * 100L) }
        assertFalse(flips.turnOn(3301))
    }
}
