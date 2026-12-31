package cashcalibur.halleluja.design.logic.scene

import cashcalibur.halleluja.design.data.Scene
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

internal val COLOURS = intArrayOf(0x10243F, 0x1D4370, 0x2F6BB0, 0x5D9BE0, 0xF2C65A)
internal val PHONE = Stand(390f, 844f, true, 195f, 227.88f, 140f, 480f)
internal val LANDSCAPE = Stand(844f, 390f, false, 236.32f, 195f, 120f, 480f)

/** Goes through a whole visit to the sign-in: a key, a finger, a wrong password, a keyboard that opens and the way in. */
internal fun visit(scene: Scene, cast: Cast, at: Stand, look: (String) -> Unit) {
    val play = Play(scene, cast, 1.25f)
    fun go(frames: Int, name: String) {
        repeat(frames) { play.pass(1 / 60f) }
        look(name)
    }
    play.now.ground = 0x161616
    play.stand(at)
    go(40, "rise")
    play.strike()
    go(12, "key")
    play.point(at.x + 50, at.y + 80)
    go(40, "finger")
    play.lift()
    play.refuse()
    go(30, "wrong")
    go(60, "calm")
    play.stand(at.copy(y = at.y * 0.6f, r = at.r * 0.6f, wall = at.wall * 0.7f))
    go(20, "moved")
    play.leave()
    go(35, "leaving")
}

private class Still : Cast {
    var lays = 0
    var moves = 0
    override fun lay(m: Moment) {
        lays++
    }

    override fun move(m: Moment) {
        moves++
    }
}

class PlayTest {
    @Test
    fun `the logo stands where the form leaves it room`() {
        fun check(scene: Scene, w: Float, h: Float, left: Float, top: Float, vararg wanted: Float) {
            val at = standOf(scene, w, h, left, top)
            assertEquals(w < 700, at.narrow)
            wanted.zip(listOf(at.x, at.y, at.r, at.wall)) { a, b -> assertEquals("$scene $w $h", a, b, 0.01f) }
        }
        check(Scene.Paper, 390f, 844f, 24f, 560f, 195f, 227.88f, 130.65f, 517.8f)
        check(Scene.Grains, 390f, 844f, 24f, 560f, 195f, 227.88f, 163.8f, 517.8f)
        check(Scene.Glass, 390f, 844f, 24f, 560f, 195f, 227.88f, 144.3f, 517.8f)
        check(Scene.Glass, 360f, 640f, 24f, 110f, 180f, 55f, 50.6f, 78f)
        check(Scene.Paper, 844f, 390f, 496f, 40f, 236.32f, 195f, 113.1f, 485.872f)
        check(Scene.Grains, 844f, 390f, 496f, 40f, 236.32f, 195f, 144.3f, 485.872f)
        check(Scene.Glass, 844f, 390f, 496f, 40f, 236.32f, 195f, 128.7f, 485.872f)
    }

    @Test
    fun `chance, easing and colours give the known numbers`() {
        listOf(0 to 0.819f, 1 to 0.105f, 9 to 0.949f, 300 to 0.708f, 4096 to 0.258f).forEach { (seed, value) -> assertEquals(value, rand(seed), 0.0006f) }
        assertEquals(0.28175f, smooth(1f, 3f, 1.7f), 0.00001f)
        assertEquals(0.657f, easeOut(0.3f), 0.00001f)
        assertEquals(0x4D861E, mixed(0x0AC81E, 0xC80A1F, 0.35f))
        assertEquals(0x80102030.toInt(), 0x102030.withAlpha(0.5f))
    }

    @Test
    fun `without any reach nothing ever moves`() {
        val cast = Still()
        val play = Play(Scene.Paper, cast, 0f)
        play.stand(PHONE)
        play.point(100f, 100f)
        play.strike()
        play.refuse()
        assertTrue(play.resting)
        assertEquals(ARRIVED, play.now.s, 0f)
        assertEquals(LONG_AGO, play.now.bad, 0f)
        assertFalse(play.now.touched)
        play.stand(PHONE.copy(y = 100f))
        assertEquals(100f, play.now.y, 0f)
        assertEquals(2, cast.moves)
    }

    @Test
    fun `an open screen rests after three minutes and wakes with the next touch`() {
        val play = Play(Scene.Grains, Still(), 1f)
        play.stand(PHONE)
        repeat(179 * 60) { play.pass(1 / 60f) }
        assertFalse(play.resting)
        repeat(3 * 60) { play.pass(1 / 60f) }
        assertTrue(play.resting)
        play.point(10f, 10f)
        assertFalse(play.resting)
    }

    @Test
    fun `the logo glides when the form grows and stays put when nothing changes`() {
        val cast = Still()
        val play = Play(Scene.Glass, cast, 1f)
        play.stand(PHONE)
        play.pass(1 / 60f)
        assertEquals(1, cast.lays)
        play.stand(PHONE.copy(y = 120f, r = 80f))
        assertEquals(PHONE.y, play.now.y, 0f)
        repeat(6) { play.pass(1 / 60f) }
        assertTrue(play.now.y in 121f..PHONE.y - 1)
        repeat(120) { play.pass(1 / 60f) }
        assertEquals(120f, play.now.y, 0.4f)
        assertEquals(80f, play.now.r, 0.4f)
    }

    @Test
    fun `a phone that was busy does not make the picture jump`() {
        val play = Play(Scene.Grains, Still(), 1f)
        play.stand(PHONE)
        play.pass(12f)
        assertEquals(0.04f, play.now.s, 0.0001f)
    }

    @Test
    fun `the way in ends once the app stands alone`() {
        for ((scene, seconds) in listOf(Scene.Paper to 1.3f, Scene.Grains to 1.35f, Scene.Glass to 1.55f)) {
            val play = Play(scene, Still(), 1f)
            play.stand(PHONE)
            assertFalse(play.over)
            play.leave()
            repeat((seconds * 100).toInt() - 3) { play.pass(0.01f) }
            assertFalse(play.over)
            repeat(6) { play.pass(0.01f) }
            assertTrue(play.over)
        }
    }
}
