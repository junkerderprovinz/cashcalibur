package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Position
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.balanceToday
import cashcalibur.halleluja.design.logic.cents
import cashcalibur.halleluja.design.logic.currencyName
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.number
import cashcalibur.halleluja.design.logic.plainAmount
import cashcalibur.halleluja.design.logic.price
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.AmountInput
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.Figure
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.euroInput
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimType

/** Sets the balance to what is really there. The difference becomes a booking, so the days before stay right. */
@Composable
fun BalanceWindow(id: String) {
    val session = App.session
    val books = App.books
    val a = lasting(books.account(id)) ?: return
    val balance = books.balanceToday(a)
    var typed by rememberSaveable { mutableStateOf("") }
    val busy = rememberBusy()
    val now = if (typed.isEmpty()) null else toCents(typed)
    val more = (now ?: balance) - balance
    val save: () -> Unit = {
        val text = t("{name} is now at {sum}.", "name" to named(a.name), "sum" to money(now ?: balance))
        session.run {
            if (busy.run { session.tell(command("balance", "account" to a.id, "balance" to now)) }) {
                session.close()
                session.say(text)
            }
        }
    }
    SheetFrame(
        t("Correct the balance"),
        hint = t("The difference shows up as a correction among the transactions and doesn't count as spending."),
        foot = { SaveFoot(t("Apply"), GlimGlyphs.check, more != 0L, busy.on, save) },
    ) {
        val label = t("What's really in it, in {currency}", "currency" to currencyName())
        AmountInput(label, typed, placeholder = plainAmount(if (Now.hide) 0 else balance), focus = true, clean = ::euroInput, spoken = label, onDone = if (more == 0L) null else save) { typed = it }
        Said(
            if (more == 0L) t("So far {sum}", "sum" to money(balance)) else if (more < 0) t("{sum} less than before", "sum" to money(-more)) else t("{sum} more than before", "sum" to money(more)),
            Modifier.fillMaxWidth(),
            TextAlign.Center,
        )
    }
}

/** What was gained with some shares since they were bought, where their price of then is known. */
internal fun gained(p: Position): String? = p.paid?.let { t("{sum} since you bought it", "sum" to signed(cents((p.price - it) * p.pieces))) }

@Composable
fun PositionWindow(id: String) {
    val p = lasting(App.books.data.positions.find { it.id == id }) ?: return
    SheetFrame(p.name) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Figure(money(cents(p.pieces * p.price)), size = 36.sp, weight = GlimType.strong)
            if (p.pieces != 0.0) gained(p)?.let { Said(it) }
        }
        Facts(
            listOfNotNull(
                Fact(t("Units"), number(p.pieces, 6)),
                Fact(t("Price"), price(p.price)),
                p.paid?.let { Fact(t("Purchase price"), price(it)) },
                Fact("ISIN", p.isin),
            ),
        )
    }
}
