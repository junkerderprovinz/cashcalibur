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
private val OUTLINES by lazy { LOGO_PARTS.map { addPathNodes(it.path) } }

/** The logo with its rim and rays in the [accent] colour. The sword stays golden. */
private fun logoIn(accent: String): ImageVector {
    val (x, y, w, h) = LOGO_BOX.split(" ").map(String::toFloat)
    val plain = accent.equals(Look.GOLD, ignoreCase = true)
    val golds = HashMap<Long, Color>()
    val builder = ImageVector.Builder("Logo", w.dp, h.dp, w, h).addGroup(translationX = -x, translationY = -y)
    LOGO_PARTS.forEachIndexed { i, part ->
        val takes = !plain && (part.layer == "ring" || part.layer == "rays")
        val fill = if (takes) golds.getOrPut(part.fill) { Color(tint((part.fill and 0xFFFFFF).toInt(), accent.rgb()).toLong() or OPAQUE) } else Color(part.fill)
        builder.addPath(OUTLINES[i], fill = SolidColor(fill))
    }
    return builder.clearGroup().build()
}

@Composable
fun Logo(size: Dp, modifier: Modifier = Modifier) {
    val accent = App.look.accent
    Image(rememberVectorPainter(remember(accent) { logoIn(accent) }), contentDescription = null, modifier.size(size))
}
