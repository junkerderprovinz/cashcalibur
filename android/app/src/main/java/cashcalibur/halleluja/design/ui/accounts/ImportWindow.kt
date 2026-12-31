package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Period
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.logic.Haul
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.Role
import cashcalibur.halleluja.design.logic.count
import cashcalibur.halleluja.design.logic.farMonth
import cashcalibur.halleluja.design.logic.goal
import cashcalibur.halleluja.design.logic.hints
import cashcalibur.halleluja.design.logic.number
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CategoryPick
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Fact
import cashcalibur.halleluja.design.ui.Facts
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.TileChoice
import cashcalibur.halleluja.design.ui.Tiles
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberFilePick
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs

/** Brings the bookings of another app here. */
@Composable
fun ImportWindow() {
    val session = App.session
    val busy = rememberBusy()
    val move = remember { MovingIn(session, busy) }
    val from = move.from
    val toFile = { move.step = MoveStep.File }
    val toMap = { move.step = MoveStep.Map }
    val frame: Frame = { SheetFrame(it) }
    when (val step = move.step) {
        MoveStep.File -> if (from == null) frame(FrameParts(t("Where are you moving from?")) { Apps { move.from = it } }) else FileStep(from, busy.on, move, frame)
        MoveStep.Columns -> AskColumns(checkNotNull(move.table), listOf(Role.Day, Role.Name, Role.Amount, Role.Category), busy.on, toFile, frame, move::name)
        MoveStep.Map -> MapStep(checkNotNull(move.haul), busy.on, toFile, move, frame)
        MoveStep.Account -> {
            val now = checkNotNull(move.haul).accounts[0].account
            frame(
                FrameParts(t("Where should the transactions go?"), back = toMap, foot = { BackBtn(toMap) }) {
                    Rows {
                        ListRow(t("A new account"), tile = { NewTile() }, plain = true, picked = now == null) { move.put("") }
                        Takers(isHere = true, now) { move.put(it.id) }
                    }
                },
            )
        }
        is MoveStep.Category -> {
            val category = checkNotNull(move.haul).categories[step.at]
            frame(
                FrameParts(t("Where should “{name}” go?", "name" to category.name), back = toMap, foot = { BackBtn(toMap) }) {
                    CategoryPick(category.place?.let { Place(it.category, it.sub) }) { move.place(step.at, it) }
                },
            )
        }
    }
}

@Composable
private fun Apps(onPick: (OldApp) -> Unit) {
    val apps = t("From an app")
    val file = t("From a file")
    val items = OldApp.entries.map { if (it == OldApp.Spreadsheet) TileChoice(it, it.title, file, glyph = GlimGlyphs.fileSheet) else TileChoice(it, it.title, apps, "app-${it.id}") }
    Tiles(items, groups = listOf(apps, file), onPick = onPick)
}

@Composable
private fun FileStep(from: OldApp, busy: Boolean, move: MovingIn, frame: Frame) {
    val choose = rememberFilePick("*/*", onPick = move::choose)
    frame(
        FrameParts(
            from.title,
            hint = t("Before anything is added, you'll see what goes where. Anything already here won't be added twice."),
            back = move::toTiles,
            foot = { BackBtn(move::toTiles) },
        ) {
            Said(from.said)
            Btn(t("Choose a file"), GlimGlyphs.upload, main = true, wide = true, busy = busy, onClick = choose)
        },
    )
}

/** Shows what the file holds and where all of it would go. */
@Composable
private fun MapStep(haul: Haul, busy: Boolean, back: () -> Unit, move: MovingIn, frame: Frame) {
    val books = App.books
    val isNameless = haul.accounts.size == 1 && haul.accounts[0].name.isEmpty()
    frame(
        FrameParts(t("Does this look right?"), back = back, foot = { ForwardFoot(back, t("Apply"), GlimGlyphs.importGlyph, busy = busy, onForward = move::take) }) {
            Facts(factsOf(haul, books) { move.step = MoveStep.Account })
            val hints = books.hints(haul)
            if (hints.isNotEmpty()) Remark(hints)
            if (!isNameless) {
                Rows {
                    for (a in haul.accounts) {
                        val here = books.account(a.account)
                        ListRow(a.name.ifEmpty { t("No account name") }, sub = books.goal(a.account), under = if (a.count == 0) null else count(a.count), tile = { if (here == null) NewTile() else AccountTile(here) })
                    }
                }
            }
            if (haul.categories.isNotEmpty()) {
                Remark(t("The name from the file is on the left. {tap} a row if it belongs somewhere else.", "tap" to t("Tap")))
                Rows {
                    haul.categories.forEachIndexed { i, c ->
                        ListRow(
                            c.name,
                            sub = c.place?.let { t("to {account}", "account" to named(it.sub ?: it.category)) } ?: t("stays without a category"),
                            under = count(c.count),
                            ask = c.place == null,
                            tile = { CategoryTile(c.place?.category, c.place?.sub) },
                        ) { move.step = MoveStep.Category(i) }
                    }
                }
            }
        },
    )
}

private fun factsOf(haul: Haul, books: Books, onAccount: () -> Unit): List<Fact> {
    val all = number(haul.count.toDouble())
    val only = haul.accounts.singleOrNull()?.takeIf { it.name.isEmpty() }
    return listOfNotNull(
        Fact(t("Transactions"), if (haul.known == 0) all else t("{n}, {known} already here", "n" to all, "known" to number(haul.known.toDouble()))),
        Fact(t("Accounts"), haul.accounts.size.toString()),
        only?.let { Fact(t("Account"), books.account(it.account)?.let { here -> named(here.name) } ?: t("A new account"), onAccount) },
        if (haul.from != null && haul.to != null) Fact(t("Period"), periodOf(haul.from.take(7), haul.to.take(7))) else null,
    )
}

private fun periodOf(from: String, to: String): String =
    if (from == to) farMonth(to) else t("{start} to {end}", "start" to farMonth(from), "end" to if (to >= Now.month) t("today") else farMonth(to))
