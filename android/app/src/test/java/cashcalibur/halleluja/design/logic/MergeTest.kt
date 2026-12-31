package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Project
import org.junit.Assert.assertEquals
import org.junit.Test

class MergeTest {
    private val opened = Project("1", "Zelt", from = "2026-07-01", to = "2026-07-14", budget = 100_000, words = listOf("a"))

    @Test
    fun `a field left alone keeps what another device has put there`() {
        val now = opened.copy(budget = 200_000, words = listOf("a", "b"), early = true)
        assertEquals(now.copy(name = "Großes Zelt"), onlyChanges(opened, opened.copy(name = "Großes Zelt"), now))
    }

    @Test
    fun `a field changed here wins over the other device`() {
        val now = opened.copy(name = "Hütte", budget = 200_000, words = listOf("b"))
        assertEquals(now.copy(budget = 150_000, words = emptyList()), onlyChanges(opened, opened.copy(budget = 150_000, words = emptyList()), now))
    }

    @Test
    fun `a field emptied here stays empty, and one emptied there too`() {
        assertEquals(null, onlyChanges(opened, opened.copy(budget = null), opened.copy(budget = 200_000)).budget)
        assertEquals(null, onlyChanges(opened, opened, opened.copy(budget = null)).budget)
    }
}
