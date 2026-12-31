package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Landed
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.landed
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Screen
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone

private const val DIGITS = 6

/** Asks for the code of the page a bank has led to, before its accounts come in. */
@Composable
fun ConfirmBank(bank: String) {
    val session = App.session
    var code by remember { mutableStateOf("") }
    var wrong: String? by remember { mutableStateOf(null) }
    val busy = rememberBusy()
    val go: () -> Unit = { session.run { wrong = busy.run { session.consent.confirm(code) } } }
    val ready = code.length == DIGITS
    Screen(
        t("Connect {bank}?", "bank" to bank.ifEmpty { t("your bank") }),
        glyph = GlimGlyphs.link,
        foot = {
            Btn(t("Connect"), GlimGlyphs.link, main = true, wide = true, enabled = ready, busy = busy.on, onClick = go)
            Btn(t("Don't connect"), GlimGlyphs.close, wide = true, enabled = !busy.on, onClick = session.consent::drop)
        },
    ) {
        Said(t("A page opened after you agreed at your bank. Enter the code from that page here. If there's none, tap Connect over there."), align = TextAlign.Center)
        Field(
            t("Code"),
            code,
            {
                code = it
                wrong = null
            },
            typed = Typed.Digits,
            focus = true,
            clean = { typed -> typed.filter { it in '0'..'9' }.take(DIGITS) },
            onDone = if (ready && !busy.on) go else null,
        )
        wrong?.let { Note(sentence(it), tone = GlimNoticeTone.Warn) }
    }
}

/** The bank that was just allowed, if it is here. */
internal val Session.allowed: String? get() = books.data.banks.find { it.name == consent.cameBack?.bank }?.name

/** The questions about what that bank has brought, where there are any. */
internal val Session.landing: Landed? get() = allowed?.let { books.landed(it, consent.cameBack?.known?.toLong()) }

/** Tells how it went at the bank. The first start does that in steps of its own. */
fun Session.tellOfBank() {
    val back = consent.news() ?: return
    if (back.trouble != null) say(sentence(back.trouble))
    val bank = allowed
    if (back.trouble != null || bank == null || books.data.categories.isEmpty()) return
    val asks = landing
    if (asks == null) {
        connected(bank)
    } else {
        view.go(Page.Accounts)
        open(Sheet.Connect(landed = asks))
    }
}
