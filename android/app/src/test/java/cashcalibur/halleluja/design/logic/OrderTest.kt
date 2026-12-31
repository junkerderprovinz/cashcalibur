package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class OrderTest {
    private val pages = listOf("a", "b", "c")

    @Test
    fun `an order holds while it names every page once`() {
        assertEquals(listOf("c", "a", "b"), pages.inOrder(listOf("c", "a", "b")) { it })
        for (old in listOf(emptyList(), listOf("c", "a"), listOf("c", "a", "a"), listOf("c", "a", "x"))) assertEquals(pages, pages.inOrder(old) { it })
    }

    @Test
    fun `a page moves up and down`() {
        assertEquals(listOf("c", "a", "b"), pages.moved(2, 0))
        assertEquals(listOf("b", "c", "a"), pages.moved(0, 2))
    }
}
