package cashcalibur.halleluja.design.ui.settings

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.data.Contract
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.SheetFrame
import io.github.junkerderprovinz.glimstone.GlimGlyphData

@Composable
fun SettingsPage(id: String?) = Paged {}

@Composable
fun PotPage() = Paged {}

@Composable
fun NewsWindow() = SheetFrame("News") {}

@Composable
fun WidgetWindow() = SheetFrame("Widget") {}

@Composable
fun InviteWindow() = SheetFrame("Invite") {}

@Composable
fun PersonWindow(id: String) = SheetFrame("PersonCard") {}

@Composable
fun OfferWindow(id: String) = SheetFrame("OfferCard") {}

@Composable
fun SettleWindow(from: String, to: String) = SheetFrame("Settle") {}

@Composable
fun SettledWindow(id: String) = SheetFrame("Settled") {}

@Composable
fun SharedWindow(id: String) = SheetFrame("Shared") {}

@Composable
fun BackupsWindow() = SheetFrame("Backups") {}

@Composable
fun UnlockWindow(from: String, isFile: Boolean) = SheetFrame("Unlock") {}

@Composable
fun CodesWindow(had: Boolean, renewable: Boolean, renewed: Boolean) = SheetFrame("Codes") {}

/** The name of a page of the settings, or null where there is none by this [id]. */
fun settingName(id: String): String? = null

fun settingGlyph(id: String): GlimGlyphData? = null

/** Says in the window of a booking who bears it, where that can be shared. */
@Composable
fun PotRow(b: Booking, onClick: () -> Unit) = Unit

/** The step in a booking's window that says who bears it. */
@Composable
fun potStep(b: Booking, onDone: () -> Unit): FrameParts = FrameParts("pot") {}

@Composable
fun ContractPotRow(c: Contract) = Unit

/** What people owe each other, for the overview. */
@Composable
fun PotCard() = Unit
