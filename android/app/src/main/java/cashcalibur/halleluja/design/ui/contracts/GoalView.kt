package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Feed
import cashcalibur.halleluja.design.data.Goal
import cashcalibur.halleluja.design.data.Joint
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Standing
import cashcalibur.halleluja.design.logic.arriving
import cashcalibur.halleluja.design.logic.done
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.goalEnd
import cashcalibur.halleluja.design.logic.inside
import cashcalibur.halleluja.design.logic.lastFor
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameFor
import cashcalibur.halleluja.design.logic.ownFigure
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.stillComes
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Bar
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Portrait
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.overview.Glad
import cashcalibur.halleluja.design.ui.people.Sum
import cashcalibur.halleluja.design.ui.people.Who
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone

/** How far a goal is, who saves for it and what adds to it. */
@Composable
internal fun GoalView(g: Goal, streams: List<Standing>, cheer: Cheer, isNew: () -> Boolean, onFeed: () -> Unit) {
    val books = App.books
    val me = books.ownFigure
    val leaps = remember(g.done) { isNew() }
    Coins(cheer) {
        if (g.done && me != null) {
            Box(Modifier.size(128.dp).clearAndSetSemantics {}, contentAlignment = Alignment.Center) { Glad(me, g.art, leaps) }
        } else {
            Portrait(g.art, g.name)
        }
    }
    Sum(g.inside, t("of {sum}", "sum" to euros(g.target)))
    Bar(g.inside.toDouble() / g.target)
    if (g.done) Note(t(if (g.joint != null) "You did it! Together you have the money for {goal}." else "You did it! You have the money for {goal}.", "goal" to g.name), tone = GlimNoticeTone.Ok)
    if (g.joint != null) Together(g.joint)
    if (!g.done) Facts(books.factsOf(g))
    Rows {
        for (f in g.feeds) FeedRow(g, f, streams.find { it.key == f.key })
        if (!g.done) ListRow(t("Recurring transaction"), sub = t("Adds to it every month by itself"), tile = { ArtTile(RECURRING_ART) }, onClick = onFeed)
    }
}

private fun Books.factsOf(g: Goal): List<Fact> {
    val monthly = arriving(g)
    val isJoint = g.joint != null
    val end = if (g.joint != null) g.joint.end else goalEnd(g.copy(monthly = monthly))
    return buildList {
        add(Fact(t("Still missing"), money(g.target - g.inside)))
        add(Fact(if (isJoint) t("From you every month") else t("Every month"), if (monthly > 0) money(monthly) else if (g.monthly > 0) t("nothing at the moment") else t("nothing planned")))
        add(Fact(t("Done"), if (end != null) farMonth(end) else if (monthly > 0 && !isJoint) t("in over 100 years") else t("open")))
        if (g.account != null) add(Fact(if (isJoint) t("Your part is kept in") else t("Kept in"), accountName(g.account)))
    }
}

@Composable
private fun Together(joint: Joint) {
    Cap(t("Put in so far"), modifier = Modifier.semantics { heading() })
    Rows {
        for (p in joint.people) {
            ListRow(App.books.nameFor(p.person), sub = if (p.day != null) t("last on {day}", "day" to shortDay(p.day)) else t("nothing yet"), value = money(p.saved), tile = { Who(p.person) })
        }
    }
}

/** A recurring booking that counts towards a goal, which is not among [now] once it has stopped. */
@Composable
private fun FeedRow(g: Goal, f: Feed, now: Standing?) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val name = now?.name ?: f.key.substringBefore('|')
    val last = books.lastFor(f.key)
    val sub = when {
        books.stillComes(f.key) -> listOfNotNull(t("{sum} every month", "sum" to money(f.amount)), now?.way?.ifEmpty { null }).joinToString()
        last != null -> t("last came in on {day}", "day" to shortDay(last.day))
        else -> t("not coming in at the moment")
    }
    ListRow(
        name,
        sub = sub,
        tile = { ArtTile(RECURRING_ART) },
        end = {
            IconBtn(t("Stop counting {name}", "name" to name), GlimGlyphs.unlink, size = 18.dp, enabled = !busy.on) {
                session.run { busy.run { if (session.feed(g, g.feeds - f)) session.sayDone(t("The transaction no longer counts towards this goal.")) } }
            }
        },
    )
}
