package cashcalibur.halleluja.design.ui.overview

import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.ui.MonthSteps
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.SheetFrame

@Composable
fun OverviewPage() = Paged {}

@Composable
fun CardsWindow() = SheetFrame("Cards") {}

/** What the shares of one depot have paid out this year. */
@Composable
fun Dividends(a: Account) = Unit

/** Picks what is added up. */
@Composable
fun PeriodSelect() = Unit

/** One month back or forth, or null for any other stretch of time. */
fun monthSteps(r: Range, session: Session): MonthSteps? = null

/** The day under the finger, which goes back to the last one when other days are shown. */
class DayPick(val at: Int, val last: Int, val day: String, val pick: (Int) -> Unit)

@Composable
fun rememberDay(r: Range): DayPick = DayPick(0, 0, r.from) {}

/** One line of a [MonthLine]: what [of] comes to in a month. */
class Series(val name: String, val quiet: Boolean = false, val of: (Range) -> Long)

/** Months as a line, of which the point picks one. */
@Composable
fun MonthLine(series: List<Series>, tint: Color? = null, limit: Long? = null, limitName: String? = null) = Unit

/** The days of a short stretch, adding up, against what is [usual] by then. */
@Composable
fun DayLine(range: Range, list: List<Booking>, at: Int, onPick: (Int) -> Unit, sign: Int = -1, usual: List<Long>? = null, tint: Color? = null, limit: Long? = null) = Unit

/** The figure of [me], happy about the picture [art] beside it. */
@Composable
fun Glad(me: Person, art: String, leaps: Boolean) = Unit
