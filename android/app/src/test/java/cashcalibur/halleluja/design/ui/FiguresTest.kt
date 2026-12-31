package cashcalibur.halleluja.design.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FiguresTest {
    @Test
    fun `a digit takes the shorter way round`() {
        assertEquals(listOf(8, 9, 0, 1), runOf(8, 1, 0).digits)
        val down = runOf(1, 8, 0)
        assertEquals(listOf(1, 0, 9, 8) to true, down.digits to down.down)
        assertEquals(listOf(4), runOf(4, 4, 0).digits)
    }

    @Test
    fun `a new figure makes a whole turn, further places a longer one`() {
        assertEquals(7 to 5, runOf(null, 5, 0).digits.let { it.size to it.last() })
        assertEquals(11 to 5, runOf(null, 5, 2).digits.let { it.size to it.last() })
    }

    @Test
    fun `a curve leaves air around its values and stands on zero where it has steps`() {
        val (low, top) = endsOf(listOf(100, 200), zero = false)
        assertTrue(low < 100 && low > 0 && top > 200)
        assertEquals(0.0, endsOf(listOf(100, 200), zero = true).first, 0.0)
        assertTrue(endsOf(listOf(-100, 200), zero = false).first < -100)
    }

    @Test
    fun `a field for an amount takes nothing else`() {
        assertEquals("-1.250,50", euroInput("\u22121.250,50 €"))
        assertEquals("12", euroInput("1-2"))
        assertEquals("1.250,50", amountOnly("-1.250,50 €"))
    }
}
