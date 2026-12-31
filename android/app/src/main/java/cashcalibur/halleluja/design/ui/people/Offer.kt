package cashcalibur.halleluja.design.ui.people

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme

/** Asks whether the person wants to see what somebody would like to show them, one account after the other. */
@Composable
fun OfferWindow(id: String) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    var at by rememberSaveable { mutableStateOf(id) }
    val offer = lasting(books.data.offers.find { it.account == at }, wait = busy.on) ?: return
    val from = books.data.people.find { it.id == offer.from }?.let(books::nameOf) ?: t("Someone")
    val account = named(offer.name)
    fun answer(agree: Boolean) = session.run {
        busy.run {
            if (session.tell(command("answerOffer", "account" to offer.account, "agree" to agree))) {
                session.say(if (agree) t("{account} is now among your accounts.", "account" to account) else t("All right, you won't see {account}.", "account" to account))
                session.books.data.offers.firstOrNull()?.let { at = it.account }
            }
        }
    }
    SheetFrame(
        t("Would you like to see this account?"),
        at = offer.account,
        foot = {
            Btn(t("No"), GlimGlyphs.close, enabled = !busy.on) { answer(false) }
            Btn(t("Yes"), GlimGlyphs.check, main = true, enabled = !busy.on) { answer(true) }
        },
    ) {
        Said(t("{person} would like to show you the account {account}. You then also see the transactions and contracts on it.", "person" to from, "account" to account))
        GlimText(t("{person} is told what you decide.", "person" to from), step = GlimTextStep.Subline, color = GlimTheme.colors.stoneTextMuted)
    }
}
