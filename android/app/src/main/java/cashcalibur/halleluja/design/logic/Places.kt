package cashcalibur.halleluja.design.logic

/** The places in a column of parts with these [heights] and a [gap] between them, while one of them is dragged. */
class Places(private val heights: List<Float>, private val gap: Float) {
    private fun topOf(i: Int) = heights.take(i).sum() + gap * i
    private fun middleOf(i: Int) = topOf(i) + heights[i] / 2

    /** Where the part at [from] would land after it was dragged by [offset]. It takes a place once it covers half of what lies there. */
    fun landing(from: Int, offset: Float): Int {
        val top = topOf(from) + offset
        val bottom = top + heights[from]
        return if (offset > 0) heights.indices.last { it == from || it > from && middleOf(it) < bottom } else heights.indices.first { it == from || it < from && middleOf(it) > top }
    }

    /** How far the part at [i] makes room while the one at [from] is on its way [to] another place. */
    fun room(i: Int, from: Int, to: Int): Float = when (i) {
        in from + 1..to -> -heights[from] - gap
        in to..<from -> heights[from] + gap
        else -> 0f
    }

    /** How far the part at [from] has gone once it lies at [to]. */
    fun way(from: Int, to: Int): Float =
        if (to > from) (from + 1..to).fold(0f) { way, i -> way + heights[i] + gap } else (to..<from).fold(0f) { way, i -> way - heights[i] - gap }
}
