package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.rgb
import kotlin.math.abs
import kotlin.math.roundToInt

/** A colour by its [hue] from 0 to 359 and two shares from 0 to 1, as somebody picks it. */
data class Hsv(val hue: Float, val saturation: Float, val value: Float) {
    val hex: String
        get() {
            val chroma = value * saturation
            val second = chroma * (1 - abs(hue / 60 % 2 - 1))
            val (r, g, b) = when ((hue / 60).toInt() % 6) {
                0 -> Triple(chroma, second, 0f)
                1 -> Triple(second, chroma, 0f)
                2 -> Triple(0f, chroma, second)
                3 -> Triple(0f, second, chroma)
                4 -> Triple(second, 0f, chroma)
                else -> Triple(chroma, 0f, second)
            }
            return listOf(r, g, b).joinToString("", "#") { ((it + value - chroma) * 255).roundToInt().toString(16).padStart(2, '0') }.uppercase()
        }

    companion object {
        fun of(hex: String): Hsv {
            val rgb = hex.rgb()
            val (r, g, b) = listOf(16, 8, 0).map { (rgb shr it and 0xFF) / 255f }
            val high = maxOf(r, g, b)
            val chroma = high - minOf(r, g, b)
            val sector = when {
                chroma == 0f -> 0f
                high == r -> ((g - b) / chroma).mod(6f)
                high == g -> (b - r) / chroma + 2
                else -> (r - g) / chroma + 4
            }
            return Hsv(sector * 60, if (high == 0f) 0f else chroma / high, high)
        }
    }
}
