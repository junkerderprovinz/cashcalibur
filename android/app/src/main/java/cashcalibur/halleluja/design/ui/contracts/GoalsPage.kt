package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.SAVING_IDEA
import cashcalibur.halleluja.design.logic.SavingIdea
import cashcalibur.halleluja.design.logic.Standing
import cashcalibur.halleluja.design.logic.arriving
import cashcalibur.halleluja.design.logic.canFeed
import cashcalibur.halleluja.design.logic.done
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.goalLine
import cashcalibur.halleluja.design.logic.inside
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.ownTarget
import cashcalibur.halleluja.design.logic.putGoal
import cashcalibur.halleluja.design.logic.savingIdea
import cashcalibur.halleluja.design.logic.unplanned
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Aside
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Blank
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Hero
import cashcalibur.halleluja.design.ui.HeroBar
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Portrait
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.ThingRow
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimButtonRow
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import kotlinx.serialization.json.JsonObject

internal const val GOAL_ART = "z-zielscheibe"

@Composable
fun GoalsPage() = Paged {
    val session = App.session
    val books = App.books
    val goals = books.data.goals
    if (goals.isEmpty()) {
        Blank(t("What are you saving for?"), t("Give your savings a goal. Then you can see how much is still missing and when you'll get there."), { Portrait(GOAL_ART) }) {
            Btn(t("Create your first savings goal"), GlimGlyphs.add, main = true) { session.open(Sheet.GoalEdit()) }
        }
        return@Paged
    }
    val saved = goals.sumOf { it.saved }
    val target = goals.sumOf { it.ownTarget }
    val monthly = goals.filter { !it.done }.sumOf(books::arriving)
    Hero(t("Set aside for your goals"), money(saved)) {
        Said(if (monthly > 0) t("of {target}, with {sum} added every month", "target" to euros(target), "sum" to euros(monthly)) else t("of {sum}", "sum" to euros(target)), align = TextAlign.Center)
        HeroBar(saved.toDouble() / target)
    }
    for (account in goals.mapNotNull { it.account }.distinct()) {
        val rest = books.unplanned(account)
        if (rest > 0) Aside(t("There's still {sum} without a goal in {account}.", "account" to books.accountName(account), "sum" to euros(rest)), Modifier.fillMaxWidth(), TextAlign.Center)
    }
    Card(t("Your savings goals"), t("Your money stays in the account. The app only remembers how much of it is meant for what."), place = 3) {
        Rows { for (g in goals) GoalRow(g) }
    }
    val seen = session.prefs.seen
    remember(books, seen) { books.savingIdea(seen) }?.let { Idea(it) }
}

@Composable
private fun GoalRow(g: Goal) {
    val session = App.session
    ThingRow(g.art, g.name, euros(g.inside), App.books.goalLine(g), t("of {sum}", "sum" to euros(g.target)), g.inside.toDouble() / g.target) { session.open(Sheet.GoalEdit(g.id)) }
}

private suspend fun Session.closeIdea() = prefer(JsonObject(mapOf("seen" to jsonOf(prefs.seen + SAVING_IDEA))))

@Composable
private fun Idea(idea: SavingIdea) {
    val session = App.session
    val busy = rememberBusy()
    fun follow() = session.run {
        busy.run {
            val goal = idea.goal.copy(monthly = idea.goal.monthly + idea.more)
            if (session.tell(putGoal(goal))) {
                session.closeIdea()
                session.say(t("{sum} a month is now planned for {goal}.", "goal" to goal.name, "sum" to euros(goal.monthly)))
            }
        }
    }
    Card(t("A suggestion from your AI"), place = 4) {
        Said(
            t(
                "In a normal month you have about {over} left. With {more} more, you'd reach {goal} as early as {month}.",
                "over" to euros(idea.over),
                "more" to euros(idea.more),
                "goal" to idea.goal.name,
                "month" to farMonth(idea.end),
            ),
        )
        GlimButtonRow(Modifier.padding(top = GlimMetrics.space8)) {
            Btn(t("No thanks"), GlimGlyphs.close) { session.run { session.closeIdea() } }
            Btn(t("Apply"), GlimGlyphs.check, main = true, enabled = !busy.on) { follow() }
        }
    }
}

/** The step in a recurring booking's window that says which goal it adds to. */
@Composable
fun goalStep(s: Standing, onDone: () -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    val goals = books.data.goals.filter { books.canFeed(s, it) }
    return FrameParts(s.name, at = "goal", back = onDone, foot = { BackBtn(onDone) }) {
        if (goals.isEmpty()) {
            Said(t("There's no savings goal in {account} yet.", "account" to books.accountName(s.lands)))
            Btn(t("Create a savings goal"), GlimGlyphs.add, wide = true) { session.open(Sheet.GoalEdit()) }
        } else {
            Said(t("Which savings goal should {name} count towards every month?", "name" to s.name))
            Rows {
                for (g in goals) {
                    val fed = g.feeds.find { it.key == s.key }
                    ListRow(g.name, sub = if (fed != null) t("gets {sum} a month", "sum" to euros(fed.amount)) else books.goalLine(g), tile = { ArtTile(g.art) }) { session.open(Sheet.GoalEdit(g.id, s.key)) }
                }
            }
        }
    }
}
