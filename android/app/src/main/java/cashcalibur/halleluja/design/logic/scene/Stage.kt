package cashcalibur.halleluja.design.logic.scene

import cashcalibur.halleluja.design.data.Scene
import kotlin.math.floor
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/** A key or a refusal that has not come yet counts as this long ago. */
const val LONG_AGO = 99f

/** The clock of a picture that does not move, late enough for everything to have arrived. */
const val ARRIVED = 40f

const val WHITE = 0xFFFFFF
const val BLACK = 0

/** From this width on the form stands beside the logo, on a narrower screen under it. */
private const val WIDE = 700f

/** One moment of a picture behind the sign-in. Lengths are in dp and times in seconds, colours are plain RGB numbers. */
class Moment {
    var w = 0f
    var h = 0f

    /** The middle of the logo's place and its radius. */
    var x = 0f
    var y = 0f
    var r = 80f

    /** Whether the form stands under the logo instead of beside it. */
    var narrow = true

    /** How far the picture may come towards the form, along y where that is [narrow] and along x otherwise. */
    var wall = 0f
    var dark = true
    var ground = BLACK

    /** Since the picture came up. */
    var s = 0f
    var dt = 0f
    var touched = false
    var touchX = 0f
    var touchY = 0f

    /** How far things go from the finger. A picture without any reach does not move at all. */
    var reach = 1f
    val still get() = reach == 0f

    /** Since the last key. */
    var struck = LONG_AGO

    /** Since the last refusal. */
    var bad = LONG_AGO

    /** Since the way into the app opened, 0 before. */
    var away = 0f
}

/** Where a picture stands on a screen of [w] by [h]. */
data class Stand(val w: Float, val h: Float, val narrow: Boolean, val x: Float, val y: Float, val r: Float, val wall: Float)

fun isWide(w: Float): Boolean = w >= WIDE

/** The stand of a picture that stays clear of the name and the form, whose corner is at [left] and [top]. */
fun standOf(scene: Scene, w: Float, h: Float, left: Float, top: Float): Stand {
    val (high, wide, narrow) = when (scene) {
        Scene.Paper -> Triple(0.58f, 0.34f, 0.67f)
        Scene.Glass -> Triple(0.66f, 0.4f, 0.74f)
        else -> Triple(0.74f, 0.44f, 0.84f)
    }
    if (isWide(w)) return Stand(w, h, false, w * 0.28f, h / 2, min(h * high, w * wide) / 2, min(w * 0.665f, left - w * 0.012f))
    return Stand(w, h, true, w / 2, min(h * 0.27f, top / 2), min(w * narrow, top * 0.92f) / 2, min(h * 0.625f, top - h * 0.05f))
}

internal const val TURN = 2 * Math.PI.toFloat()

fun unit(v: Float): Float = v.coerceIn(0f, 1f)

internal fun easeOut(v: Float): Float {
    val left = 1 - unit(v)
    return 1 - left * left * left
}

internal fun smooth(from: Float, to: Float, v: Float): Float {
    val t = unit((v - from) / (to - from))
    return t * t * (3 - 2 * t)
}

/** The same number between 0 and 1 for the same [seed], so a picture looks alike on every visit. */
internal fun rand(seed: Int): Float {
    val v = sin(seed * 127.1 + 311.7) * 43758.5453
    return (v - floor(v)).toFloat()
}

private fun part(a: Int, b: Int, shift: Int, t: Float): Int {
    val from = a shr shift and 0xFF
    return (from + ((b shr shift and 0xFF) - from) * t).roundToInt() shl shift
}

/** The colour [t] of the way from [a] to [b]. */
fun mixed(a: Int, b: Int, t: Float): Int = part(a, b, 16, t) or part(a, b, 8, t) or part(a, b, 0, t)

fun Int.withAlpha(alpha: Float): Int = (this and WHITE) or ((unit(alpha) * 255).roundToInt() shl 24)
