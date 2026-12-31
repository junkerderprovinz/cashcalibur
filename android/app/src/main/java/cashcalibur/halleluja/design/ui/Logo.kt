package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Look
import cashcalibur.halleluja.design.data.rgb
import cashcalibur.halleluja.design.logic.tint

private const val OPAQUE = 0xFF000000
internal val LOGO_OUTLINES by lazy { LOGO_PARTS.map { addPathNodes(it.path) } }

/** The colour of each part of the logo, with its rim and rays in the [accent] colour. The sword stays golden. */
internal fun logoColours(accent: String): List<Color> {
    val plain = accent.equals(Look.GOLD, ignoreCase = true)
    val golds = HashMap<Long, Color>()
    return LOGO_PARTS.map { part ->
        val takes = !plain && (part.layer == "ring" || part.layer == "rays")
        if (takes) golds.getOrPut(part.fill) { Color(tint((part.fill and 0xFFFFFF).toInt(), accent.rgb()).toLong() or OPAQUE) } else Color(part.fill)
    }
}

private fun logoIn(accent: String): ImageVector {
    val (x, y, w, h) = LOGO_BOX.split(" ").map(String::toFloat)
    val builder = ImageVector.Builder("Logo", w.dp, h.dp, w, h).addGroup(translationX = -x, translationY = -y)
    logoColours(accent).forEachIndexed { i, colour -> builder.addPath(LOGO_OUTLINES[i], fill = SolidColor(colour)) }
    return builder.clearGroup().build()
}

@Composable
fun Logo(size: Dp, modifier: Modifier = Modifier) {
    val accent = App.look.accent
    Image(rememberVectorPainter(remember(accent) { logoIn(accent) }), contentDescription = null, modifier.size(size))
}
