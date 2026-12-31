package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Look
import cashcalibur.halleluja.design.data.rgb
import cashcalibur.halleluja.design.logic.tint
import io.github.junkerderprovinz.glimstone.GlimSignInMark

private const val OPAQUE = 0xFF000000

/** The layers of the logo from the lowest sheet of paper to the highest. */
private val LAYERS = listOf("ring", "rays", "stone", "sword")

/** The colour of each part of the logo, with its rim and rays in the [accent] colour. The sword stays golden. */
private fun logoColours(accent: String): List<Color> {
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
    logoColours(accent).forEachIndexed { i, colour -> builder.addPath(addPathNodes(LOGO_PARTS[i].path), fill = SolidColor(colour)) }
    return builder.clearGroup().build()
}

@Composable
fun Logo(size: Dp, modifier: Modifier = Modifier) {
    val accent = App.look.accent
    Image(rememberVectorPainter(remember(accent) { logoIn(accent) }), contentDescription = null, modifier.size(size))
}

/** The logo for the pictures of the sign-in and the lock, centred on its rim, since the sword sticks out at the top. */
@Composable
internal fun rememberMark(): GlimSignInMark {
    val accent = App.look.accent
    return remember(accent) {
        val drawn = LOGO_PARTS.zip(logoColours(accent)) { part, colour -> part.layer to """<path fill="#%06x" d="%s"/>""".format(colour.toArgb() and 0xFFFFFF, part.path) }
        val sheets = LAYERS.mapIndexed { n, layer -> drawn.filter { it.first == layer }.joinToString("", """<g data-sheet="$n">""", "</g>") { it.second } }
        GlimSignInMark("""<svg xmlns="http://www.w3.org/2000/svg" viewBox="$LOGO_BOX">${sheets.joinToString("")}</svg>""", listOf("#10243f", "#1d4370", "#2f6bb0", "#5d9be0", "#f2c65a"), 414f to 479.65f)
    }
}
