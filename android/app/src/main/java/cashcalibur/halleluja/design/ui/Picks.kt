package cashcalibur.halleluja.design.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Kind
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.accentInk
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.hover
import kotlin.math.max

/** One entry of a [Select], with a glyph or a small picture before its name. Entries of one [group] stand under its heading. */
class Option<T>(val value: T, val name: String, val glyph: GlimGlyphData? = null, val group: String? = null, val picture: (@Composable () -> Unit)? = null)

private val LIST_HIGH = 384.dp

/** A field that opens a list to pick one entry from. One that is [raised] stands on the page itself. */
@Composable
fun <T> Select(label: String, options: List<Option<T>>, value: T, modifier: Modifier = Modifier, raised: Boolean = false, onChange: (T) -> Unit) {
    val c = GlimTheme.colors
    val motion = GlimTheme.motion
    var open by remember { mutableStateOf(false) }
    var width by remember { mutableIntStateOf(0) }
    val turn by animateFloatAsState(if (open) 180f else 0f, tween(motion.controlDur, easing = motion.ease), label = "turn")
    val chosen = options.find { it.value == value }
    Box(modifier.fillMaxWidth().onSizeChanged { width = it.width }) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .glimSurface(if (raised) c.stoneSurface else c.stoneSurface2, glimOutline(c.shape.control), if (raised) GlimTheme.lighting.raised else emptyList())
                .clickable(remember { MutableInteractionSource() }, indication = null, role = Role.DropdownList) { open = true }
                .semantics {
                    contentDescription = label
                    stateDescription = chosen?.name.orEmpty()
                }
                .padding(horizontal = 14.dp),
            Arrangement.spacedBy(GlimMetrics.space5),
            Alignment.CenterVertically,
        ) {
            if (chosen != null) Sign(chosen)
            BasicText(chosen?.name.orEmpty(), Modifier.weight(1f), glimType(15.sp, GlimType.TRACKING_BODY, GlimType.medium, c.stoneText), maxLines = 1, overflow = TextOverflow.Ellipsis)
            GlimGlyph(GlimGlyphs.expand, Modifier.rotate(turn), color = c.stoneTextSub)
        }
        if (open) {
            Float({ open = false }) {
                Column(
                    Modifier
                        .semantics { paneTitle = label }
                        .width(with(LocalDensity.current) { width.toDp() })
                        .heightIn(max = LIST_HIGH)
                        .verticalScroll(rememberScrollState())
                        .padding(GlimMetrics.space2)
                        .selectableGroup(),
                ) {
                    var group: String? = null
                    for (option in options) {
                        if (option.group != null && option.group != group) GroupName(option.group)
                        group = option.group
                        Entry(option, option.value == value) {
                            open = false
                            onChange(option.value)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun <T> Sign(option: Option<T>) {
    if (option.glyph != null) GlimGlyph(option.glyph, size = 16.dp, color = GlimTheme.colors.stoneTextSub)
    option.picture?.invoke()
}

@Composable
private fun GroupName(name: String) = GlimText(
    name,
    Modifier.semantics { heading() }.padding(start = GlimMetrics.space6, top = GlimMetrics.space5, bottom = GlimMetrics.space2),
    GlimTextStep.Meta,
    GlimType.medium,
    GlimTheme.colors.stoneTextSub,
)

@Composable
private fun <T> Entry(option: Option<T>, on: Boolean, onPick: () -> Unit) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .glimSurface(if (on) c.accentSoft else if (pressed) c.hover else Color.Transparent, glimOutline(c.shape.control))
            .selectable(on, source, indication = null, role = Role.RadioButton, onClick = onPick)
            .padding(horizontal = GlimMetrics.space6, vertical = GlimMetrics.space4),
        Arrangement.spacedBy(GlimMetrics.space5),
        Alignment.CenterVertically,
    ) {
        Sign(option)
        GlimText(option.name, weight = if (on) GlimType.strong else GlimType.regular, color = if (on) c.accentInk else c.stoneText)
    }
}

/** Buttons side by side, as many as fit when each is at least [min] wide, or in as many [columns] as asked for. Those of one line are equally high. */
@Composable
fun PickGrid(modifier: Modifier = Modifier, columns: Int? = null, min: Dp = 100.dp, gap: Dp = GlimMetrics.space3, content: @Composable () -> Unit) =
    Layout(content, modifier.fillMaxWidth().selectableGroup()) { items, constraints ->
        val between = gap.roundToPx()
        val n = columns ?: max(1, (constraints.maxWidth + between) / (min.roundToPx() + between))
        val wide = (constraints.maxWidth - between * (n - 1)) / n
        val lines = items.chunked(n).map { line ->
            val high = line.maxOf { it.maxIntrinsicHeight(wide) }
            line.map { it.measure(Constraints.fixed(wide, high)) }
        }
        layout(constraints.maxWidth, lines.sumOf { it[0].height } + between * max(0, lines.size - 1)) {
            var y = 0
            for (line in lines) {
                line.forEachIndexed { i, button -> button.placeRelative(i * (wide + between), y) }
                y += line[0].height + between
            }
        }
    }

/** A picture with its name below, to pick it. */
@Composable
fun PickButton(name: String, on: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit, picture: @Composable () -> Unit) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Column(
        modifier
            .glimSurface(if (on) c.accent else if (pressed) c.stoneSurface2 else Color.Transparent, glimOutline(c.shape.control))
            .clickable(source, indication = null, role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { selected = on }
            .padding(horizontal = GlimMetrics.space1, vertical = GlimMetrics.space5),
        Arrangement.spacedBy(GlimMetrics.space3),
        Alignment.CenterHorizontally,
    ) {
        picture()
        BasicText(name, style = glimType(13.sp, GlimType.TRACKING_BODY, GlimType.medium, if (on) c.accentContrast else c.stoneText).copy(lineHeight = 18.sp, textAlign = TextAlign.Center))
    }
}

/**
 * The categories as pictures. One with subcategories asks for the finer choice next, which can be skipped. With
 * [income] all of them are there, and [only] starts inside one.
 */
@Composable
fun CategoryPick(value: Place?, modifier: Modifier = Modifier, income: Boolean = false, only: String? = null, onNew: (() -> Unit)? = null, onPick: (Place) -> Unit) {
    var at: String? by rememberSaveable { mutableStateOf(null) }
    val books = App.books
    val inside = books.category(only ?: at)
    if (inside != null) {
        Finer(inside, value, modifier, back = if (only == null) ({ at = null }) else null, onPick)
        return
    }
    PickGrid(modifier) {
        for (c in books.data.categories) {
            if (!income && c.kind != null && c.kind != Kind.Save) continue
            PickButton(named(c.name), c.name == value?.category, onClick = { if (c.subs.isEmpty()) onPick(Place(c.name)) else at = c.name }) { CategoryTile(c.name, big = true) }
        }
        if (onNew != null) PickButton(t("New category"), false, onClick = onNew) { Plus() }
    }
}

@Composable
private fun Plus() {
    val c = GlimTheme.colors
    Box(Modifier.size(72.dp).padding(GlimMetrics.space2).glimSurface(c.stoneSurface2, glimOutline(c.shape.card)), contentAlignment = Alignment.Center) {
        GlimGlyph(GlimGlyphs.add, size = 24.dp, color = c.stoneTextSub)
    }
}

@Composable
private fun Finer(c: Category, value: Place?, modifier: Modifier, back: (() -> Unit)?, onPick: (Place) -> Unit) = Column(modifier, Arrangement.spacedBy(14.dp)) {
    if (back != null) ListRow(named(c.name), sub = t("Back to all categories"), tile = { CategoryTile(c.name) }, end = { GlimGlyph(GlimGlyphs.back, size = 14.dp, color = GlimTheme.colors.stoneTextMuted) }, onClick = back)
    PickGrid {
        PickButton(t("Only {name}", "name" to named(c.name)), false, onClick = { onPick(Place(c.name)) }) { CategoryTile(c.name, big = true) }
        for (s in c.subs) PickButton(named(s.name), value == Place(c.name, s.name), onClick = { onPick(Place(c.name, s.name)) }) { CategoryTile(c.name, s.name, big = true) }
    }
}

/** Shows the picture something has and leads to another one. */
@Composable
fun SymbolButton(art: String?, letter: String = "", picture: (@Composable () -> Unit)? = null, onClick: () -> Unit) = Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
    Column(
        Modifier.tap(onClick = onClick).padding(start = GlimMetrics.space8, end = GlimMetrics.space8, top = GlimMetrics.space2, bottom = GlimMetrics.space4),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (picture == null) Picture(art, Modifier.size(112.dp), letter, letterSize = 48.sp) else picture()
        GlimText(t("Change picture"), weight = GlimType.medium, color = GlimTheme.colors.accentInk)
    }
}
