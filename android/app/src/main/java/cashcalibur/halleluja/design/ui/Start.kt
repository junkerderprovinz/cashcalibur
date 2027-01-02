package cashcalibur.halleluja.design.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.data.INCOME
import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Entry
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.accounts.ConnectSteps
import cashcalibur.halleluja.design.ui.accounts.allowed
import cashcalibur.halleluja.design.ui.accounts.landing
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimButtonRow
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import kotlinx.serialization.json.encodeToJsonElement

private enum class Ask { Hello, Bank, Found, Life, Ki }

/** What an empty server asks before there is anything to show. */
@Composable
fun StartPage() {
    val session = App.session
    val catalog = App.phone.catalog
    val books = App.books
    var step by rememberSaveable { mutableStateOf(firstAsk(session)) }
    var life by rememberSaveable { mutableStateOf(emptySet<String>()) }
    var bank by rememberSaveable { mutableStateOf(session.allowed.orEmpty()) }
    var busy by remember { mutableStateOf(false) }
    fun run(what: suspend () -> Unit) {
        busy = true
        session.run {
            what()
            busy = false
        }
    }
    when (step) {
        Ask.Hello -> Screen(
            t("See at a glance what you can still spend."),
            logo = true,
            foot = {
                Btn(t("Connect a bank"), GlimGlyphs.link, main = true, wide = true) { step = Ask.Bank }
                Btn(t("Start without a bank"), GlimGlyphs.forward, wide = true) { step = Ask.Life }
            },
        ) { Said(t("Connect your bank and the app does the rest. It only reads and never transfers anything."), align = TextAlign.Center) }

        Ask.Bank -> ConnectSteps(null, null, session.landing, { name ->
            bank = name
            step = if (session.books.data.banks.any { it.name == name }) Ask.Found else Ask.Life
        }) { parts ->
            val back = parts.back ?: { step = Ask.Hello }
            BackHandler(onBack = back)
            key(parts.at) { Screen(parts.title, parts.hint, foot = { GlimButtonRow { parts.foot?.invoke() ?: BackBtn(back) } }, list = parts.list, body = parts.body) }
        }

        Ask.Found -> Screen(t("Here's what I found"), foot = { Btn(t("That's right"), GlimGlyphs.check, main = true, wide = true) { step = Ask.Life } }) {
            Card(bank) { Facts(foundAt(bank, books)) }
            if (books.data.banks.find { it.name == bank }?.loading == true) Said(t("More transactions are on their way. You can carry on in the meantime."), align = TextAlign.Center)
        }

        Ask.Life -> Screen(
            t("Which of these do you need?"),
            foot = {
                Btn(if (life.isEmpty()) t("None of these") else t("Continue"), GlimGlyphs.forward, main = true, wide = true, enabled = !busy) {
                    session.view.starting = true
                    run { if (session.tell(command("start", "categories" to WIRE.encodeToJsonElement(catalog.firstWith(life))))) step = Ask.Ki }
                }
            },
        ) {
            Said(t("Each of them gets a category of its own. You can also add them later."), align = TextAlign.Center)
            Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
                for (row in catalog.optional.chunked(2)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space3)) {
                        for (entry in row) Need(entry, entry.name in life, Modifier.weight(1f)) { life = if (entry.name in life) life - entry.name else life + entry.name }
                    }
                }
            }
        }

        Ask.Ki -> Screen(
            t("Would you like to add an AI?"),
            glyph = Glyphs.ki,
            foot = {
                Btn(t("Continue without AI"), GlimGlyphs.forward, main = true, wide = true, enabled = !busy) {
                    run { if (session.tell(command("ki", "patch" to jsonOf(mapOf("on" to false))))) session.view.starting = false }
                }
                Btn(t("Set up AI"), Glyphs.ki, wide = true) {
                    session.view.starting = false
                    session.view.go(Page.Settings, "ki")
                    session.open(Sheet.KiConnect())
                }
            },
        ) { Said(t("It explains your month and answers questions. You need an AI server of your own or the key to an online service for that. You can also do this later."), align = TextAlign.Center) }
    }
}

/** Goes on where a bank has sent somebody back. */
private fun firstAsk(session: Session): Ask = when {
    session.books.data.categories.isNotEmpty() -> Ask.Ki
    session.landing != null || session.consent.cameBack?.trouble != null -> Ask.Bank
    session.allowed != null -> Ask.Found
    else -> Ask.Hello
}

private fun foundAt(bank: String, books: Books): List<Fact> {
    val salary = books.data.upcoming.find { it.category == INCOME && it.amount > 0 }
    return listOfNotNull(
        Fact(t("Accounts"), books.data.accounts.count { it.bank == bank }.toString()),
        Fact(t("Contracts"), (books.data.contracts.size + books.data.candidates.size).toString()),
        salary?.let { Fact(t("Salary"), t("on day {day} of each month", "day" to it.day.substring(8).toInt())) },
    )
}

/** Something in somebody's life that gets a category of its own. */
@Composable
private fun Need(entry: Entry, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = GlimTheme.colors
    val ink = if (on) c.accentContrast else c.stoneText
    Column(
        modifier
            .heightIn(min = 140.dp)
            .tap(onClick = onClick)
            .semantics { selected = on }
            .glimSurface(if (on) c.accent else c.stoneSurface2, glimOutline(c.shape.control))
            .padding(GlimMetrics.space5),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(GlimMetrics.space2),
    ) {
        Picture(entry.art, Modifier.size(64.dp))
        GlimText(named(entry.name), weight = GlimType.strong, color = ink, textAlign = TextAlign.Center)
        entry.ask?.let { GlimText(t(it), Modifier.fillMaxWidth(), GlimTextStep.Meta, color = if (on) ink else c.stoneTextSub, textAlign = TextAlign.Center) }
    }
}
