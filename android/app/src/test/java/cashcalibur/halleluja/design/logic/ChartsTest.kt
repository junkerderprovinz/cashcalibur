package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class ChartsTest {
    @Test
    fun `the bands of a flow are as thick as their sums and share the whole trunk`() {
        val flow = bandsOf(listOf(50_000, 30_000, 20_000), 100_000)
        assertEquals(listOf(130f, 78f, 52f), flow.bands.map { it.thick })
        assertEquals(260f, flow.trunk)
        assertEquals(listOf(140f, 88f, 62f), flow.bands.map { it.tall })
        assertEquals(290f, flow.height)
        assertEquals((290f - 260f) / 2, flow.bands[0].from)
        assertEquals(flow.bands[0].from + 130f, flow.bands[1].from)
        assertEquals(140f + (88f - 78f) / 2, flow.bands[1].to)
    }

    @Test
    fun `a tiny band can still be seen and pressed`() {
        val small = bandsOf(listOf(99_999, 1), 100_000).bands[1]
        assertEquals(3f to 52f, small.thick to small.tall)
    }

    @Test
    fun `a day is shaded by how close it comes to the most expensive one`() {
        assertEquals(listOf(0, 1, 2, 4), listOf(0L, 100L, 2500L, 10_000L).map { dayShade(it, 10_000) })
    }

    @Test
    fun `months are shaded between the thriftiest and the most expensive`() {
        assertEquals(listOf(1, 2, 4), listOf(50_000L, 70_000L, 100_000L).map { monthShade(it, 50_000, 100_000) })
        assertEquals(1, monthShade(50_000, 50_000, 50_000))
    }
}
