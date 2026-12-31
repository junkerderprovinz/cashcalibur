package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RoadTest {
    private fun free(left: Long, atPayday: Long, days: Int) =
        Free(from = "Girokonto", balance = left, debits = emptyList(), reserves = emptyList(), owed = 0, aside = 0, left = left, days = days, perDay = 0, atPayday = atPayday)

    @Test
    fun `the road runs from the edge to the day of the salary`() {
        val road = Road.SMALL
        assertEquals(-24f, road.spot(0f).x, 0.01f)
        assertEquals(318f, road.spot(1f).x, 0.01f)
        assertTrue(road.points.all { it.y in 130f..166f })
    }

    @Test
    fun `the way along the road is longer than the straight one`() {
        val road = Road.SMALL
        assertEquals(0f, road.lengthTo(0f), 0f)
        assertTrue(road.lengthTo(1f) > 342f)
        assertTrue(road.lengthTo(0.5f) in road.lengthTo(0.49f)..road.lengthTo(0.51f))
    }

    @Test
    fun `a finger left of today stays on today`() {
        val road = Road.SMALL
        assertEquals(Road.HERE, road.shareAt(0f), 0f)
        assertEquals(1f, road.shareAt(388f), 0f)
        assertEquals(0.5f, road.shareAt(road.spot(0.5f).x), 0.001f)
    }

    @Test
    fun `every day has its place on the road`() {
        assertEquals(List(15) { it }, List(15) { dayAt(shareOf(it, 14), 14) })
        assertEquals(1f, shareOf(20, 14), 0.001f)
    }

    @Test
    fun `what is left shrinks evenly to what remains on payday`() {
        val free = free(left = 100_000, atPayday = 20_000, days = 4)
        assertEquals(listOf(100_000L, 80_000L, 60_000L, 40_000L, 20_000L), List(5) { free.leftIn(it) })
    }
}
