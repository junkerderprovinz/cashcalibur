package cashcalibur.halleluja.design.logic.scene

import cashcalibur.halleluja.design.data.Scene
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.min

/** A screen left open moves for this long after the last touch, then stands still until the next. */
private const val REST = 180f

/** By then every picture has left the screen. */
private const val GONE = 1.8f

/** The longest step, so that nothing jumps after the phone was busy. */
private const val STEP = 0.04f

/** What moves in a picture. */
interface Cast {
    /** Called whenever the logo's place has changed. */
    fun lay(m: Moment)

    /** Brings everything to where it belongs at [m]. */
    fun move(m: Moment)
}

/** Runs the picture [scene]: keeps its clock, follows the form and takes what somebody does. */
class Play(val scene: Scene, private val cast: Cast, reach: Float) {
    val now = Moment().apply {
        this.reach = reach
        if (still) s = ARRIVED
    }
    private var goal: Stand? = null
    private var quiet = 0f

    /** Whether nothing moves until something happens. */
    val resting get() = now.still || quiet >= REST || now.away >= GONE

    /** Whether the app stands alone. */
    val over get() = now.away >= when (scene) {
        Scene.Paper -> 1.3f
        Scene.Glass -> 1.55f
        else -> 1.35f
    }

    /** Sets the colours of the page the picture stands on. */
    fun light(dark: Boolean, ground: Int) {
        now.dark = dark
        now.ground = ground
        if (now.still) cast.move(now)
    }

    /** Sends the picture to [to]. On a screen of the same size it glides there. */
    fun stand(to: Stand) {
        goal = to
        quiet = 0f
        if (now.still || to.w != now.w || to.h != now.h) {
            now.w = to.w
            now.h = to.h
            now.narrow = to.narrow
            now.wall = to.wall
            put(to.x, to.y, to.r)
            now.dt = 0f
            cast.move(now)
        }
    }

    private fun put(x: Float, y: Float, r: Float) {
        now.x = x
        now.y = y
        now.r = r
        cast.lay(now)
    }

    fun point(x: Float, y: Float) {
        if (now.still) return
        now.touched = true
        now.touchX = x
        now.touchY = y
        quiet = 0f
    }

    fun lift() {
        now.touched = false
        quiet = 0f
    }

    /** Sends a small wave through the picture. */
    fun strike() {
        if (now.still) return
        now.struck = 0f
        quiet = 0f
    }

    fun refuse() {
        if (now.still) return
        now.bad = 0f
        quiet = 0f
    }

    /** Opens the way into the app. */
    fun leave() {
        now.touched = false
        now.away = Float.MIN_VALUE
        quiet = 0f
    }

    /** Lets [seconds] go by. */
    fun pass(seconds: Float) {
        val dt = seconds.coerceIn(0f, STEP)
        now.dt = dt
        quiet += dt
        now.s += dt
        now.struck = min(LONG_AGO, now.struck + dt)
        now.bad = min(LONG_AGO, now.bad + dt)
        if (now.away > 0f) now.away += dt
        follow()
        cast.move(now)
    }

    private fun follow() {
        val to = goal ?: return
        val go = 1 - exp(-now.dt * 7)
        now.wall += (to.wall - now.wall) * go
        if (maxOf(abs(to.x - now.x), abs(to.y - now.y), abs(to.r - now.r)) > 0.3f) {
            put(now.x + (to.x - now.x) * go, now.y + (to.y - now.y) * go, now.r + (to.r - now.r) * go)
        }
    }
}
