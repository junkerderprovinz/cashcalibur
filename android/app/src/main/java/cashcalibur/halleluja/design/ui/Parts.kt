package cashcalibur.halleluja.design.ui

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.pathOf
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import coil3.compose.AsyncImage
import io.github.junkerderprovinz.glimstone.GlimCard
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimInfoIcon
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNotice
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimSelector
import io.github.junkerderprovinz.glimstone.GlimSelectorItem
import io.github.junkerderprovinz.glimstone.GlimSwitch
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.LocalGlimColors
import io.github.junkerderprovinz.glimstone.accentGlyph
import io.github.junkerderprovinz.glimstone.accentInk
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.hover
import io.github.junkerderprovinz.glimstone.nested
import kotlin.math.abs
import kotlin.math.max

/** A figure, whose digits are all equally wide. */
@Composable
fun Figure(
    text: String,
    modifier: Modifier = Modifier,
    size: TextUnit = 14.sp,
    weight: FontWeight = GlimType.medium,
    color: Color = GlimTheme.colors.stoneText,
    tracking: Float = GlimType.TRACKING_BODY,
    align: TextAlign = TextAlign.Unspecified,
) = BasicText(text, modifier, glimType(size, tracking, weight, color).copy(fontFeatureSettings = "tnum", textAlign = align))

/** The square a row starts with, for something the app does. */
@Composable
fun Tile(glyph: GlimGlyphData, modifier: Modifier = Modifier, tint: Color? = null) = Tinted(tint) {
    val c = GlimTheme.colors
    Box(modifier.size(40.dp).glimSurface(if (tint == null) c.stoneSurface2 else c.accent.copy(alpha = 0.22f), glimOutline(c.shape.nested)), contentAlignment = Alignment.Center) {
        GlimGlyph(glyph, size = 20.dp, color = if (tint == null) c.stoneTextSub else c.accentGlyph)
    }
}

/** The square a row starts with, for a thing. */
@Composable
fun ArtTile(art: String?, modifier: Modifier = Modifier, letter: String = "", tint: Color? = null, big: Boolean = false) =
    Box(modifier.size(if (big) 72.dp else 40.dp), contentAlignment = Alignment.Center) {
        Picture(art, Modifier.requiredSize(if (big) 72.dp else 44.dp), letter, tint, if (big) 32.sp else 20.sp)
    }

/** The picture [art] from the server, or the first letter of a name while there is none. */
@Composable
fun Picture(art: String?, modifier: Modifier = Modifier, letter: String = "", tint: Color? = null, letterSize: TextUnit = 20.sp) {
    val path = pathOf(art)
    if (path != null) {
        AsyncImage(App.session.server.url(path).toString(), contentDescription = null, LocalPictures.current, modifier)
        return
    }
    Tinted(tint) {
        val c = GlimTheme.colors
        Box(modifier.padding(2.dp).glimSurface(if (tint == null) c.stoneSurface2 else c.accent.copy(alpha = 0.22f), glimOutline(c.shape.nested)), contentAlignment = Alignment.Center) {
            BasicText(letter.trim().take(1).uppercase().ifEmpty { "?" }, style = glimType(letterSize, 0f, GlimType.strong, if (tint == null) c.stoneTextSub else c.accentGlyph))
        }
    }
}

/** The picture of a category, or of its subcategory where that has one of its own. */
@Composable
fun CategoryTile(name: String?, sub: String? = null, big: Boolean = false) {
    val category = App.books.category(name)
    val part = category?.subs?.find { it.name == sub }
    ArtTile(if (category == null) "z-fragezeichen" else part?.art ?: category.art, letter = named(part?.name ?: category?.name.orEmpty()), tint = category?.let { tintOf(it.hue) }, big = big)
}

/** What was bought where that is known, otherwise the category. */
@Composable
fun BookingTile(b: Booking) {
    val books = App.books
    val catalog = App.phone.catalog
    val art = if (b.fix) "a-waage" else remember(b, books) { catalog.pictureOf(b, books) }
    if (art == null) CategoryTile(b.category, b.sub) else ArtTile(art)
}

// A row's press surface reaches past its words, so the words stay in line with the rest of the card.
private fun Modifier.reachOut(): Modifier = layout { measurable, constraints ->
    val by = GlimMetrics.space4.roundToPx()
    val placeable = measurable.measure(constraints.copy(minWidth = constraints.maxWidth + by * 2, maxWidth = constraints.maxWidth + by * 2))
    layout(constraints.maxWidth, placeable.height) { placeable.place(-by, 0) }
}

@Composable
private fun RowFrame(modifier: Modifier, ground: Color, content: @Composable RowScope.() -> Unit) = Row(
    Modifier
        .reachOut()
        .fillMaxWidth()
        .heightIn(min = App.look.density.row.dp)
        .glimSurface(ground, glimOutline(GlimTheme.colors.shape.control))
        .then(modifier)
        .padding(horizontal = GlimMetrics.space4, vertical = GlimMetrics.space3),
    horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space6),
    verticalAlignment = Alignment.CenterVertically,
    content = content,
)

/**
 * A row of a list: a [tile], a [name] with a line under it and a [value] at the end. One that can be pressed ends in a
 * chevron unless it is [plain] or has an [end] of its own. A row that lacks something [ask]s for it in the accent, and
 * a [picked] one is filled with it. [below] takes the room under the words.
 */
@Composable
fun ListRow(
    name: String,
    modifier: Modifier = Modifier,
    sub: String? = null,
    value: String? = null,
    under: String? = null,
    tile: (@Composable () -> Unit)? = null,
    ask: Boolean = false,
    over: Boolean = false,
    quiet: Boolean = false,
    picked: Boolean? = null,
    plain: Boolean = false,
    end: (@Composable () -> Unit)? = null,
    below: (@Composable () -> Unit)? = null,
    onHold: (() -> Unit)? = null,
    onClick: (() -> Unit)? = null,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val base = GlimTheme.colors
    val on = picked == true
    val c = if (!on) base else base.accentContrast.let { ink ->
        base.copy(stoneText = ink, stoneTextSub = ink, stoneTextMuted = ink, stoneSurface2 = ink.copy(alpha = 0.14f), stoneSurface3 = ink.copy(alpha = 0.24f))
    }
    val press = if (onClick == null) Modifier else Modifier
        .combinedClickable(source, indication = null, role = Role.Button, onLongClick = onHold, onClick = onClick)
        .then(if (picked == null) Modifier else Modifier.semantics { selected = picked })
    CompositionLocalProvider(LocalGlimColors provides c) {
        RowFrame(modifier.then(press), if (on) base.accent else if (pressed) base.hover else Color.Transparent) {
            tile?.invoke()
            Column(Modifier.weight(1f)) {
                GlimText(name, weight = GlimType.medium)
                if (sub != null) {
                    val color = if (on) c.stoneText else if (over) c.statusFailText else if (ask) c.accentInk else c.stoneTextSub
                    GlimText(sub, step = GlimTextStep.Subline, weight = if (ask) GlimType.medium else GlimType.regular, color = color)
                }
                below?.invoke()
            }
            if (value != null || under != null) {
                Column(horizontalAlignment = Alignment.End) {
                    if (value != null) Figure(value, weight = if (quiet) GlimType.regular else GlimType.medium, color = if (quiet) c.stoneTextSub else c.stoneText)
                    if (under != null) Figure(under, size = 13.sp, weight = GlimType.regular, color = c.stoneTextSub)
                }
            }
            if (end != null) end() else if (onClick != null && !plain) GlimGlyph(GlimGlyphs.forward, size = 14.dp, color = c.stoneTextMuted)
        }
    }
}

/** Rows of a list, one close under the other. */
@Composable
fun Rows(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GlimMetrics.space1), content = content)

/** The first few of a long list, and a button named [all] that shows the rest or leads [to] them. */
@Composable
fun <T> Limited(items: List<T>, all: String, first: Int = 4, to: (() -> Unit)? = null, row: @Composable (T) -> Unit) {
    var more by remember { mutableStateOf(false) }
    Rows { for (item in if (more) items else items.take(first)) row(item) }
    if (items.size > first && !more) Btn("$all (${items.size})", GlimGlyphs.viewList, Modifier.padding(top = GlimMetrics.space4), wide = true) { if (to != null) to() else more = true }
}

/**
 * A booking with its category, or with its [day] on a page that is about the category. One that is [pickable] can be
 * held to mark it, and while others are marked a tap marks it too.
 */
@Composable
fun BookingRow(b: Booking, day: String? = null, picked: Boolean? = null, pickable: Boolean = false, onOpen: (() -> Unit)? = null) {
    val session = App.session
    val books = App.books
    val view = session.view
    val picking = pickable && view.picked.isNotEmpty()
    val route = books.routeOf(b)
    val place = route ?: if (b.fix) t("Balance adjusted") else named(b.sub ?: b.category.orEmpty()).ifEmpty { t("Choose a category") }
    val returned = if (b.amount < 0) books.backFor(b.id).sumOf { it.amount } else 0
    val note = remember(b, books) { books.noteOf(b) }
    val toggle = { view.picked = if (b.id in view.picked) view.picked - b.id else view.picked + b.id }
    ListRow(
        nameOf(b),
        sub = when {
            day != null -> if (route == null) day else "$route, $day"
            b.split != null -> t("{place}, part of {amount}", "place" to place, "amount" to money(abs(b.split.sum)))
            b.amount > 0 && b.category != null && books.kindOf(b.category) == null -> t("Money back, {place}", "place" to place)
            else -> place
        },
        value = signed(b.amount),
        under = b.others?.let { t("Your share {amount}", "amount" to money(max(0, -b.amount - returned - it))) }
            ?: if (returned > 0) t("{amount} back", "amount" to money(returned)) else null,
        tile = { BookingTile(b) },
        ask = day == null && b.category == null && !b.fix,
        quiet = b.aside,
        picked = if (picking) b.id in view.picked else picked,
        plain = picking,
        below = if (note.text.isEmpty()) null else ({ Noted(note.text, note.ki) }),
        onHold = if (pickable) toggle else null,
        onClick = { if (picking) toggle() else if (onOpen != null) onOpen() else session.open(Sheet.BookingCard(b.id)) },
    )
}

/** A note under a booking, by the person or by the assistant. */
@Composable
private fun Noted(text: String, ki: Boolean) = Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
    val color = GlimTheme.colors.stoneTextSub
    GlimGlyph(if (ki) Glyphs.ki else GlimGlyphs.note, size = 13.dp, color = color)
    GlimText(text, step = GlimTextStep.Subline, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

private val NOTCH = 22.dp
private val CARD_SIDE = 20.dp

/**
 * A card with its [title] in the notch and what there is to explain about it behind an (i). Its [place] on the page
 * gives it its colour and its turn when the page arrives.
 */
@Composable
fun Card(title: String? = null, hint: String? = null, place: Int = 0, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) = Hued(place, modifier.fillMaxWidth().arrive(place)) {
    Box(Modifier.padding(top = NOTCH / 2), propagateMinConstraints = true) {
        GlimCard(padding = PaddingValues(start = CARD_SIDE, end = CARD_SIDE, top = if (title == null) 18.dp else 22.dp, bottom = 16.dp)) {
            Column(Modifier.fillMaxWidth(), content = content)
        }
        if (title != null) Notch(title, hint)
    }
}

@Composable
private fun Notch(title: String, hint: String?) = Box {
    val c = GlimTheme.colors
    Row(
        Modifier
            .offset(x = CARD_SIDE, y = -NOTCH / 2)
            .height(NOTCH)
            .glimSurface(c.accent, glimOutline(c.shape.pill), GlimTheme.lighting.notch)
            .padding(start = GlimMetrics.space6, end = if (hint == null) GlimMetrics.space6 else GlimMetrics.space3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(
            title.uppercase(),
            Modifier.semantics { heading(); contentDescription = title }.widthIn(max = 260.dp),
            glimType(GlimMetrics.textMeta, 0.1f, GlimType.medium, c.accentContrast),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (hint != null) Hint(hint, c.accentContrast, NOTCH)
    }
}

/** The small sign that opens [tip] in a bubble over the page. */
@Composable
fun Hint(tip: String, color: Color = GlimTheme.colors.stoneTextMuted, size: Dp = 28.dp) {
    var open by remember { mutableStateOf(false) }
    Box(Modifier.size(size).tap(name = t("Explain")) { open = true }, contentAlignment = Alignment.Center) {
        GlimInfoIcon(color = color)
        if (open) Float({ open = false }) { GlimText(tip, Modifier.widthIn(max = 280.dp).padding(horizontal = 12.dp, vertical = 10.dp), GlimTextStep.Subline) }
    }
}

/** Something that floats beside the part it belongs to. It closes on a press outside. */
@Composable
fun Float(onClose: () -> Unit, content: @Composable () -> Unit) {
    val edge = with(LocalDensity.current) { 8.dp.roundToPx() }
    Popup(remember(edge) { Beside(edge) }, onClose, PopupProperties(focusable = true)) {
        val c = GlimTheme.colors
        Box(Modifier.glimSurface(c.surfaceOverlay, glimOutline(c.shape.control), GlimTheme.lighting.float)) { content() }
    }
}

private class Beside(private val edge: Int) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val x = anchorBounds.center.x - popupContentSize.width / 2
        val below = anchorBounds.bottom + edge
        val y = if (below + popupContentSize.height <= windowSize.height - edge) below else anchorBounds.top - edge - popupContentSize.height
        return IntOffset(
            x.coerceIn(edge, max(edge, windowSize.width - popupContentSize.width - edge)),
            y.coerceIn(edge, max(edge, windowSize.height - popupContentSize.height - edge)),
        )
    }
}

/** A name with what there is to explain about it. */
@Composable
fun Named(text: String, hint: String?, modifier: Modifier = Modifier, step: GlimTextStep = GlimTextStep.Body, weight: FontWeight = GlimType.medium, color: Color = GlimTheme.colors.stoneText) =
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        GlimText(text, Modifier.weight(1f, fill = false), step, weight, color)
        if (hint != null) Hint(hint)
    }

/** The heading of a few rows or a field. */
@Composable
fun Cap(text: String, hint: String? = null, modifier: Modifier = Modifier) =
    Named(text, hint, modifier.padding(top = GlimMetrics.space4), GlimTextStep.Subline, color = GlimTheme.colors.stoneTextSub)

/** A sentence about what is around it. With [onClose] it carries an X. */
@Composable
fun Note(text: String, modifier: Modifier = Modifier, tone: GlimNoticeTone = GlimNoticeTone.Neutral, onClose: (() -> Unit)? = null, action: (@Composable () -> Unit)? = null) =
    GlimNotice(text, modifier.fillMaxWidth(), tone, onClose, t("Close the message"), action)

/** A paragraph of explanation under a heading. One in the middle has lines of about the same length. */
@Composable
fun Said(text: String, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Unspecified) =
    BasicText(text, modifier, glimType(15.sp, GlimType.TRACKING_BODY, color = GlimTheme.colors.stoneTextSub).copy(lineHeight = 23.sp, textAlign = align, lineBreak = if (align == TextAlign.Center) LineBreak.Heading else LineBreak.Unspecified))

/** A line that says what else there is about a card or a drawing. */
@Composable
fun Aside(text: String, modifier: Modifier = Modifier, align: TextAlign = TextAlign.Start) =
    BasicText(
        text,
        modifier.fillMaxWidth(),
        glimType(13.sp, GlimType.TRACKING_BODY, color = GlimTheme.colors.stoneTextMuted)
            .copy(lineHeight = 18.sp, textAlign = align, lineBreak = if (align == TextAlign.Center) LineBreak.Heading else LineBreak.Unspecified),
    )

/** A line under the figure of a page. */
@Composable
fun HeroLine(text: String) = Said(text, align = TextAlign.Center)

/** How far that figure is on its way. */
@Composable
fun HeroBar(share: Double, over: Boolean = false) = Bar(share, Modifier.padding(top = GlimMetrics.space4).widthIn(max = 240.dp), over = over)

/** One choice of a [Seg]. */
class Pick<T>(val value: T, val name: String, val glyph: GlimGlyphData? = null)

/** A strip of a few choices that lie side by side. */
@Composable
fun <T> Seg(label: String, items: List<Pick<T>>, value: T, modifier: Modifier = Modifier, onChange: (T) -> Unit) = GlimSelector(
    items.mapIndexed { i, item -> GlimSelectorItem(i.toString(), item.name, item.glyph) },
    items.indexOfFirst { it.value == value }.toString(),
    { onChange(items[it.toInt()].value) },
    modifier.fillMaxWidth(),
    label,
)

/** The same for choices whose glyphs speak for themselves, small enough to stand beside a heading. */
@Composable
fun <T> GlyphSeg(label: String, items: List<Pick<T>>, value: T, onChange: (T) -> Unit) {
    val c = GlimTheme.colors
    Row(Modifier.glimSurface(c.stoneSurface2, glimOutline(c.shape.control)).padding(3.dp).semantics { contentDescription = label }.selectableGroup()) {
        for (item in items) {
            val on = item.value == value
            Box(
                Modifier
                    .size(46.dp, 34.dp)
                    .glimSurface(if (on) c.accent else Color.Transparent, glimOutline(c.shape.control))
                    .selectable(on, remember { MutableInteractionSource() }, indication = null, role = Role.RadioButton) { onChange(item.value) }
                    .semantics { contentDescription = item.name },
                contentAlignment = Alignment.Center,
            ) { if (item.glyph != null) GlimGlyph(item.glyph, size = 18.dp, color = if (on) c.accentContrast else c.stoneText) }
        }
    }
}

/** A setting that is on or off. The whole row turns it. */
@Composable
fun SwitchRow(label: String, checked: Boolean, sub: String? = null, hint: String? = null, enabled: Boolean = true, tile: (@Composable () -> Unit)? = null, value: String? = null, onChange: (Boolean) -> Unit) =
    RowFrame(Modifier.toggleable(checked, remember { MutableInteractionSource() }, indication = null, enabled, Role.Switch, onChange), Color.Transparent) {
        tile?.invoke()
        Column(Modifier.weight(1f)) {
            Named(label, hint)
            if (sub != null) GlimText(sub, step = GlimTextStep.Subline, color = GlimTheme.colors.stoneTextSub)
        }
        if (value != null) Figure(value)
        GlimSwitch(label, checked, onChange.takeIf { enabled }, Modifier.clearAndSetSemantics {}, hideLabel = true)
    }

/** A name and its value. One with [onClick] can be changed, and a [strong] one is what the others lead to. */
class Fact(val name: String, val value: String, val onClick: (() -> Unit)? = null, val strong: Boolean = false)

@Composable
fun Facts(facts: List<Fact>, modifier: Modifier = Modifier) = Column(modifier.fillMaxWidth()) {
    val c = GlimTheme.colors
    for (fact in facts) {
        val press = fact.onClick?.let { Modifier.tap(name = "${t("Change {what}", "what" to fact.name)}, ${fact.value}", onClick = it) } ?: Modifier.semantics(mergeDescendants = true) {}
        Row(press.fillMaxWidth().padding(vertical = 9.dp), horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space8), verticalAlignment = Alignment.CenterVertically) {
            GlimText(fact.name, Modifier.weight(1f), color = c.stoneTextSub)
            Row(Modifier.weight(1.4f), horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space3, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
                Figure(fact.value, Modifier.weight(1f, fill = false), weight = if (fact.strong) GlimType.strong else GlimType.medium, align = TextAlign.End)
                if (fact.onClick != null) GlimGlyph(GlimGlyphs.forward, size = 14.dp, color = c.stoneTextMuted)
            }
        }
    }
}

/** A small button that narrows down or picks something and stays lit while it is [on]. */
@Composable
fun Chip(text: String, on: Boolean, modifier: Modifier = Modifier, glyph: GlimGlyphData? = null, enabled: Boolean = true, onClick: () -> Unit) {
    val c = GlimTheme.colors
    val ink = if (on) c.accentContrast else c.stoneText
    Row(
        modifier
            .heightIn(min = 40.dp)
            .tap(enabled, onClick = onClick)
            .semantics { selected = on }
            .alpha(if (enabled) 1f else 0.4f)
            .glimSurface(if (on) c.accent else c.stoneSurface2, glimOutline(c.shape.pill))
            .padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space3, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (glyph != null) GlimGlyph(glyph, size = 16.dp, color = ink)
        GlimText(text, weight = GlimType.medium, color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A way to go on, with what it leads to. */
class Choice<T>(val value: T, val name: String, val sub: String, val end: String? = null)

/** Two or three ways to go on, of which one is picked. */
@Composable
fun <T> Options(label: String, items: List<Choice<T>>, value: T, modifier: Modifier = Modifier, onChange: (T) -> Unit) = Column(
    modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = label },
    verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4),
) {
    val c = GlimTheme.colors
    for (item in items) {
        val on = item.value == value
        Row(
            Modifier
                .fillMaxWidth()
                .selectable(on, remember { MutableInteractionSource() }, indication = null, role = Role.RadioButton) { onChange(item.value) }
                .glimSurface(if (on) c.accentSoft else c.stoneSurface2, glimOutline(c.shape.control))
                .padding(horizontal = 14.dp, vertical = GlimMetrics.space6),
            horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space6),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(20.dp).glimSurface(if (on) c.accent else c.stoneTextMuted, glimOutline(10f)), contentAlignment = Alignment.Center) {
                Box(Modifier.size(if (on) 8.dp else 16.dp).glimSurface(if (on) c.accentContrast else c.stoneSurface2, glimOutline(8f)))
            }
            Column(Modifier.weight(1f)) {
                GlimText(item.name, weight = GlimType.strong)
                GlimText(item.sub, step = GlimTextStep.Subline, color = c.stoneTextSub)
            }
            if (item.end != null) Figure(item.end)
        }
    }
}

/** Three dots that take turns while the assistant thinks. */
@Composable
fun Typing(modifier: Modifier = Modifier) {
    val name = t("Thinking")
    val still = GlimTheme.motion.pace.pageMs == 0
    val beat = rememberInfiniteTransition("typing").animateFloat(0f, 1f, infiniteRepeatable(tween(1200, easing = LinearEasing), RepeatMode.Restart), "beat")
    Row(modifier.semantics { contentDescription = name }.padding(vertical = GlimMetrics.space3), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
        repeat(3) { i ->
            Box(
                Modifier
                    .graphicsLayer { alpha = if (still) 0.7f else 1f - 0.7f * abs(((beat.value - i / 6f + 1f) % 1f) * 2 - 1) }
                    .size(8.dp)
                    .glimSurface(GlimTheme.colors.stoneTextSub, glimOutline(4f)),
            )
        }
    }
}
