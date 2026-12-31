package cashcalibur.halleluja.design.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CoinJarTest {
    private fun CoinJar.runFor(seconds: Int) = repeat(seconds * 60) { run(1000 / 60.0) }

    private fun assertInside(jar: CoinJar) {
        assertTrue(jar.coins.all { it.x - jar.radius >= 14.9 && it.x + jar.radius <= 249.1 && it.y + jar.radius <= 235.1 })
    }

    @Test
    fun `a coin stands for one euro while there is little`() = assertEquals(listOf(100L, 100L), listOf(0L, 8000L).map(::coinWorth))

    @Test
    fun `a coin stands for more as the sum grows`() =
        assertEquals(listOf(200L, 2000L, 200_000L, 5_000_000L), listOf(8100L, 113_500L, 8_000_100L, 200_000_000L).map(::coinWorth))

    @Test
    fun `the coins fall in one after the other and come to rest inside the glass`() {
        val jar = CoinJar(gold = 45, silver = 15, pourMs = 1900)
        jar.runFor(seconds = 1)
        assertTrue(jar.coins.size in 30..45)
        jar.runFor(seconds = 14)
        assertEquals(45 to 15, jar.coins.count { !it.silver } to jar.coins.count { it.silver })
        assertInside(jar)
    }

    @Test
    fun `without motion every coin lies still at once`() {
        val jar = CoinJar(gold = 20, silver = 10, pourMs = 0).apply { settle() }
        assertEquals(30, jar.coins.size)
        assertTrue(jar.isCalm)
        assertInside(jar)
    }

    @Test
    fun `an empty glass comes to rest`() {
        val jar = CoinJar(gold = 0, silver = 0, pourMs = 900)
        jar.runFor(seconds = 1)
        assertTrue(jar.isCalm)
    }

    @Test
    fun `a finger pushes the coins aside and keeps the glass awake`() {
        val jar = CoinJar(gold = 1, silver = 0, pourMs = 900).apply { settle() }
        val before = jar.coins.single().x
        jar.finger = Finger(before + 5, jar.coins.single().y)
        jar.wake()
        jar.runFor(seconds = 1)
        assertTrue(jar.coins.single().x < before - 10)
        assertTrue(!jar.isCalm)
    }

    @Test
    fun `coins roll to the side the phone leans to`() {
        val jar = CoinJar(gold = 3, silver = 0, pourMs = 900).apply { settle() }
        val before = jar.coins.sumOf { it.x }
        jar.lean = 0.8
        jar.wake()
        jar.runFor(seconds = 3)
        assertTrue(jar.coins.sumOf { it.x } > before + 60)
        assertInside(jar)
    }
}
