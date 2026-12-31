package cashcalibur.halleluja.design.data

import io.github.junkerderprovinz.glimstone.GlimGlyphStyle
import io.github.junkerderprovinz.glimstone.GlimLabelMode
import io.github.junkerderprovinz.glimstone.GlimLayout
import io.github.junkerderprovinz.glimstone.GlimLight
import io.github.junkerderprovinz.glimstone.GlimMotion
import io.github.junkerderprovinz.glimstone.GlimShape
import io.github.junkerderprovinz.glimstone.GlimToneStrength
import kotlinx.serialization.Serializable

enum class Theme { System, Light, Dark }

/** Whether the cards of a page take a colour each, or only under a finger. */
enum class Colours { Off, On, Reactive }

/** How high the rows of a list stand, in dp. */
enum class Density(val row: Int) { Compact(44), Normal(56), Airy(68) }

/** What moves behind the sign-in. */
enum class Scene { Grains, Paper, Glass, Plain }

/** The look this phone has. An empty [tone] follows the accent. */
@Serializable
data class Look(
    val theme: Theme = Theme.Dark,
    val oled: Boolean = false,
    val accent: String = GOLD,
    val tone: String = "",
    val strength: GlimToneStrength = GlimToneStrength.Default,
    val colours: Colours = Colours.Off,
    val palette: List<String> = PALETTE,
    val rotate: Boolean = false,
    val disco: Boolean = false,
    val shape: GlimShape = GlimShape.Soft,
    val light: GlimLight = GlimLight.Edge,
    val glyphs: GlimGlyphStyle = GlimGlyphStyle.Filled,
    val layout: GlimLayout = GlimLayout.Cards,
    val density: Density = Density.Normal,
    val labels: GlimLabelMode = GlimLabelMode.TextGlyph,
    val motion: GlimMotion = GlimMotion.Wild,
    val scene: Scene = Scene.Grains,
) {
    /** The colour the card at [index] takes, moved along the palette by [shift] places. */
    fun hue(index: Int, shift: Float = 0f): Int {
        val at = (index + shift).mod(palette.size.toFloat())
        val from = palette[at.toInt() % palette.size].rgb()
        val to = palette[(at.toInt() + 1) % palette.size].rgb()
        val part = at - at.toInt()
        return listOf(16, 8, 0).fold(0) { c, s ->
            val a = from shr s and 0xFF
            c or ((a + ((to shr s and 0xFF) - a) * part).toInt() shl s)
        }
    }

    companion object {
        const val GOLD = "#FCC419"
        val PALETTE = listOf("#FF8389", "#FF832B", "#FCC419", "#6FDC8C", "#3DDBD9", "#1D99F3", "#BE95FF", "#FF7EB6")
    }
}

private val HEX = Regex("#[0-9A-Fa-f]{6}")

fun isHex(text: String): Boolean = HEX.matches(text)

/** The red, green and blue of a hex colour in one number. */
fun String.rgb(): Int = drop(1).toInt(16)
