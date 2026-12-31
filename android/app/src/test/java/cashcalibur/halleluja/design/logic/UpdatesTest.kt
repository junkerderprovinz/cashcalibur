package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.ServerVersion
import org.junit.Assert.assertEquals
import org.junit.Test

class UpdatesTest {
    private val known = ServerVersion("1.0.0", newest = "1.0.0", checkedAt = "2026-12-24T12:00:00Z")

    @Test
    fun `a server is up to date only after it has looked`() {
        assertEquals(Freshness.Unchecked, freshnessOf(null, checking = false, failed = false))
        assertEquals(Freshness.Unchecked, freshnessOf(known.copy(newest = null), checking = false, failed = false))
        assertEquals(Freshness.Current, freshnessOf(known, checking = false, failed = false))
        assertEquals(Freshness.Behind, freshnessOf(known.copy(newest = "1.0.1"), checking = false, failed = false))
    }

    @Test
    fun `a look under way or in vain hides what was known`() {
        assertEquals(Freshness.Checking, freshnessOf(known, checking = true, failed = true))
        assertEquals(Freshness.Failed, freshnessOf(known, checking = false, failed = true))
    }
}
