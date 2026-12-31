package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Category
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.ask
import cashcalibur.halleluja.design.data.enter
import cashcalibur.halleluja.design.data.explain
import cashcalibur.halleluja.design.logic.Answer
import cashcalibur.halleluja.design.logic.AnswerRow
import cashcalibur.halleluja.design.logic.Draft
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Turn
import cashcalibur.halleluja.design.logic.asOrder
import cashcalibur.halleluja.design.logic.done
import cashcalibur.halleluja.design.logic.lastOf
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthRange
import cashcalibur.halleluja.design.logic.ownRange
import cashcalibur.halleluja.design.logic.question
import cashcalibur.halleluja.design.logic.questions
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.Blank
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Chip
import cashcalibur.halleluja.design.ui.ChipLine
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberDictation
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.accentInk
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.nested

@Composable
fun AskPage() {
    val session = App.session
    val data = App.books.data
    if (data.ki.on) {
        Chat()
    } else {
        Paged {
            Blank(t("Here you can ask about your finances"), picture = { KiSign() }) {
                Btn(if (data.person.owner) t("Set up AI") else t("Turn on AI"), Glyphs.ki, main = true) { session.view.go(Page.Settings, "ki") }
            }
        }
    }
}

@Composable
private fun KiSign() = GlimTheme.colors.let { c ->
    Box(Modifier.size(56.dp).glimSurface(c.accentSoft, glimOutline(c.shape.nested)), contentAlignment = Alignment.Center) { GlimGlyph(Glyphs.ki, size = 24.dp, color = c.accentInk) }
}

/** What was asked and answered, with the field for the next question at the foot of the page. */
@Composable
private fun Chat() {
    val session = App.session
    val talk = session.view.talk
    val ki = App.books.data.ki
    var text by rememberSaveable { mutableStateOf("") }
    val busy = talk.lastOrNull()?.let { it.answer == null } == true
    val list = rememberLazyListState()
    LaunchedEffect(talk) { if (talk.isNotEmpty()) list.scrollToItem(talk.lastIndex, Int.MAX_VALUE / 2) }
    fun say(typed: String) {
        val question = typed.trim()
        if (question.isEmpty() || busy) return
        text = ""
        session.run { session.ask(question) }
    }
    val dictate = rememberDictation(::say)
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 640.dp).fillMaxSize().padding(start = 12.dp, end = 12.dp, bottom = 12.dp), Arrangement.spacedBy(GlimMetrics.space5)) {
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), list, PaddingValues(GlimMetrics.space2), verticalArrangement = Arrangement.spacedBy(GlimMetrics.space6)) {
                if (talk.isEmpty()) item { Box(Modifier.fillParentMaxSize(), contentAlignment = Alignment.Center) { Blank(t("What would you like to know?"), picture = { KiSign() }) } }
                items(talk) { TurnView(it) }
            }
            val ideas = questions().filter { idea -> talk.none { it.question == idea } && (ki.entry || asOrder(idea) != idea) }
            if (ideas.isNotEmpty()) ChipLine { for (idea in ideas) Chip(idea, on = false, enabled = !busy) { say(idea) } }
            Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4), verticalAlignment = Alignment.CenterVertically) {
                Field(t("Your question"), text, { text = it }, Modifier.weight(1f), hint = t("Ask something about your money"), onDone = { say(text) })
                if (dictate != null) IconBtn(t("Speak"), Glyphs.mic, enabled = !busy, boxed = true, onClick = dictate)
                IconBtn(t("Ask"), Glyphs.send, size = 18.dp, enabled = text.isNotBlank() && !busy, boxed = true) { say(text) }
            }
        }
    }
}

@Composable
private fun TurnView(turn: Turn) = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space6)) {
    val c = GlimTheme.colors
    val shape = glimOutline(c.shape.card)
    Box(Modifier.align(Alignment.End).fillMaxWidth(0.8f), contentAlignment = Alignment.CenterEnd) {
        BasicText(
            turn.question,
            Modifier.glimSurface(c.accent, shape).padding(horizontal = 14.dp, vertical = 10.dp),
            glimType(15.sp, GlimType.TRACKING_BODY, color = c.accentContrast).copy(lineHeight = 22.sp),
        )
    }
    Column(
        Modifier.fillMaxWidth().glimSurface(c.stoneSurface, shape, GlimTheme.lighting.raised).semantics { liveRegion = LiveRegionMode.Polite }.padding(GlimMetrics.space8),
        Arrangement.spacedBy(GlimMetrics.space5),
    ) {
        if (turn.answer == null) {
            Typing()
        } else {
            AnswerBody(turn.answer)
            if (turn.answer.entry != null) Entering(turn, turn.answer.entry)
        }
    }
}

/** A booking the assistant has understood, and the button that adds it. */
@Composable
private fun ColumnScope.Entering(turn: Turn, entry: Draft) {
    val session = App.session
    val busy = rememberBusy()
    ListRow(
        entry.name,
        sub = named(entry.sub ?: entry.category ?: NO_CATEGORY),
        value = signed(entry.amount),
        tile = { CategoryTile(entry.category, entry.sub) },
        onClick = turn.done?.let { { session.open(Sheet.BookingCard(it)) } },
    )
    if (turn.done == null) {
        Btn(t("Add"), GlimGlyphs.check, Modifier.align(Alignment.End), main = true, enabled = !busy.on, busy = busy.on) { session.run { busy.run { session.enter(turn, entry) } } }
    } else {
        Note(t("It's added."), tone = GlimNoticeTone.Ok)
    }
}

/** What was said, the figures it rests on and where they come from. A category leads to its page in the time it is about, which is [month] where the answer names none. */
@Composable
internal fun AnswerBody(answer: Answer, month: String = Now.month) {
    val session = App.session
    fun follow(row: AnswerRow) {
        session.view.range = if (row.since != null) ownRange("${row.since}-01", lastOf(Now.month)) else monthRange(row.month ?: month)
        session.view.focus = null
        session.view.go(Page.Category, row.category)
    }
    Said(answer.text)
    if (answer.rows.isNotEmpty()) {
        Rows {
            for (row in answer.rows) {
                ListRow(row.name, value = row.value, tile = row.category?.let { { CategoryTile(it) } }, onClick = if (row.category == null) null else ({ follow(row) }))
            }
        }
    }
    Aside(answer.from)
}

/** A month in the words of the assistant, or in those of the app while there is no answer. */
@Composable
fun KiMonthWindow(month: String) {
    val session = App.session
    var answer: Answer? by remember { mutableStateOf(null) }
    LaunchedEffect(month) { answer = session.explain(month) }
    SheetFrame(
        t("Your {month}", "month" to monthName(month)),
        foot = {
            Shut()
            if (App.books.data.ki.ask) Btn(t("Ask something"), Glyphs.ki, main = true) { session.view.go(Page.Questions) }
        },
    ) { answer?.let { AnswerBody(it, month) } ?: Typing() }
}
