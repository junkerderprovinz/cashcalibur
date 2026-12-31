package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.others
import cashcalibur.halleluja.design.logic.serviceOf
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.insights.KiRow
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics

@Composable
internal fun Assistant() = if (App.books.data.person.owner) OwnAssistant() else LentAssistant()

private fun whatItIs() = t("An AI explains your figures, categorises transactions and answers questions. Everything else works the same without it.")

@Composable
private fun UseSwitch(on: Boolean, onChange: (Boolean) -> Unit) = SwitchRow(t("Use AI"), on, tile = { ArtTile("c-ki") }, onChange = onChange)

@Composable
private fun OwnAssistant() {
    val session = App.session
    val ki = App.books.data.ki
    val set = { what: String -> { on: Boolean -> session.run { session.tellConfirmed(command("ki", "patch" to jsonOf(mapOf(what to on)))) }; Unit } }
    if (ki.service == null) {
        Card(t("Assistant"), place = 4) { Said(whatItIs()) }
    } else {
        Card(t("Connected"), if (App.books.others.isEmpty()) null else t("It only learns about the accounts of the others once they switch it on for themselves."), 0) {
            KiRow()
            UseSwitch(ki.on, set("on"))
        }
    }
    if (ki.on) {
        val heard = t("When you dictate, your phone often sends the recording to the maker of its speech recognition, who turns it into text.")
        Card(t("What it does"), "${t("It can't transfer any money. It writes notes right away and only suggests everything else.")} $heard", 1) {
            Rows {
                Skill(t("Explain the month"), "z-kalender", ki.review, set("review"))
                Skill(t("Answer questions"), "z-fragezeichen", ki.ask, set("ask"))
                Skill(t("Categorise transactions"), "b-ordner", ki.sort, set("sort"))
                Skill(t("Write notes"), "j-hefte", ki.notes, set("notes"))
                Skill(t("Read receipts"), "beleg", ki.receipts, set("receipts"))
                Skill(t("Point out anything unusual"), "z-megafon", ki.finds, set("finds"))
                Skill(t("Suggest ways to save"), "z-sparferkel", ki.saving, set("saving"))
                Skill(t("Dictate transactions"), "b-mikrofon", ki.entry, set("entry"))
            }
        }
    }
    Btn(if (ki.service == null) t("Connect an AI") else t("Connect another AI"), GlimGlyphs.add, main = ki.service == null, wide = true) { session.open(Sheet.KiConnect()) }
}

@Composable
private fun Skill(name: String, art: String, on: Boolean, onChange: (Boolean) -> Unit) = SwitchRow(name, on, tile = { ArtTile(art) }, onChange = onChange)

/** What somebody who was invited decides about the assistant of the owner. */
@Composable
private fun LentAssistant() {
    val session = App.session
    val ki = App.books.data.ki
    val offered = ki.offered == true
    val reader = serviceOf(ki.service)?.reader
    val goes = if (reader == null) t("Your transactions go to the AI server you all use here.") else t("Your transactions go to {reader} for this.", "reader" to reader)
    val hint = "$goes ${t("While the switch is off, it learns nothing about your accounts, not even through the people you share them with.")}"
    Card(t("Assistant"), hint.takeIf { offered }, 4) {
        Said(whatItIs())
        if (offered) {
            UseSwitch(ki.on) { on -> session.run { session.tell(command("assist", "on" to on)) } }
        } else {
            Said(t("No AI is switched on here right now. It's best to ask whoever set up CashCalibur."), Modifier.padding(top = GlimMetrics.space6))
        }
    }
}
