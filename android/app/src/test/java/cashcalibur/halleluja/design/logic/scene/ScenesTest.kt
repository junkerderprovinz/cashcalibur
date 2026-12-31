package cashcalibur.halleluja.design.logic.scene

import cashcalibur.halleluja.design.data.Scene
import kotlin.math.hypot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val CELLS = 16

/** A round logo in which every cell has a colour of its own. */
private fun logo(n: Int) = IntArray(n * n) {
    val x = it % n
    val y = it / n
    val solid = (x - 7.5) * (x - 7.5) + (y - 7.5) * (y - 7.5) < 50
    (if (solid) 0xFF shl 24 else 0) or (x * 8 shl 16) or (y * 8 shl 8) or 200
}

private fun grains(narrow: Boolean) = Grains(CELLS / if (narrow) 156f else 164f) { logo(it) }

/** The numbers in these tests come from the scenes of GlimStone 5.5.0, run with the same clock and the same input. */
class ScenesTest {
    private fun near(what: String, wanted: List<Float>, seen: List<Float>, room: Float) = wanted.zip(seen).forEachIndexed { i, (a, b) -> assertEquals("$what, value $i", a, b, room) }

    private fun Grains.at(x: Int, y: Int, loose: Boolean = false): List<Float> {
        val i = (if (loose) settled until count else 0 until settled).first { colour[it] == (x * 8 shl 16 or (y * 8 shl 8) or 200) }
        return listOf(this.x[i], this.y[i], side[i], alpha[i])
    }

    @Test
    fun `the grains gather, scatter and fall`() {
        val cast = grains(true)
        val seen = HashMap<String, List<List<Float>>>()
        visit(Scene.Grains, cast, PHONE) { seen[it] = listOf(cast.at(5, 3), cast.at(12, 10), cast.at(14, 9, loose = true)) }
        assertEquals(168, cast.count)
        assertEquals(156, cast.settled)
        val wanted = mapOf(
            "rise" to listOf(listOf(150.811f, -16.264f, 2.333f, 1f), listOf(166.255f, 43.587f, 2.333f, 1f), listOf(217.928f, 130.639f, 1.041f, 0.216f)),
            "key" to listOf(listOf(180.103f, 162.411f, 2.333f, 1f), listOf(193.456f, 182.569f, 2.333f, 1f), listOf(191.396f, 321.345f, 1.017f, 0.194f)),
            "finger" to listOf(listOf(189.463f, 217.439f, 2.333f, 1f), listOf(201.86f, 230.734f, 2.333f, 1f), listOf(186.186f, 425.444f, 0.937f, 0.12f)),
            "wrong" to listOf(listOf(188.465f, 248.699f, 2.333f, 1f), listOf(200.882f, 341.32f, 2.333f, 1f), listOf(192.604f, 431.178f, 0.877f, 0.064f)),
            "moved" to listOf(listOf(191.075f, 159.959f, 1.491f, 1f), listOf(200.17f, 172.469f, 1.491f, 1f), listOf(199.99f, 167.147f, 1.146f, 0.916f)),
            "leaving" to listOf(listOf(284.902f, 356.304f, 1.403f, 0.796f), listOf(284.248f, 359.023f, 1.403f, 0.968f), listOf(282.879f, 296.997f, 1.037f, 0.668f)),
        )
        for ((name, grains) in wanted) grains.forEachIndexed { i, grain -> near("$name, grain $i", grain, seen.getValue(name)[i], 0.15f) }
    }

    @Test
    fun `beside the form the grains stream and leave sideways`() {
        val cast = grains(false)
        val seen = HashMap<String, List<List<Float>>>()
        visit(Scene.Grains, cast, LANDSCAPE) { seen[it] = listOf(cast.at(5, 3), cast.at(12, 10), cast.at(14, 9, loose = true)) }
        val wanted = mapOf(
            "finger" to listOf(listOf(232.814f, 187.831f, 1.902f, 1f), listOf(242.712f, 197.797f, 1.902f, 1f), listOf(437.125f, 159.09f, 0.764f, 0.12f)),
            "leaving" to listOf(listOf(605.439f, 94.144f, 1.144f, 0.796f), listOf(613.567f, 86.349f, 1.144f, 0.968f), listOf(534.501f, 91.904f, 0.846f, 0.668f)),
        )
        for ((name, grains) in wanted) grains.forEachIndexed { i, grain -> near("$name, grain $i", grain, seen.getValue(name)[i], 0.3f) }
    }

    @Test
    fun `grains without motion stand in the logo at once`() {
        val cast = grains(true)
        Play(Scene.Grains, cast, 0f).stand(PHONE)
        val size = PHONE.r * 2 * CELLS / 156f
        for (i in 0 until cast.settled) assertTrue(hypot(cast.x[i] - PHONE.x, cast.y[i] - PHONE.y) < size * 0.6f)
    }

    private fun PaperCut.points(vararg which: Pair<Int, Int>) = which.flatMap { (sheet, j) ->
        val r = edge[sheet * PaperCut.EDGE + j]
        listOf(middleX[sheet] + PaperCut.COS[j] * r, middleY[sheet] + PaperCut.SIN[j] * r)
    }

    @Test
    fun `the sheets of paper swing after the finger and fly apart`() {
        val cast = PaperCut(COLOURS)
        val seen = HashMap<String, List<Float>>()
        visit(Scene.Paper, cast, PHONE) { seen[it] = cast.points(0 to 25, 3 to 0, 3 to 25, 3 to 70, 8 to 0, 8 to 25, 8 to 70) }
        val wanted = mapOf(
            "rise" to listOf(205.597f, 267.427f, 326.72f, 225.63f, 229.721f, 354.085f, 76.194f, 156.863f, 566.604f, 222.199f, 248.138f, 442.6f, -125.806f, 40.398f),
            "key" to listOf(217.622f, 312.307f, 376.523f, 225.757f, 239.315f, 390.112f, 31.108f, 130.974f, 594.772f, 219.703f, 246.976f, 441.879f, -152.028f, 23.708f),
            "finger" to listOf(233.071f, 369.961f, 437.654f, 236.99f, 227.22f, 427.811f, -48.253f, 107.466f, 674.217f, 198.806f, 263.782f, 406.69f, -174.464f, -22.055f),
            "wrong" to listOf(227.84f, 350.442f, 399.969f, 226.08f, 243.828f, 402.176f, 13.326f, 120.242f, 633.026f, 208.121f, 249.907f, 422.49f, -171.617f, -2.083f),
            "moved" to listOf(217.995f, 231.386f, 336.475f, 146.151f, 229.201f, 275.566f, 67.185f, 72.632f, 461.541f, 138.845f, 232.004f, 309.248f, -41.502f, 7.298f),
            "leaving" to listOf(240.021f, 305.049f, 515.276f, 137.859f, 275.43f, 440.649f, -87.587f, -24.887f, 890.867f, 131.035f, 343.966f, 714.654f, -411.049f, -214.587f),
        )
        for ((name, points) in wanted) near(name, points, seen.getValue(name), 0.15f)
    }

    @Test
    fun `beside the form the paper ends before it`() {
        val cast = PaperCut(COLOURS)
        val seen = HashMap<String, List<Float>>()
        visit(Scene.Paper, cast, LANDSCAPE) { seen[it] = cast.points(3 to 0, 3 to 25, 3 to 70, 8 to 0, 8 to 25, 8 to 70) }
        near("finger", listOf(394.988f, 202.119f, 288.681f, 459.636f, 27.107f, 90.937f, 446.063f, 168.804f, 350.155f, 554.776f, -82.009f, -20.996f), seen.getValue("finger"), 0.15f)
        assertTrue(seen.getValue("calm")[6] < LANDSCAPE.wall)
    }

    @Test
    fun `the outermost sheet is the ground and a refusal reddens it`() {
        val cast = PaperCut(COLOURS)
        val tones = HashMap<String, Int>()
        visit(Scene.Paper, cast, PHONE) { tones[it] = cast.tone[PaperCut.SHEETS - 1] }
        assertEquals(0x161616, tones["finger"])
        assertTrue(tones.getValue("wrong") shr 16 > 0x40)
        assertEquals(0x161616, tones["calm"])
    }

    private fun Glass.pane(i: Int) = listOf(x[i], y[i], turn[i] * 50, scale[i] * 50, alpha[i] * 50)

    private fun sameColour(name: String, wanted: Int, seen: Int) {
        for (shift in listOf(16, 8, 0)) assertEquals("$name ${seen.toString(16)}", (wanted shr shift and 0xFF).toFloat(), (seen shr shift and 0xFF).toFloat(), 1f)
    }

    @Test
    fun `the panes of glass are cut, lit and reddened`() {
        val cast = Glass(COLOURS)
        val seen = HashMap<String, Triple<Int, List<List<Float>>, List<Int>>>()
        val panes = listOf(0, 118, 310)
        visit(Scene.Glass, cast, PHONE) { name -> seen[name] = Triple((0 until cast.count).count { cast.alpha[it] > 0 }, panes.map { cast.pane(it) }, panes.map { cast.colour[it] }) }
        assertEquals(506, cast.count)

        val rise = seen.getValue("rise")
        near("rise 0", listOf(195f, 80.855f, 0f, 50f, 50f), rise.second[0], 0.1f)
        near("rise 118", listOf(431.384f, 101.53f, 0.4f, 49.6f, 49.4f), rise.second[1], 0.1f)
        near("rise 310", listOf(-85.984f, -82.138f, 0.95f, 40.8f, 36.85f), rise.second[2], 0.1f)
        listOf(0xA3722D, 0x1D4471, 0x275892).forEachIndexed { i, c -> sameColour("rise $i", c, rise.third[i]) }
        listOf(0xAA782F, 0x204979, 0x26568E).forEachIndexed { i, c -> sameColour("finger $i", c, seen.getValue("finger").third[i]) }
        listOf(0xA35D2B, 0x3C4067, 0x364E7E).forEachIndexed { i, c -> sameColour("wrong $i", c, seen.getValue("wrong").third[i]) }
    }

    @Test
    fun `the panes follow the form and fly past on the way in`() {
        val cast = Glass(COLOURS)
        val seen = HashMap<String, List<List<Float>>>()
        visit(Scene.Glass, cast, PHONE) { name -> seen[name] = listOf(0, 100, 101, 254).map { cast.pane(it) } }
        near("moved 100", listOf(34.073f, 277.771f, 2f, 36.6f, 32.65f), seen.getValue("moved")[1], 0.4f)
        near("leaving 0", listOf(195f, -35.176f, 63.9f, 27.75f, 20.35f), seen.getValue("leaving")[0], 0.4f)
        near("leaving 101", listOf(-120.289f, 267.625f, -20.45f, 34.7f, 29.6f), seen.getValue("leaving")[2], 0.4f)
        near("leaving 254", listOf(-169.457f, -182.592f, 0.35f, 41.55f, 38.75f), seen.getValue("leaving")[3], 0.4f)
    }

    @Test
    fun `no pane reaches the form`() {
        for (at in listOf(PHONE, LANDSCAPE)) {
            val cast = Glass(COLOURS)
            Play(Scene.Glass, cast, 0f).stand(at)
            for (i in 0 until cast.count) if (cast.alpha[i] > 0) assertTrue((if (at.narrow) cast.y[i] else cast.x[i]) < at.wall)
        }
    }
}
