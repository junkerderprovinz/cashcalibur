package cashcalibur.halleluja.design.ui.settings

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.SheetFrame
import io.github.junkerderprovinz.glimstone.GlimGlyphData

@Composable
fun SettingsPage(id: String?) = Paged {}

@Composable
fun NewsWindow() = SheetFrame("News") {}

@Composable
fun WidgetWindow() = SheetFrame("Widget") {}

@Composable
fun BackupsWindow() = SheetFrame("Backups") {}

@Composable
fun UnlockWindow(from: String, isFile: Boolean) = SheetFrame("Unlock") {}

@Composable
fun CodesWindow(had: Boolean, renewable: Boolean, renewed: Boolean) = SheetFrame("Codes") {}

/** The name of a page of the settings, or null where there is none by this [id]. */
fun settingName(id: String): String? = null

fun settingGlyph(id: String): GlimGlyphData? = null
