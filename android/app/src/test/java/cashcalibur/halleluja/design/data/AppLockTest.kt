package cashcalibur.halleluja.design.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AppLockTest {
    private val lock = AppLock()

    private fun enter(now: Long, enabled: Boolean = true, secure: Boolean = true) = lock.entered(enabled, secure, now).let { lock.locked }

    @Test
    fun `a cold start is locked`() = assertTrue(enter(0))

    @Test
    fun `less than a minute away leaves it open`() {
        enter(0)
        lock.unlocked()
        lock.left(1000)
        assertFalse(enter(61_000))
        lock.left(62_000)
        assertTrue(enter(122_001))
    }

    @Test
    fun `a glance away does not open what was locked`() {
        enter(0)
        lock.left(1000)
        assertTrue(enter(2000))
    }

    @Test
    fun `nothing is locked where it is off or the phone cannot ask`() {
        assertFalse(enter(0, enabled = false))
        assertFalse(AppLock().apply { entered(enabled = true, secure = false, now = 0) }.locked)
    }

    @Test
    fun `switching it on does not lock at once`() {
        enter(0, enabled = false)
        assertFalse(enter(1000))
    }

    @Test
    fun `a stranger's finger is counted and opens nothing`() {
        enter(0)
        lock.refused()
        lock.refused()
        assertEquals(2, lock.refusals)
        assertTrue(lock.locked)
    }
}
