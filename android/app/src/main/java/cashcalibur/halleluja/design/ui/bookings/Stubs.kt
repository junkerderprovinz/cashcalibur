package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.data.Crossing
import cashcalibur.halleluja.design.data.Hit
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.SheetFrame

@Composable
fun BookingsPage() = Paged {}

@Composable
fun FreeWindow() = SheetFrame("Free") {}

@Composable
fun ComingWindow(id: String) = SheetFrame("Coming") {}

@Composable
fun AddWindow(monthly: Boolean, account: String?) = SheetFrame("Add") {}

@Composable
fun BookingWindow(id: String) = SheetFrame("BookingCard") {}

@Composable
fun FilterWindow() = SheetFrame("Filter") {}

@Composable
fun BulkWindow() = SheetFrame("Bulk") {}

@Composable
fun CategoryWindow(id: String?, assign: String?) = SheetFrame("CategoryEdit") {}

@Composable
fun SortInWindow(id: String, hits: List<Hit>) = SheetFrame("SortIn") {}

@Composable
fun LimitWindow(id: String) = SheetFrame("Limit") {}

@Composable
fun RuleWindow(id: String?) = SheetFrame("RuleEdit") {}

/** Asks whether payments onto an account that somebody else holds are spending or transfers. */
@Composable
fun CrossingAsk(c: Crossing) = Unit

/** The page of the settings with the categories. */
@Composable
fun Categories() = Unit

/** The page of the settings with the rules. */
@Composable
fun Rules() = Unit
