package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.logic.Role
import cashcalibur.halleluja.design.logic.Table
import cashcalibur.halleluja.design.logic.example
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs

private val Role.label: String
    get() = when (this) {
        Role.Day -> t("Date")
        Role.Amount -> t("Amount")
        Role.Name -> t("Name")
        Role.Purpose -> t("Reference")
        Role.Category -> t("Category")
    }

private val Role.question: String
    get() = when (this) {
        Role.Day -> t("Where is the date?")
        Role.Amount -> t("Where is the amount?")
        Role.Name -> t("Where is the name?")
        Role.Purpose -> t("Where is the reference?")
        Role.Category -> t("Where is the category?")
    }

private val Role.glyph: GlimGlyphData
    get() = when (this) {
        Role.Day -> GlimGlyphs.calendar
        Role.Amount -> Glyphs.wallet
        Role.Name -> GlimGlyphs.accounts
        Role.Purpose -> GlimGlyphs.note
        Role.Category -> Glyphs.pie
    }

private fun Table.nameOf(at: Int): String = columns[at].ifEmpty { t("Column {n}", "n" to at + 1) }

/** Asks which column holds what. The names of the columns come from the file. */
@Composable
internal fun AskColumns(table: Table, roles: List<Role>, busy: Boolean, back: () -> Unit, frame: Frame, onDone: (Map<Role, Int>) -> Unit) {
    var picked by remember { mutableStateOf(emptyMap<Role, Int>()) }
    var asked: Role? by remember { mutableStateOf(null) }
    val role = asked
    if (role != null) {
        val toList = { asked = null }
        frame(
            FrameParts(role.question, back = toList, foot = { BackBtn(toList) }) {
                Rows {
                    for (at in table.columns.indices) {
                        ListRow(table.nameOf(at), sub = table.example(at)?.let { t("such as {example}", "example" to it) }, plain = true, picked = picked[role] == at) {
                            picked = picked + (role to at)
                            toList()
                        }
                    }
                }
            },
        )
        return
    }
    val ready = roles.all { it.free || it in picked }
    frame(
        FrameParts(t("Which column is which?"), back = back, foot = { ForwardFoot(back, t("Continue"), GlimGlyphs.forward, ready, busy) { onDone(picked) } }) {
            Said(t("The names of the columns tell me nothing. Please show me what is where."))
            Rows {
                for (one in roles) {
                    val at = picked[one]
                    ListRow(
                        one.label,
                        sub = if (at != null) t("from “{column}”", "column" to table.nameOf(at)) else if (one.free) t("not in the file") else t("Choose a column"),
                        ask = at == null && !one.free,
                        tile = { Tile(one.glyph) },
                    ) { asked = one }
                }
            }
        },
    )
}
