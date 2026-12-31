package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class FlickerTest {
    @Test
    fun `a code gets its lengths and both check digits`() = assertEquals("0D85012045201998041234567855", flickerCode("0248A0120452019980812345678"))

    @Test
    fun `letters are sent as their codes`() = assertEquals("088201123442414282", flickerCode("0128401123402AB"))

    @Test
    fun `something else is no code`() {
        for (text in listOf("", "Bitte bestätigen", "0248A01204520199808123", "0048080", "005zz123")) assertNull(text, flickerCode(text))
    }

    @Test
    fun `the clock blinks while the bits stand still`() {
        val all = frames("0D")
        assertEquals(12, all.size)
        assertEquals(listOf(List(5) { true }, listOf(false, true, true, true, true)), all.take(2))
        assertEquals(listOf(listOf(true, true, false, true, true), listOf(false, true, false, true, true)), all.subList(8, 10))
    }
}
