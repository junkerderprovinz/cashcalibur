package cashcalibur.halleluja.design.logic

import kotlin.math.min
import kotlin.math.roundToInt

/** A picture scaled to [width] and [height], and the corner of the square that is cut out of it. */
data class Cut(val width: Int, val height: Int, val left: Int, val top: Int)

/** The middle of a picture as a square of [side]. */
fun middleOf(width: Int, height: Int, side: Int): Cut {
    val scale = side.toDouble() / min(width, height)
    val (wide, high) = (width * scale).roundToInt() to (height * scale).roundToInt()
    return Cut(wide, high, (wide - side) / 2, (high - side) / 2)
}
