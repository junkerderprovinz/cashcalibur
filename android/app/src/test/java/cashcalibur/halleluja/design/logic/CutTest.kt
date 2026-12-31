package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class CutTest {
    @Test
    fun `a photo is cut to the square in its middle`() {
        assertEquals(Cut(683, 512, 85, 0), middleOf(4000, 3000, 512))
        assertEquals(Cut(512, 683, 0, 85), middleOf(3000, 4000, 512))
    }

    @Test
    fun `a small photo grows to the size of the others`() = assertEquals(Cut(512, 512, 0, 0), middleOf(300, 300, 512))
}
