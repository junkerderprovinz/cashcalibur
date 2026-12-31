package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentDataType
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDataType
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.currencyName
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthShort
import cashcalibur.halleluja.design.logic.plainAmount
import cashcalibur.halleluja.design.logic.two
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
import io.github.junkerderprovinz.glimstone.fieldSink
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.isLight

/** What a [Field] takes, which decides the keyboard. A [Secret] opens something elsewhere: it stays covered, and the phone is not offered to remember it. */
enum class Typed { Text, Name, Amount, Digits, Address, Password, NewPassword, Secret, Code }

private fun Typed.keys(last: Boolean) = KeyboardOptions(
    capitalization = if (this == Typed.Text) KeyboardCapitalization.Sentences else if (this == Typed.Name) KeyboardCapitalization.Words else KeyboardCapitalization.None,
    autoCorrectEnabled = this == Typed.Text,
    keyboardType = when (this) {
        Typed.Text, Typed.Name, Typed.Code -> KeyboardType.Text
        Typed.Amount -> KeyboardType.Decimal
        Typed.Digits -> KeyboardType.Number
        Typed.Address -> KeyboardType.Uri
        Typed.Password, Typed.NewPassword, Typed.Secret -> KeyboardType.Password
    },
    imeAction = if (last) ImeAction.Done else ImeAction.Next,
)

private val Typed.isPassword get() = this == Typed.Password || this == Typed.NewPassword

/**
 * A field whose name stands in it. Once something is typed the name moves to the end, so a filled one still says what
 * it is. Where its place says so already it needs no name at the end and is not [named]. [sub] is a line below what is
 * typed, [clean] drops what does not belong into the field and [onDone] takes the last key.
 */
@Composable
fun Field(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    glyph: GlimGlyphData? = null,
    hint: String = label,
    sub: String? = null,
    named: Boolean = true,
    typed: Typed = Typed.Text,
    lines: Int = 1,
    focus: Boolean = false,
    enabled: Boolean = true,
    clean: (String) -> String = { it },
    onDone: (() -> Unit)? = null,
    onLeave: () -> Unit = {},
) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val asked = remember { FocusRequester() }
    if (focus) LaunchedEffect(Unit) { asked.requestFocus() }
    var seen by remember { mutableStateOf(false) }
    var entered by remember { mutableStateOf(false) }
    val style = glimType(16.sp, GlimType.TRACKING_BODY, color = c.stoneText)
    BasicTextField(
        value,
        { onChange(clean(it)) },
        modifier
            .fillMaxWidth()
            .focusRequester(asked)
            .onFocusChanged {
                if (entered && !it.isFocused) onLeave()
                entered = it.isFocused
            }
            .alpha(if (enabled) 1f else 0.5f)
            .semantics {
                contentDescription = label
                if (typed == Typed.Password) contentType = ContentType.Password
                if (typed == Typed.NewPassword) contentType = ContentType.NewPassword
                if (typed == Typed.Secret) contentDataType = ContentDataType.None
            },
        enabled = enabled,
        textStyle = style,
        keyboardOptions = typed.keys(onDone != null),
        keyboardActions = KeyboardActions(onDone = { onDone?.invoke() }),
        singleLine = lines == 1,
        minLines = lines,
        maxLines = if (lines == 1) 1 else 10,
        visualTransformation = if (typed == Typed.Secret || typed.isPassword && !seen) PasswordVisualTransformation() else VisualTransformation.None,
        interactionSource = source,
        cursorBrush = SolidColor(c.accentInk),
    ) { inner ->
        Row(
            Modifier
                .glimSurface(if (!focused) c.fieldRest else if (c.isLight) c.accentSoft else c.fieldFocus, glimOutline(c.shape.control), c.fieldSink)
                .focusEdge(focused)
                .heightIn(min = 48.dp)
                .padding(start = 14.dp, end = if (typed.isPassword) 0.dp else 14.dp),
            horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space5),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (glyph != null) GlimGlyph(glyph, size = 18.dp, color = c.stoneTextSub)
            Box(Modifier.weight(1f).padding(vertical = if (lines == 1) 0.dp else GlimMetrics.space6)) {
                if (value.isEmpty()) BasicText(hint, style = style.copy(color = c.fieldPlaceholder), maxLines = lines, overflow = TextOverflow.Ellipsis)
                Column(Modifier.padding(vertical = if (sub == null) 0.dp else GlimMetrics.space3)) {
                    inner()
                    if (sub != null) GlimText(sub, step = GlimTextStep.Subline, color = c.stoneTextSub)
                }
            }
            if (value.isNotEmpty() && lines == 1 && named) GlimText(label, Modifier.widthIn(max = 140.dp), GlimTextStep.Subline, color = c.stoneTextMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (typed.isPassword) IconBtn(if (seen) t("Hide the password") else t("Show the password"), if (seen) GlimGlyphs.eyeOff else GlimGlyphs.eye, size = 18.dp) { seen = !seen }
        }
    }
}

@Composable
fun SearchField(label: String, value: String, modifier: Modifier = Modifier, hint: String = label, focus: Boolean = false, onChange: (String) -> Unit) =
    Field(label, value, onChange, modifier, GlimGlyphs.search, hint, focus = focus, onDone = {})

/** A row whose value is typed right where the others show theirs. */
@Composable
fun WriteRow(label: String, glyph: GlimGlyphData, hint: String, value: String, onChange: (String) -> Unit) {
    val asked = remember { FocusRequester() }
    val c = GlimTheme.colors
    val style = glimType(14.sp, GlimType.TRACKING_BODY, GlimType.medium, c.stoneText).copy(textAlign = TextAlign.End)
    Row(
        Modifier.fillMaxWidth().heightIn(min = App.look.density.row.dp).clickable(remember { MutableInteractionSource() }, indication = null) { asked.requestFocus() },
        horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space6),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Tile(glyph)
        GlimText(label, weight = GlimType.medium)
        BasicTextField(
            value,
            onChange,
            Modifier.weight(1f).focusRequester(asked).semantics { contentDescription = label },
            textStyle = style,
            keyboardOptions = Typed.Text.keys(last = true),
            singleLine = true,
            cursorBrush = SolidColor(c.accentInk),
        ) { inner ->
            Box(contentAlignment = Alignment.CenterEnd) {
                if (value.isEmpty()) BasicText(hint, style = style.copy(color = c.fieldPlaceholder), maxLines = 1, overflow = TextOverflow.Ellipsis)
                inner()
            }
        }
        GlimGlyph(GlimGlyphs.pencil, size = 14.dp, color = c.stoneTextMuted)
    }
}

private val NO_AMOUNT = Regex("""[^\d.,-]""")
@Composable
private fun Modifier.focusEdge(focused: Boolean): Modifier = GlimTheme.colors.let { c -> if (focused) border(2.dp, c.accentInk, glimOutline(c.shape.control)) else this }

private val INNER_MINUS = Regex("(?!^)-")

/** Keeps what belongs to an amount. An overdrawn account starts with a minus. */
fun euroInput(typed: String): String = typed.replace('\u2212', '-').replace(NO_AMOUNT, "").replace(INNER_MINUS, "")
fun amountOnly(typed: String): String = euroInput(typed).replace("-", "")

/** The one amount a window asks for, in large figures in its middle. It is read out as [spoken]. */
@Composable
fun AmountInput(label: String, value: String, modifier: Modifier = Modifier, placeholder: String = plainAmount(0), focus: Boolean = false, clean: (String) -> String = ::amountOnly, spoken: String = "$label in ${currencyName()}", onDone: (() -> Unit)? = null, onChange: (String) -> Unit) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val asked = remember { FocusRequester() }
    if (focus) LaunchedEffect(Unit) { asked.requestFocus() }
    val style = glimType(40.sp, -0.03f, GlimType.strong, c.stoneText).copy(fontFeatureSettings = "tnum")
    Row(
        modifier.fillMaxWidth().focusEdge(focused).clickable(remember { MutableInteractionSource() }, indication = null) { asked.requestFocus() }.padding(vertical = GlimMetrics.space4),
        horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicTextField(
            value,
            { onChange(clean(it)) },
            Modifier.weight(1f, fill = false).width(IntrinsicSize.Min).focusRequester(asked).semantics { contentDescription = spoken },
            textStyle = style,
            keyboardOptions = Typed.Amount.keys(last = true),
            keyboardActions = KeyboardActions(onDone = { onDone?.invoke() }),
            singleLine = true,
            interactionSource = source,
            cursorBrush = SolidColor(c.accentInk),
        ) { inner ->
            Box(Modifier.width(IntrinsicSize.Max)) {
                if (value.isEmpty()) BasicText(placeholder, style = style.copy(color = c.stoneTextMuted), softWrap = false)
                inner()
            }
        }
        BasicText(currencySign(), style = style.copy(color = c.stoneTextSub))
    }
}

private const val FIRST_YEAR = 2005

/** A month out of the years between [first] and [last]. */
@Composable
fun MonthPick(value: String, modifier: Modifier = Modifier, first: String = "$FIRST_YEAR-01", last: String = Now.month, onPick: (String) -> Unit) = Column(modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space2), Alignment.CenterHorizontally) {
    var year by rememberSaveable { mutableIntStateOf(value.take(4).toInt()) }
    val c = GlimTheme.colors
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconBtn(t("Previous year"), GlimGlyphs.back, size = 18.dp, enabled = year > first.take(4).toInt()) { year-- }
        Figure(year.toString(), Modifier.widthIn(min = 56.dp), 15.sp, GlimType.strong, align = TextAlign.Center)
        IconBtn(t("Next year"), GlimGlyphs.forward, size = 18.dp, enabled = year < last.take(4).toInt()) { year++ }
    }
    for (row in (1..12).chunked(6)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space2)) {
            for (nr in row) {
                val month = "$year-${two(nr)}"
                val on = month == value
                val name = monthName(month)
                Box(
                    Modifier
                        .weight(1f)
                        .heightIn(min = 44.dp)
                        .tap(month in first..last, name = name) { onPick(month) }
                        .semantics { selected = on }
                        .alpha(if (month in first..last) 1f else 0.38f)
                        .glimSurface(if (on) c.accent else c.stoneSurface2, glimOutline(c.shape.control)),
                    contentAlignment = Alignment.Center,
                ) { GlimText(monthShort(month), step = GlimTextStep.Subline, weight = GlimType.medium, color = if (on) c.accentContrast else c.stoneText) }
            }
        }
    }
}

/** Chips in one line, which is moved sideways where it is too long. */
@Composable
fun ChipLine(modifier: Modifier = Modifier, content: @Composable () -> Unit) =
    Row(modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) { content() }
