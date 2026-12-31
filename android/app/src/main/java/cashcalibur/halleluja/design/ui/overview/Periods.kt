package cashcalibur.halleluja.design.ui.overview

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.logic.Reach
import cashcalibur.halleluja.design.logic.course
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.monthRange
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.ownRange
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.MonthSteps
import cashcalibur.halleluja.design.ui.Option
import cashcalibur.halleluja.design.ui.RangeWheels
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.Select
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs

private fun Session.show(r: Range) {
    view.range = r
    view.focus = null
}

/** The running month has an entry of its own, whichever way it was picked. */
private const val NOW = "now"
private const val ASK = "ask"
private val STRETCHES = listOf(Reach.Six, Reach.Twelve, Reach.TwentyFour)

/** Picks what is added up. A stretch of the person's own keeps its way back to the wheels. */
@Composable
fun PeriodSelect() {
    val session = App.session
    val books = App.books
    val r = session.view.shownRange
    val own = r.reach == Reach.Own
    val entries = listOfNotNull(
        NOW to t("This month"),
        if (r.month != null && !r.running) r.reach.name to nameOf(r) else null,
    ) + STRETCHES.map { it.name to nameOf(books.last(it)) } + listOfNotNull(
        if (own) r.reach.name to t("Custom") else null,
        ASK to if (own) t("Change period") else t("Custom period"),
    )
    Select(t("Period"), entries.map { (value, name) -> Option(value, name, GlimGlyphs.calendar) }, if (r.running) NOW else r.reach.name) { picked ->
        when (picked) {
            NOW -> session.show(monthRange(Now.month))
            ASK -> session.open(Sheet.Range)
            else -> STRETCHES.find { it.name == picked }?.let { session.show(books.last(it)) }
        }
    }
}

@Composable
fun RangeWindow() {
    val session = App.session
    val shown = session.view.shownRange
    var from by rememberSaveable { mutableStateOf(shown.from) }
    var to by rememberSaveable { mutableStateOf(minOf(shown.to, Now.today)) }
    SheetFrame(t("Custom period"), foot = {
        SaveFoot(t("Apply"), GlimGlyphs.check) {
            session.show(ownRange(from, to))
            session.close()
        }
    }) {
        RangeWheels(from, to) { a, b ->
            from = a
            to = b
        }
    }
}

/** One month back or forth, or null for any other stretch of time. */
fun monthSteps(r: Range, session: Session): MonthSteps? {
    val month = r.month ?: return null
    val history = session.books.history
    val at = history.indexOf(month)
    fun to(i: Int) = history.getOrNull(i)?.let { { session.show(monthRange(it)) } }
    return MonthSteps(monthName(month), to(at - 1), to(at + 1))
}

/** The day under the finger, which goes back to the last one when other days are shown. */
class DayPick(val at: Int, val last: Int, val day: String, val pick: (Int) -> Unit)

@Composable
fun rememberDay(r: Range): DayPick {
    val last = App.books.course(r, emptyList()).lastIndex
    var picked: Int? by rememberSaveable(r.from, r.to) { mutableStateOf(null) }
    val at = (picked ?: last).coerceIn(0, last.coerceAtLeast(0))
    return DayPick(at, last, r.days[at]) { picked = it }
}
