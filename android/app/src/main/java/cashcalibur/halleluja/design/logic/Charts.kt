package cashcalibur.halleluja.design.logic

import kotlin.math.pow

/** One of the streams the income parts into, in dp: how [thick] it is, how [tall] its row, and where it leaves the trunk and reaches the row. */
data class Band(val thick: Float, val tall: Float, val from: Float, val to: Float)

class Bands(val bands: List<Band>, val height: Float, val trunk: Float)

private const val TRUNK = 260f
private const val THIN = 3f

/** Room for a finger and for two lines of words. */
const val BAND_ROW = 52f
private const val GAP = 10f

/** Lays out [sums] as parts of the [whole]. Each is as thick as its share and has a line of at least [row] beside it, and the trunk stands in their middle. */
fun bandsOf(sums: List<Long>, whole: Long, row: Float = BAND_ROW): Bands {
    val thick = sums.map { maxOf(THIN, (it.toDouble() / whole * TRUNK).toFloat()) }
    val tall = thick.map { maxOf(row, it + GAP) }
    val height = tall.sum()
    val trunk = thick.sum()
    var from = (height - trunk) / 2
    var top = 0f
    val bands = thick.zip(tall) { h, room -> Band(h, room, from, top + (room - h) / 2).also { from += h; top += room } }
    return Bands(bands, height, trunk)
}

/** The least a chart takes as its top, or cents would fill it. */
private const val EURO = 100L
private const val STEPS = 3.999

/** How strong a day is coloured, from 0 for nothing to 4 for the [top] one. */
fun dayShade(sum: Long, top: Long): Int = if (sum <= 0) 0 else minOf(4, 1 + ((sum.toDouble() / maxOf(EURO, top)).pow(0.8) * STEPS).toInt())

/** How strong a month is coloured, from 1 for the thriftiest to 4 for the most expensive. */
fun monthShade(sum: Long, low: Long, top: Long): Int = 1 + minOf(3, ((sum - low).toDouble() / maxOf(EURO, top - low) * STEPS).toInt())
