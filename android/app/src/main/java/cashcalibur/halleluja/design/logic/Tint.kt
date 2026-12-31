package cashcalibur.halleluja.design.logic

import kotlin.math.atan2
import kotlin.math.cbrt
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

/** A colour by its lightness, its strength and its angle on the wheel. */
private class Oklch(val l: Double, val c: Double, val h: Double)

private fun light(byte: Int): Double = (byte / 255.0).let { if (it <= 0.04045) it / 12.92 else ((it + 0.055) / 1.055).pow(2.4) }

private fun oklch(rgb: Int): Oklch {
    val (r, g, b) = listOf(16, 8, 0).map { light(rgb shr it and 0xFF) }
    val x = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    val y = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    val z = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    val a = 1.9779984951 * x - 2.428592205 * y + 0.4505937099 * z
    val d = 0.0259040371 * x + 0.7827717662 * y - 0.808675766 * z
    return Oklch(0.2104542553 * x + 0.793617785 * y - 0.0040720468 * z, hypot(a, d), atan2(d, a))
}

/** The channels of a colour as light, below 0 or above 1 where a screen cannot show it. */
private fun channels(l: Double, c: Double, h: Double): List<Double> {
    val a = c * cos(h)
    val b = c * sin(h)
    val x = (l + 0.3963377774 * a + 0.2158037573 * b).pow(3)
    val y = (l - 0.1055613458 * a - 0.0638541728 * b).pow(3)
    val z = (l - 0.0894841775 * a - 1.291485548 * b).pow(3)
    return listOf(
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z,
    )
}

private fun byte(v: Double): Int = (255 * (if (v <= 0.0031308) 12.92 * v else 1.055 * v.pow(1 / 2.4) - 0.055).coerceIn(0.0, 1.0)).roundToInt()

/** One of the golds of the logo in the hue of [accent]. The steps in lightness between the golds stay the same. */
fun tint(gold: Int, accent: Int): Int {
    val from = oklch(gold)
    val to = oklch(accent)
    val l = from.l + (to.l - 0.86) * 0.25
    var c = min(from.c * to.c * 6.5, 0.2)
    while (c > 0 && channels(l, c, to.h).any { it !in -0.001..1.001 }) c -= 0.004
    return channels(l, max(0.0, c), to.h).fold(0) { all, v -> all shl 8 or byte(v) }
}
