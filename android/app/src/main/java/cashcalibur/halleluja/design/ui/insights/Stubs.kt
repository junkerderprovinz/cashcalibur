package cashcalibur.halleluja.design.ui.insights

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Project
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Range
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.SheetFrame

@Composable
fun InsightsPage() = Paged {}

@Composable
fun CategoryPage(name: String) = Paged {}

@Composable
fun ProjectsPage() = Paged {}

@Composable
fun ProjectPage(id: String) = Paged {}

@Composable
fun AskPage() = Paged {}

@Composable
fun SearchPage() = Paged {}

@Composable
fun YearPage() = Paged {}

@Composable
fun RangeWindow() = SheetFrame("Range") {}

@Composable
fun KiMonthWindow(month: String) = SheetFrame("KiMonth") {}

@Composable
fun KiConnectWindow(edit: Boolean) = SheetFrame("KiConnect") {}

@Composable
fun ProjectWindow(id: String?) = SheetFrame("ProjectEdit") {}

@Composable
fun CollectWindow(id: String) = SheetFrame("Collect") {}

@Composable
fun TaxWindow() = SheetFrame("Tax") {}

/** The step in a booking's window that says which collection it belongs to. */
@Composable
fun projectStep(b: Booking, onDone: () -> Unit): FrameParts = FrameParts("project") {}

@Composable
fun ProjectRow(p: Project) = Unit

/** Goes to the page of a category, or to the bookings that have none, for the days of [r]. */
fun Session.toCategory(name: String?, r: Range) = Unit

/** The service that answers for the assistant, while one is connected. */
@Composable
fun KiRow() = Unit
