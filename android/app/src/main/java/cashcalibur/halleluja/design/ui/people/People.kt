package cashcalibur.halleluja.design.ui.people

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.answerOf
import cashcalibur.halleluja.design.logic.given
import cashcalibur.halleluja.design.logic.linkOf
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.others
import cashcalibur.halleluja.design.logic.standingOf
import cashcalibur.halleluja.design.logic.turnFor
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CARD_GAP
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.Face
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Portrait
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import kotlinx.serialization.json.jsonPrimitive

/** The page of the settings with everybody who uses this server. */
@Composable
fun People() = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(CARD_GAP)) {
    val session = App.session
    val books = App.books
    val alone = books.others.isEmpty()
    Card(t("People"), if (alone) null else t("Everyone has their own accounts. The others only see what that person shares.")) {
        Rows {
            for (p in books.data.people) ListRow(books.nameOf(p), sub = books.standingOf(p), tile = { Face(p) }) { session.open(Sheet.PersonCard(p.id)) }
        }
        if (alone) {
            Portrait("p-herz")
            Said(t("Who else should use CashCalibur? Everyone gets their own accounts, and you only share what you want to."), Modifier.fillMaxWidth().padding(top = GlimMetrics.space7), TextAlign.Center)
        }
    }
    if (books.data.person.owner) Btn(t("Invite someone"), GlimGlyphs.add, main = true, wide = true) { session.open(Sheet.Invite) }
}

/** The accounts [among] which somebody can be shown some, those in [value] switched on. */
@Composable
internal fun Sees(among: List<Account>, value: List<String>, person: String? = null, onTurn: (String) -> Unit) = Rows {
    for (a in among) {
        val answer = person?.let { answerOf(it, listOf(a)) }
        SwitchRow(named(a.name), a.id in value, answer ?: if (a.archived) t("Archived") else a.bank?.let(::named), tile = { AccountTile(a) }) { onTurn(a.id) }
    }
}

/** Offers the accounts [ids] to somebody, or takes them back once every one is offered. */
suspend fun Session.turnFor(ids: List<String>, person: String) = inTurn { attempt { access.confirmed { actAll(books.turnFor(ids, person)) } } }

@Composable
fun PersonWindow(id: String) {
    val p = lasting(App.books.data.people.find { it.id == id }) ?: return
    if (p.id == App.books.data.person.id) SheetFrame(looksParts(p, t("Your profile"), App.session::close), steady = false) else SheetFrame(otherParts(p))
}

private enum class Step { Sees, Looks, Drop, Link }

@Composable
private fun otherParts(p: Person): FrameParts {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    var step by rememberSaveable { mutableStateOf(Step.Sees) }
    var link by rememberSaveable { mutableStateOf("") }
    val home = { step = Step.Sees }
    val name = books.nameOf(p)
    return when (step) {
        Step.Link -> invitationParts(name, link, home)
        Step.Looks -> looksParts(p, t("Name and picture"), home, home)
        Step.Drop -> dropParts(p, name, home)
        Step.Sees -> FrameParts(name, at = "sees") {
            val owner = books.data.person.owner
            val mine = books.shareable(p.id)
            if (owner) ListRow(t("Name and picture"), tile = { Face(p) }) { step = Step.Looks }
            if (mine.isEmpty()) {
                Said(t("You don't have any accounts of your own to share yet."))
            } else {
                Cap(t("Can see these accounts"), t("An account includes its transactions and contracts. {name} is asked first.", "name" to name))
                Sees(mine, mine.filter { p.id in it.given }.map { it.id }, p.id) { session.run { session.turnFor(listOf(it), p.id) } }
            }
            if (owner) {
                Btn(t("New invitation link"), GlimGlyphs.link, wide = true, enabled = !busy.on, busy = busy.on) {
                    // Only the newest link is valid, and the server keeps none that it could show again.
                    session.run {
                        busy.run {
                            session.attempt { session.access.confirmed { session.act(command("inviteAgain", "person" to p.id)) } }?.let {
                                link = linkOf(session.server.address, it.jsonPrimitive.content)
                                step = Step.Link
                            }
                        }
                    }
                }
                Btn(t("Remove"), GlimGlyphs.trash, wide = true) { step = Step.Drop }
            }
        }
    }
}

@Composable
private fun dropParts(p: Person, name: String, back: () -> Unit): FrameParts {
    val session = App.session
    val busy = rememberBusy()
    val saves = App.books.data.goals.any { goal -> goal.joint?.people.orEmpty().any { it.person == p.id } }
    return FrameParts(
        t("Remove {name}?", "name" to name),
        at = "drop",
        back = back,
        foot = {
            Btn(t("Cancel"), GlimGlyphs.close) { session.close() }
            Btn(t("Remove"), GlimGlyphs.trash, ask = t("Really remove?"), enabled = !busy.on, busy = busy.on) {
                session.run {
                    busy.run {
                        if (session.tell(command("dropPerson", "person" to p.id))) {
                            session.close()
                            session.say(t("{name} has been removed.", "name" to name))
                        }
                    }
                }
            }
        },
    ) {
        OpenSums(p.id)
        Said(t("All accounts created by {name} are deleted along with their transactions and contracts. Anyone who used them too can no longer see them either.", "name" to name))
        Said(t("Accounts that others have shared with {name} stay.", "name" to name))
        if (saves) Said(t("What {name} has set aside for your joint savings goals no longer counts there.", "name" to name))
    }
}
