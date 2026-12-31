package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.logic.BankLook
import cashcalibur.halleluja.design.logic.Brand
import io.github.junkerderprovinz.glimstone.GlimBrandMark
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimMark
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.nested

private const val FOLDER = "marks"

internal fun markOf(name: String, brand: Brand) = GlimBrandMark(name, colourOf(brand.tile), colourOf(brand.ink), brand.lit, FOLDER)

/** The mark of a bank in the ink it has on its own ground. */
@Composable
fun BankMark(look: BankLook, name: String, modifier: Modifier = Modifier) =
    GlimMark(remember(look, name) { GlimBrandMark(name, colourOf(look.ground), colourOf(look.ink), folder = FOLDER) }, modifier, lit = true)

/** The mark of a brand in the ink it has on its own ground, or nothing where there is none by this [name]. */
@Composable
fun BrandMark(name: String, modifier: Modifier = Modifier) {
    val brand = App.phone.looks.brands[name] ?: return
    GlimMark(remember(name) { markOf(name, brand) }, modifier, lit = true)
}

/** A bank as a square in its colours. In a list it is as large as the other tiles, and larger where a window is about it. */
@Composable
fun BankTile(look: BankLook, modifier: Modifier = Modifier, size: Dp = 40.dp) {
    val shape = GlimTheme.colors.shape
    Box(modifier.size(size).glimSurface(colourOf(look.ground), glimOutline(if (size > 40.dp) shape.card else shape.nested)), contentAlignment = Alignment.Center) {
        if (look.mark != null) BankMark(look, look.mark, Modifier.size(size * 0.55f)) else GlimGlyph(Glyphs.bank, size = size / 2, color = colourOf(look.ink))
    }
}

@Composable
fun BankTile(bank: String) = BankTile(App.phone.looks.lookOf(bank))

/** An account by its bank, by the brand it is named after or by its picture. */
@Composable
fun AccountTile(a: Account) {
    val looks = App.phone.looks
    if (looks.isPictured(a)) ArtTile(looks.artOf(a)) else BankTile(looks.lookOf(a))
}

/** A coin by its mark. One without a mark shows the first letters of its sign. */
@Composable
fun CoinTile(sign: String) {
    val c = GlimTheme.colors
    val name = "coin-${sign.lowercase()}"
    val brand = App.phone.looks.brands[name]
    Box(Modifier.size(40.dp).glimSurface(if (brand == null) c.stoneSurface2 else colourOf(brand.tile), glimOutline(c.shape.nested)), contentAlignment = Alignment.Center) {
        if (brand == null) {
            BasicText(sign.take(3), style = glimType(13.sp, 0f, GlimType.strong, c.stoneTextSub), maxLines = 1)
        } else {
            GlimMark(remember(name) { markOf(name, brand.copy(lit = false)) }, Modifier.size(24.dp), lit = true)
        }
    }
}

/** One of the [Tiles]: a service with its [mark], or a way of the app's own with a [glyph]. */
class TileChoice<T>(val value: T, val name: String, val group: String = "", val mark: String? = null, val glyph: GlimGlyphData? = null)

/** Large tiles to pick a service from, two side by side and under the names of their [groups]. */
@Composable
fun <T> Tiles(items: List<TileChoice<T>>, modifier: Modifier = Modifier, groups: List<String> = listOf(""), selected: T? = null, onPick: (T) -> Unit) = Column(modifier.fillMaxWidth(), Arrangement.spacedBy(18.dp)) {
    for (group in groups) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
            if (group.isNotEmpty()) Cap(group)
            PickGrid(columns = 2, gap = GlimMetrics.space5) {
                for (item in items) if (item.group == group) ServiceTile(item, item.value == selected) { onPick(item.value) }
            }
        }
    }
}

@Composable
private fun <T> ServiceTile(item: TileChoice<T>, on: Boolean, onClick: () -> Unit) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val brand = item.mark?.let { App.phone.looks.brands[it] }
    val lit = pressed || on
    val ground = if (!lit) c.stoneSurface2 else if (brand == null) c.accent else colourOf(brand.tile)
    val ink = if (!lit) c.stoneText else if (brand == null) c.accentContrast else colourOf(brand.ink)
    val isWord = brand?.word == true
    Row(
        Modifier
            .heightIn(min = 70.dp)
            .glimSurface(ground, glimOutline(c.shape.control))
            .clickable(source, indication = null, role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) {
                selected = on
                if (isWord) contentDescription = item.name
            }
            .padding(start = 14.dp, end = GlimMetrics.space3, top = GlimMetrics.space5, bottom = GlimMetrics.space5),
        Arrangement.spacedBy(GlimMetrics.space6),
        Alignment.CenterVertically,
    ) {
        if (item.mark != null && brand != null) {
            // A mark cannot tell its size without bounds on both sides, which the grid asks it for.
            Box(if (isWord) Modifier.size(112.dp, 26.dp) else Modifier.size(36.dp), Alignment.CenterStart) { GlimMark(remember(item.mark) { markOf(item.mark, brand) }, lit = lit) }
        } else if (item.glyph != null) {
            Box(Modifier.size(36.dp), contentAlignment = Alignment.Center) { GlimGlyph(item.glyph, size = 28.dp, color = ink) }
        }
        if (!isWord) BasicText(item.name, Modifier.weight(1f), glimType(15.sp, GlimType.TRACKING_BODY, GlimType.strong, ink).copy(lineHeight = 18.sp), maxLines = 3, overflow = TextOverflow.Ellipsis)
    }
}
