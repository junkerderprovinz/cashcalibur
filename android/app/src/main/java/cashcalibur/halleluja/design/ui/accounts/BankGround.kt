package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.LinearGradientShader
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.Shader
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.logic.BankLook
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BankMark
import cashcalibur.halleluja.design.ui.Float
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Picture
import cashcalibur.halleluja.design.ui.colourOf
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimShadow
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.LocalGlimColors
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

/** The colours of a bank as the ground of a card, a little lighter where the light comes from. */
internal fun Modifier.bankGround(look: BankLook, shape: Shape, shadows: List<GlimShadow>): Modifier {
    val ground = colourOf(look.ground)
    val sheen = object : ShaderBrush() {
        override fun createShader(size: Size): Shader {
            // The line of a CSS gradient at 125 degrees, which is as long as it takes to reach the corners.
            val across = Offset(sin(ANGLE), -cos(ANGLE))
            val reach = across * ((abs(size.width * across.x) + abs(size.height * across.y)) / 2)
            val middle = Offset(size.width / 2, size.height / 2)
            return LinearGradientShader(middle - reach, middle + reach, listOf(lerp(Color.White, ground, 0.88f), ground, lerp(Color.Black, ground, 0.92f)), listOf(0f, 0.55f, 1f))
        }
    }
    return glimSurface(ground, shape, shadows, sheen)
}

private const val ANGLE = 125f * PI.toFloat() / 180f

/** Lets everything on the ground of a bank take the ink that is read well there. */
@Composable
internal fun OnBank(look: BankLook, content: @Composable () -> Unit) {
    val base = GlimTheme.colors
    val text = colourOf(look.text)
    val ink = colourOf(look.ink)
    val colors = remember(base, look) { base.copy(stoneText = text, stoneTextSub = text, stoneTextMuted = text, stoneSurface2 = ink.copy(alpha = 0.14f)) }
    CompositionLocalProvider(LocalGlimColors provides colors, content = content)
}

/** Draws something with less colour, for what is laid aside or switched off. */
internal fun Modifier.faded(saturation: Float, alpha: Float): Modifier {
    val paint = Paint()
    paint.alpha = alpha
    paint.colorFilter = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(saturation) })
    return drawWithContent {
        val room = Rect(Offset.Zero, size).inflate(8.dp.toPx())
        drawIntoCanvas { canvas ->
            canvas.saveLayer(room, paint)
            drawContent()
            canvas.restore()
        }
    }
}

/** The mark or the picture of an account once more, large and faint behind its card. */
@Composable
internal fun BoxScope.Ghost(a: Account, look: BankLook) {
    val behind = App.phone.looks.backdropOf(a)
    val art = behind.art
    val out = if (art == null) DpOffset(26.dp, 22.dp) else DpOffset(20.dp, 14.dp)
    val place = Modifier.matchParentSize().wrapContentSize(Alignment.CenterEnd, unbounded = true).offset(x = out.x).clearAndSetSemantics {}
    Layout(
        {
            val mark = behind.mark
            if (art != null) Picture(art) else if (mark != null) BankMark(look, mark) else GlimGlyph(Glyphs.bank, size = GHOST, color = colourOf(look.ink))
        },
        place.alpha(if (art == null) 0.08f else 0.2f),
    ) { items, _ ->
        val side = GHOST.roundToPx()
        val ghost = items[0].measure(Constraints.fixed(side, side))
        layout(side, side) { ghost.place(0, 0) }
    }
}

private val GHOST = 168.dp
