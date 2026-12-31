package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Feed
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Standing
import cashcalibur.halleluja.design.logic.asTyped
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.isLoose
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.mostFor
import cashcalibur.halleluja.design.logic.nameFor
import cashcalibur.halleluja.design.logic.payIn
import cashcalibur.halleluja.design.logic.putGoal
import cashcalibur.halleluja.design.logic.savers
import cashcalibur.halleluja.design.logic.spareOf
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.logic.withFeeds
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.AmountInput
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Pick
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Seers
import cashcalibur.halleluja.design.ui.Seg
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme

internal const val RECURRING_ART = "z-abo"

private suspend fun Session.shareGoal(id: String, among: (Goal) -> List<String>): Boolean = inTurn {
    val goal = books.data.goals.find { it.id == id } ?: return@inTurn false
    tellConfirmed(command("shareGoal", "id" to id, "with" to among(goal)))
}

/** Has somebody save for a goal too. Whoever could see it until then comes along. */
private suspend fun Session.addSaver(id: String, person: String) =
    shareGoal(id) { ((if (it.joint != null) books.savers(it) else books.account(it.account)?.shared.orEmpty()) + person).distinct() }

private suspend fun Session.dropSaver(id: String, person: String) = shareGoal(id) { books.savers(it) - person }

/** The step that says who saves for a goal as well. [onAsk] takes over for a new goal, and for somebody who has already put something in. */
@Composable
internal fun shareParts(old: Goal?, value: List<String>, back: () -> Unit, onAsk: (String) -> Unit): FrameParts {
    val session = App.session
    return FrameParts(
        t("Share|a savings goal"),
        t("Everyone puts in their own money and sees who has put in how much. This doesn't show anyone your accounts or transactions."),
        at = "share",
        back = back,
        foot = { BackBtn(back) },
    ) {
        Seers(value) { person ->
            val part = old?.joint?.people?.find { it.person == person }
            when {
                old == null || part != null && part.saved > 0 -> onAsk(person)
                part == null -> session.run { session.addSaver(old.id, person) }
                else -> session.run { session.dropSaver(old.id, person) }
            }
        }
    }
}

/** The step that asks before somebody who has put money in is taken out. */
@Composable
internal fun outParts(g: Goal, person: String, back: () -> Unit): FrameParts {
    val session = App.session
    val busy = rememberBusy()
    val name = App.books.nameFor(person)
    val saved = g.joint?.people?.find { it.person == person }?.saved ?: 0
    return FrameParts(
        t("Take {name} out?", "name" to name),
        at = "out",
        back = back,
        foot = {
            Btn(t("Cancel"), GlimGlyphs.close, onClick = back)
            Btn(t("Take out"), GlimGlyphs.signOut, ask = t("Really take out?"), enabled = !busy.on) {
                session.run {
                    busy.run {
                        if (session.dropSaver(g.id, person)) {
                            back()
                            session.say(t("{name} is no longer part of it.", "name" to name))
                        }
                    }
                }
            }
        },
    ) { Said(t("{name} has already put in {sum}. That amount then leaves this goal and becomes a savings goal of its own for {name}.", "name" to name, "sum" to money(saved))) }
}

/** What there is to say about an amount, which warns once it is [over] what there is. */
@Composable
private fun Limit(text: String, over: Boolean) =
    if (over) Note(text, Modifier.announced(urgent = true), GlimNoticeTone.Warn) else GlimText(text, Modifier.fillMaxWidth(), color = GlimTheme.colors.stoneTextSub, textAlign = TextAlign.Center)

/** The step that puts money into a goal or takes some out. A goal without an account gets the [picked] one with it. */
@Composable
internal fun moneyParts(g: Goal, picked: String?, back: () -> Unit, cheer: Cheer, onAccount: (String?) -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    var into by rememberSaveable { mutableStateOf(true) }
    var text by rememberSaveable { mutableStateOf("") }
    val account = g.account ?: picked
    val amount = toCents(text) ?: 0
    val most = books.mostFor(g, account, into)
    val isOver = most != null && amount > most
    fun move() = session.run {
        busy.run {
            if (!session.tell(payIn(g, account, if (into) amount else -amount))) return@run
            back()
            if (into) cheer.start()
            session.sayDone(t(if (into) "{sum} now belongs to {goal}." else "{sum} is free again.", "sum" to money(amount), "goal" to g.name))
        }
    }
    return FrameParts(
        g.name,
        if (account != null) t("Nothing changes in the account itself.") else null,
        at = "money",
        back = back,
        foot = { ForwardFoot(back, if (into) t("Put in") else t("Take out"), GlimGlyphs.check, amount > 0 && !isOver && !busy.on, busy.on, ::move) },
    ) {
        Seg(t("Direction"), listOf(Pick(true, t("Put in")), Pick(false, t("Take out"))), into) { into = it }
        AmountInput(t("Amount"), text, focus = true) { text = it }
        if (into && g.account == null) HolderPick(g, picked, onAccount)
        if (most != null) {
            val sum = "sum" to money(most)
            Limit(if (into) t("{sum} is still free in {account}", "account" to books.accountName(account), sum) else t(if (g.joint != null) "You have {sum} in this goal" else "There's {sum} in this goal", sum), isOver)
        }
    }
}

/** Has the bookings in [feeds] count towards a goal, which is then kept in the [account] they arrive in. */
internal suspend fun Session.feed(g: Goal, feeds: List<Feed>, account: String? = g.account): Boolean = tell(putGoal(g.copy(account = account).withFeeds(feeds)))

/** The step that asks which recurring booking counts towards a goal. */
@Composable
internal fun feedParts(g: Goal, streams: List<Standing>, back: () -> Unit, onPick: (String) -> Unit): FrameParts {
    val books = App.books
    return FrameParts(t("Recurring transaction"), at = "feed", back = back, foot = { BackBtn(back) }) {
        Said(
            when {
                streams.isNotEmpty() -> t("Which of these should count towards {goal} every month?", "goal" to g.name)
                g.isLoose -> t("Nothing that repeats every month arrives in your accounts yet. Once the same amount has come in three times, you can choose it here.")
                else -> t("Nothing that repeats every month arrives in {account} yet. Once the same amount has come in three times, you can choose it here.", "account" to books.accountName(g.account))
            },
        )
        Rows {
            for (s in streams) {
                val under = if (g.feeds.any { it.key == s.key }) t("already counts") else t("{sum} still free", "sum" to euros(books.spareOf(s)))
                ListRow(s.name, sub = s.way, value = money(s.amount), under = under, tile = { ArtTile(RECURRING_ART) }) { onPick(s.key) }
            }
        }
    }
}

/** The step that asks how much of a recurring booking counts towards a goal. */
@Composable
internal fun feedSumParts(g: Goal, s: Standing, back: () -> Unit, onDone: () -> Unit, cheer: Cheer): FrameParts {
    val session = App.session
    val busy = rememberBusy()
    val most = App.books.spareOf(s, g.id)
    var text by rememberSaveable { mutableStateOf(asTyped(g.feeds.find { it.key == s.key }?.amount ?: minOf(most, s.amount))) }
    val amount = toCents(text) ?: 0
    fun put() = session.run {
        busy.run {
            if (!session.feed(g, g.feeds.filter { it.key != s.key } + Feed(s.key, amount), s.lands)) return@run
            onDone()
            cheer.start()
            session.say(t("{sum} of it now counts towards {goal} every month.", "sum" to money(amount), "goal" to g.name))
        }
    }
    return FrameParts(
        g.name,
        at = "feedsum",
        back = back,
        foot = { ForwardFoot(back, t("Assign"), GlimGlyphs.check, amount in 1..most && !busy.on, busy.on, ::put) },
    ) {
        ListRow(s.name, sub = s.way, value = money(s.amount), under = t("every month"), tile = { ArtTile(RECURRING_ART) })
        AmountInput(t("Amount for this goal"), text, focus = true) { text = it }
        Limit(if (most < s.amount) t("{sum} of it is still free", "sum" to money(most)) else t("This much of it counts towards this goal"), amount > most)
    }
}
