package cashcalibur.halleluja.design.logic

import kotlin.math.sqrt

/** Hears how one phone moves and tells at which reading it was shaken: moved hard to and fro. */
class Shake {
    private var way: FloatArray? = null
    private var last: Long? = null
    private var turns = emptyList<Long>()
    private var done = false

    /** Takes the acceleration in m/s² along the three axes [at] a time in milliseconds. */
    fun moved(x: Float, y: Float, z: Float, at: Long): Boolean {
        if (sqrt(x * x + y * y + z * z) < HARD) return false
        if (last.let { it == null || at - it > WITHIN }) {
            way = null
            turns = emptyList()
            done = false
        }
        last = at
        if (way.let { it != null && it[0] * x + it[1] * y + it[2] * z < 0 }) turns = turns.filter { at - it < WITHIN } + at
        way = floatArrayOf(x, y, z)
        if (done || turns.size < TURNS) return false
        done = true
        return true
    }

    private companion object {
        /** Walking and laying the phone down stay below it. */
        const val HARD = 13f
        const val TURNS = 3

        /** The turns have to come within this time, and a new shake needs as long a rest before it. */
        const val WITHIN = 800L
    }
}
