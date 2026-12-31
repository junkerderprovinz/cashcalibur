package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Notice
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Span
import cashcalibur.halleluja.design.logic.firstDebit
import cashcalibur.halleluja.design.logic.readNotice
import cashcalibur.halleluja.design.logic.reminderLine
import cashcalibur.halleluja.design.logic.reminderOf
import cashcalibur.halleluja.design.logic.spellNotice
import cashcalibur.halleluja.design.logic.spellPeriod
import cashcalibur.halleluja.design.logic.termsLine
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.DateWheels
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Option
import cashcalibur.halleluja.design.ui.PeriodPick
import cashcalibur.halleluja.design.ui.Select
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.YearDayWheels
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics

@Composable
private fun beforeName(period: String) = when (period) {
    "7" -> t("1 week before")
    "14" -> t("2 weeks before")
    "1m" -> t("1 month before")
    else -> t("2 months before")
}

@Composable
private fun afterName(period: String) = when (period) {
    "1m" -> t("In 1 month")
    "3m" -> t("In 3 months")
    "6m" -> t("In 6 months")
    else -> t("In 12 months")
}

/** When the reminder to cancel comes. A time of the person's own is told by the sign before it. */
@Composable
internal fun ReminderPick(c: Contract, onPick: (String) -> Unit) = Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
    val r = reminderOf(c)
    val sign = if (r.by != null) "-" else "+"
    key(sign) {
        PeriodPick(
            if (r.by != null) t("How long before that the reminder comes") else t("How soon the reminder comes"),
            r.choices.map { it to if (r.by != null) beforeName(it) else afterName(it) },
            r.at.removePrefix(sign),
            listOf(Span.Weeks, Span.Days, Span.Months),
            glyph = GlimGlyphs.notifications,
            later = true,
        ) { period, own -> onPick(if (own) "$sign$period" else period) }
    }
    Aside(reminderLine(c), Modifier.announced())
}

private const val NONE = "0m"
private val TERMS = listOf("1m", "3m", "6m", "12m", "18m", "24m", "36m")
private val AHEAD = listOf("2w", "4w", "1m", "2m", "3m", "6m", "12m")
private const val YEAR_END = "12-31"

/** The end that stands for a day of the year, which is then picked. */
private const val ON_A_DAY = "day"

private fun periods(none: String, list: List<String>) = listOf(NONE to none) + list.map { it to spellPeriod(it) }

/** How long a contract runs at least, how long before its end it has to be cancelled, and when it can end afterwards. */
@Composable
fun NoticeWindow(id: String) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val c = lasting(books.data.contracts.find { it.id == id }) ?: return
    val stored = remember { c.notice }
    val known = remember { readNotice(stored) }
    val fixed = known?.end?.takeIf { '-' in it }
    val begun = remember { c.start ?: books.firstDebit(c) }
    var term by rememberSaveable { mutableIntStateOf(c.term ?: 0) }
    var start by rememberSaveable { mutableStateOf(begun) }
    var guessed by rememberSaveable { mutableStateOf(c.start == null) }
    var ahead by rememberSaveable { mutableStateOf(known?.ahead ?: "1m") }
    var end by rememberSaveable { mutableStateOf(if (fixed != null) ON_A_DAY else known?.end ?: "any") }
    var day by rememberSaveable { mutableStateOf(fixed ?: YEAR_END) }
    fun terms(c: Contract) = c.copy(
        notice = spellNotice(Notice(ahead, if (end == ON_A_DAY) day else end)),
        term = term.takeIf { it > 0 },
        start = if (term > 0) start else c.start,
    )
    val leave = { session.open(Sheet.ContractCard(id)) }
    SheetFrame(
        t("Term and cancellation"),
        back = leave,
        foot = {
            Btn(t("Cancel"), GlimGlyphs.close, onClick = leave)
            Btn(t("Save"), GlimGlyphs.save, main = true, enabled = !busy.on, busy = busy.on) { session.run { busy.run { if (session.patchContract(id, ::terms)) leave() } } }
        },
    ) {
        if (stored.isNotEmpty() && known == null) Aside(t("So far it says: {text}", "text" to stored))
        Asked(t("Minimum term")) { PeriodPick(it, periods(t("None"), TERMS), "${term}m", listOf(Span.Months)) { period, _ -> term = period.dropLast(1).toInt() } }
        if (term > 0) {
            DateWheels(t("Start"), start, maxOf("${Now.year.toInt() + 2}-$YEAR_END", begun), first = minOf(books.longAgo, begun)) {
                guessed = false
                start = it
            }
            if (guessed) Aside(t("Estimated from the first debit. You can find the exact day in your contract."))
        }
        Asked(t("Notice period")) { PeriodPick(it, periods(t("No notice period"), AHEAD), ahead, listOf(Span.Months, Span.Weeks, Span.Days)) { period, _ -> ahead = period } }
        Asked(if (term > 0) t("When it can end after that") else t("When it can end")) { name ->
            val ends = listOf("any" to t("At any time"), "month" to t("At the end of a month"), "year" to t("At the end of a year"), ON_A_DAY to t("On a fixed day"))
            Select(name, ends.map { (value, label) -> Option(value, label, GlimGlyphs.calendar) }, end) { end = it }
            if (end == ON_A_DAY) YearDayWheels(name, day) { day = it }
        }
        Note(termsLine(terms(c)), Modifier.announced())
    }
}

/** A choice under its [name]. */
@Composable
private fun Asked(name: String, choice: @Composable (String) -> Unit) = Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
    Cap(name)
    choice(name)
}
