package cashcalibur.halleluja.design.ui.signin

import android.graphics.Bitmap
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.Paint
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.toPath
import cashcalibur.halleluja.design.logic.scene.withAlpha
import cashcalibur.halleluja.design.ui.LOGO_OUTLINES
import cashcalibur.halleluja.design.ui.LOGO_PARTS
import cashcalibur.halleluja.design.ui.logoColours
import kotlin.math.roundToInt

/** The middle of the ring in the logo. The hilt that sticks out of it does not move it. */
private const val MIDDLE_X = 414f
private const val MIDDLE_Y = 479.65f

/** The logo as the pictures use it: on a square around the middle of its ring, whole or as sheets of paper. */
internal class FramedLogo(accent: String) {
    private val colours = logoColours(accent).map { it.toArgb() }

    private fun draw(size: Int, layer: String?): Bitmap {
        val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val scale = size / (WIDTH * GROW)
        canvas.translate(size / 2f, size / 2f)
        canvas.scale(scale, scale)
        canvas.translate(-MIDDLE_X, -MIDDLE_Y)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        LOGO_PARTS.forEachIndexed { i, part ->
            if (layer != null && part.layer != layer) return@forEachIndexed
            paint.color = colours[i]
            canvas.drawPath(LOGO_OUTLINES[i].toPath().asAndroidPath(), paint)
        }
        return bitmap
    }

    fun whole(size: Int): Bitmap = draw(size, null).apply { setHasMipMap(true) }

    fun cells(n: Int): IntArray = IntArray(n * n).also { draw(n, null).getPixels(it, 0, n, 0, 0, n, n) }

    /** Every sheet of paper with its shadow, for which each is larger than [size] by [ROOM] on every side. */
    fun sheets(size: Int): List<Bitmap> = SHEETS.mapIndexed { n, layer ->
        val flat = draw(size, layer)
        val room = (size * ROOM).roundToInt()
        val out = Bitmap.createBitmap(size + room * 2, size + room * 2, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)
        val unit = size / DRAWN_AT
        val at = IntArray(2)
        fun cast(width: Float, drop: Float, alpha: Float) {
            val shadow = flat.extractAlpha(Paint().apply { maskFilter = blur(width / 2 * unit) }, at)
            canvas.drawBitmap(shadow, room + at[0].toFloat(), room + at[1] + drop * unit, Paint().apply { color = SHADE.withAlpha(alpha) })
        }
        if (n == 0) {
            cast(16f, 6f, 0.2f)
            cast(2f, 2f, 0.24f)
        } else {
            cast(10f + n * 9, 8f + n * 7, 0.32f)
            cast(4f, 3f, 0.36f)
        }
        canvas.drawBitmap(flat, room.toFloat(), room.toFloat(), null)
        out.apply { setHasMipMap(true) }
    }

    companion object {
        private const val WIDTH = 880f

        /** How much larger the square is than the logo. */
        const val GROW = 2 * MIDDLE_Y / WIDTH

        /** The room around a sheet for its shadow, as a share of the sheet. */
        const val ROOM = 0.1f

        /** The size in which the shadows of the sheets are measured. */
        private const val DRAWN_AT = 760f
        private const val SHADE = 0x3A2A0A
        private val SHEETS = listOf("ring", "rays", "stone", "sword")
    }
}

/** A blur with this standard [deviation] in pixels, which Android takes as a radius. */
internal fun blur(deviation: Float) = BlurMaskFilter(((deviation - 0.5f) / 0.57735f).coerceAtLeast(0.01f), BlurMaskFilter.Blur.NORMAL)
