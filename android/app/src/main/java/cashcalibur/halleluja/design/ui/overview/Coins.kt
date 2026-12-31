package cashcalibur.halleluja.design.ui.overview

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimType
import kotlin.math.ceil
import kotlin.math.min

/** The metal of a coin from its light to its shade, and the ink of its sign. */
internal enum class Metal(val light: Color, val body: Color, val edge: Color, val ink: Color) {
    Gold(Color(0xFFFFE9A3), Color(0xFFF6BE3B), Color(0xFFC98712), Color(0xFFA66A08)),
    Silver(Color(0xFFF3F4F5), Color(0xFFC3C8CD), Color(0xFF8D949B), Color(0xFF6C737A)),
    ;

    fun face(size: Size) = Brush.linearGradient(0f to light, 0.45f to body, 1f to edge, start = Offset.Zero, end = Offset(size.width, size.height))
}

/** The coin that rolls along the road, on the small shadow it throws. */
internal fun DrawScope.drawCoin() {
    val radius = size.minDimension / 2
    drawCircle(Brush.radialGradient(0.7f to Color.Black.copy(alpha = 0.3f), 1f to Color.Transparent, center = center + Offset(0f, 6.dp.toPx()), radius = radius * 1.25f), radius * 1.25f, center + Offset(0f, 6.dp.toPx()))
    drawCircle(Metal.Gold.ink, radius, center + Offset(0f, 3.dp.toPx()))
    drawCircle(Metal.Gold.face(size), radius)
    drawCircle(Metal.Gold.body, radius * 0.66f)
    drawCircle(Metal.Gold.edge, radius * 0.69f, style = Stroke(radius * 0.06f))
}

/** A coin of the jar with its [sign], drawn once and then only copied. */
internal fun coinFace(metal: Metal, radius: Float, sign: String, density: Density, measurer: TextMeasurer): ImageBitmap {
    val side = ceil(radius * 2 + 2).toInt()
    val image = ImageBitmap(side, side)
    CanvasDrawScope().draw(density, LayoutDirection.Ltr, Canvas(image), Size(side.toFloat(), side.toFloat())) {
        drawCircle(metal.edge, radius)
        drawCircle(metal.face(size), radius * 0.92f)
        drawCircle(metal.edge, radius * 0.72f)
        drawCircle(Brush.linearGradient(0f to metal.body, 0.5f to metal.body, 1f to metal.light, start = Offset.Zero, end = Offset(size.width, size.height)), radius * 0.68f)
        val said = measurer.measure(sign, glimType((radius * 0.95f).toSp(), 0f, GlimType.strong, metal.ink))
        scale(min(1f, radius * 1.15f / said.size.width)) { drawText(said, topLeft = center - Offset(said.size.width / 2f, said.size.height / 2f)) }
    }
    return image
}
