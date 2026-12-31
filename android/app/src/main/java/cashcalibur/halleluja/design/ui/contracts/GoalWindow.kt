package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.logic.Catalog
import cashcalibur.halleluja.design.logic.arriving
import cashcalibur.halleluja.design.logic.asTyped
import cashcalibur.halleluja.design.logic.canFeed
import cashcalibur.halleluja.design.logic.canShare
import cashcalibur.halleluja.design.logic.currencySign
import cashcalibur.halleluja.design.logic.done
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.goalEnd
import cashcalibur.halleluja.design.logic.holders
import cashcalibur.halleluja.design.logic.isOwner
import cashcalibur.halleluja.design.logic.keepsFeeds
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.onceReached
import cashcalibur.halleluja.design.logic.onlyChanges
import cashcalibur.halleluja.design.logic.putGoal
import cashcalibur.halleluja.design.logic.savers
import cashcalibur.halleluja.design.logic.seers
import cashcalibur.halleluja.design.logic.toCents
import cashcalibur.halleluja.design.logic.turned
import cashcalibur.halleluja.design.logic.usualHolder
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Option
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.Select
import cashcalibur.halleluja.design.ui.ShareRow
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Shut
import cashcalibur.halleluja.design.ui.SymbolButton
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.amountOnly
import cashcalibur.halleluja.design.ui.artParts
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import kotlinx.serialization.Serializable

/** A goal as it is typed. There is no picture in it until one is picked, so that the name can suggest one. */
@Serializable
private data class GoalForm(val name: String = "", val art: String? = null, val target: String = "", val monthly: String = "", val account: String? = null) {
    fun shownArt(catalog: Catalog): String = art ?: catalog.guess(name) ?: GOAL_ART
    fun goal(catalog: Catalog) = Goal("", name.trim(), shownArt(catalog), toCents(target) ?: 0, monthly = toCents(monthly) ?: 0, account = account)
}

private enum class GoalStep { View, Form, Art, Share, Out, Money, Feed, FeedSum }

/** Shows a goal, or sets up a new one without an [id]. With a [feed] it begins by asking how much of that recurring booking counts towards it. */
@Composable
fun GoalWindow(id: String?, feed: String?) {
    val session = App.session
    val books = App.books
    val catalog = App.phone.catalog
    val busy = rememberBusy()
    val old = if (id == null) null else lasting(books.data.goals.find { it.id == id }) ?: return
    val streams = remember(books, old) { if (old == null) emptyList() else books.standing.filter { books.canFeed(it, old) } }
    val usual = remember { books.usualHolder() }
    var step by rememberSaveable { mutableStateOf(if (old == null) GoalStep.Form else if (streams.any { it.key == feed }) GoalStep.FeedSum else GoalStep.View) }
    var key by rememberSaveable { mutableStateOf(feed) }
    var out by rememberSaveable { mutableStateOf("") }
    var form by rememberSaveable(stateSaver = formSaver()) { mutableStateOf(GoalForm(account = usual)) }
    var opened by rememberSaveable(stateSaver = formSaver()) { mutableStateOf(GoalForm()) }
    var shared by rememberSaveable { mutableStateOf(emptyList<String>()) }
    val cheer = rememberCheer()
    val isNew = remember { onceReached { session.books.data.goals.any { it.id == id && it.done } } }
    val toView = { step = GoalStep.View }
    val toForm = { step = GoalStep.Form }
    val chosen = streams.find { it.key == key }

    fun save() = session.run {
        busy.run {
            val typed = form.goal(catalog)
            val next = if (old == null) typed else onlyChanges(opened.goal(catalog), typed, old)
            val goal = if (old != null && keepsFeeds(old, next.account)) next.copy(monthly = old.monthly) else next.copy(feeds = emptyList())
            val done = if (shared.isEmpty()) session.tell(putGoal(goal)) else session.tellConfirmed(putGoal(goal, shared))
            if (done) {
                if (id == null) session.close() else toView()
                session.say(t(if (id == null) "{name} is set up." else "{name} is saved.", "name" to goal.name))
            }
        }
    }
    SheetFrame(
        when {
            step == GoalStep.Art -> artParts(form.shownArt(catalog), toForm, hint = t("For example holiday or car")) {
                form = form.copy(art = it)
                toForm()
            }
            step == GoalStep.Share -> shareParts(old, if (old == null) shared else books.savers(old), toForm) { person ->
                if (old == null) {
                    shared = shared.turned(person)
                } else {
                    out = person
                    step = GoalStep.Out
                }
            }
            old == null || step == GoalStep.Form -> FrameParts(
                if (old == null) t("New savings goal") else if (books.isOwner(old)) t("Edit savings goal") else t("Your part"),
                at = "form",
                back = toView.takeIf { old != null },
                foot = {
                    if (old != null) DropGoal(old)
                    SaveFoot(
                        if (old == null) t("Create") else t("Save"),
                        if (old == null) GlimGlyphs.check else GlimGlyphs.save,
                        form.name.isNotBlank() && (toCents(form.target) ?: 0) > 0 && toCents(form.monthly) != null && (form.account != null || old?.joint != null) && !busy.on,
                        busy.on,
                        ::save,
                    )
                },
            ) { GoalFields(old, form, form.goal(catalog), shared, { form = it }) { step = it } }
            step == GoalStep.Out -> outParts(old, out) { step = GoalStep.Share }
            step == GoalStep.Money -> moneyParts(old, form.account, toView, cheer) { form = form.copy(account = it) }
            step == GoalStep.Feed -> feedParts(old, streams, toView) {
                key = it
                step = GoalStep.FeedSum
            }
            // The booking can stop coming, or be counted elsewhere, while the window is open.
            step == GoalStep.FeedSum && chosen != null -> feedSumParts(old, chosen, { step = if (feed != null) GoalStep.View else GoalStep.Feed }, toView, cheer)
            else -> FrameParts(
                old.name,
                at = "view",
                foot = {
                    Shut()
                    Btn(t("Edit"), GlimGlyphs.pencil) {
                        val now = GoalForm(old.name, old.art, asTyped(old.target), if (old.monthly > 0) asTyped(old.monthly) else "", old.account)
                        opened = now
                        form = now.copy(account = old.account ?: usual)
                        toForm()
                    }
                    Btn(t("Change amount"), Glyphs.coins, main = true) { step = GoalStep.Money }
                },
            ) { GoalView(old, streams, cheer, isNew) { step = GoalStep.Feed } }
        },
    )
}

@Composable
private fun DropGoal(g: Goal) {
    val session = App.session
    val busy = rememberBusy()
    fun delete() = session.run {
        busy.run {
            if (session.tell(command("deleteGoal", "id" to g.id))) {
                session.close()
                session.sayDone(t(if (g.joint != null) "{name} is deleted. The others keep what they have put in as a savings goal of their own." else "{name} is deleted. The money stays in the account.", "name" to g.name))
            }
        }
    }
    fun leave() = session.run {
        busy.run {
            if (session.tell(command("leaveGoal", "id" to g.id))) {
                session.close()
                session.say(if (g.saved > 0) t("You're out. Your {sum} is now a savings goal of its own.", "sum" to money(g.saved)) else t("You're out."))
            }
        }
    }
    if (App.books.isOwner(g)) {
        Drop(ask = t("Really delete?"), enabled = !busy.on) { delete() }
    } else {
        Drop(t("Leave"), t("Really leave?"), !busy.on, GlimGlyphs.signOut) { leave() }
    }
}

/** The account a goal is kept in, where there is something to choose. */
@Composable
internal fun HolderPick(old: Goal?, value: String?, onChange: (String?) -> Unit) {
    val places = App.books.holders(old?.account)
    if (places.size > 1 || old != null && old.account == null && places.isNotEmpty()) {
        Select(t("Account"), places.map { Option<String?>(it.id, t("Kept in {account}", "account" to named(it.name)), Glyphs.wallet) }, value, onChange = onChange)
    }
}

@Composable
private fun GoalFields(old: Goal?, form: GoalForm, typed: Goal, shared: List<String>, onChange: (GoalForm) -> Unit, onStep: (GoalStep) -> Unit) {
    val books = App.books
    val sign = "sign" to currencySign()
    if (old == null || books.isOwner(old)) {
        SymbolButton(typed.art) { onStep(GoalStep.Art) }
        Field(t("Name"), form.name, { onChange(form.copy(name = it)) }, hint = t("Name, such as Seaside holiday"))
        Field(t("{sign} in total", sign), form.target, { onChange(form.copy(target = it)) }, hint = t("How much you need, in {sign}", sign), typed = Typed.Amount, clean = ::amountOnly)
    }
    val fed = old?.takeIf { keepsFeeds(it, form.account) }?.let(books::arriving)
    if (fed == null) {
        Field(t("{sign} every month", sign), form.monthly, { onChange(form.copy(monthly = it)) }, hint = t("Every month, in {sign}", sign), typed = Typed.Amount, clean = ::amountOnly)
    } else {
        Aside(if (fed > 0) t("{sum} is added from your transactions every month.", "sum" to euros(fed)) else t("Nothing is being added from your transactions at the moment."), Modifier.fillMaxWidth(), TextAlign.Center)
    }
    HolderPick(old, form.account) { onChange(form.copy(account = it)) }
    if (old == null || books.canShare(old)) {
        val with = if (old == null) shared else books.savers(old)
        val isSeen = with.isEmpty() && books.account(form.account)?.shared?.isNotEmpty() == true
        ShareRow(with, if (isSeen) t("Whoever can see the account") else books.seers(with)) { onStep(GoalStep.Share) }
    }
    val saved = old?.saved ?: 0
    val end = if (typed.target > saved) goalEnd(typed.copy(saved = saved, monthly = fed ?: typed.monthly)) else null
    if (old?.joint == null && shared.isEmpty() && end != null) Note(t("That gets you there in {month}.", "month" to farMonth(end)), Modifier.announced(), GlimNoticeTone.Ok)
}
