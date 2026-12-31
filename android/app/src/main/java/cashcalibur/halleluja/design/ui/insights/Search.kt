package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.listing
import cashcalibur.halleluja.design.data.showBookings
import cashcalibur.halleluja.design.data.toCategory
import cashcalibur.halleluja.design.logic.Filter
import cashcalibur.halleluja.design.logic.Listing
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.euros
import cashcalibur.halleluja.design.logic.found
import cashcalibur.halleluja.design.logic.guaranteeSaid
import cashcalibur.halleluja.design.logic.inside
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.monthRange
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.shortDay
import cashcalibur.halleluja.design.logic.signed
import cashcalibur.halleluja.design.logic.withLatest
import cashcalibur.halleluja.design.logic.words
import cashcalibur.halleluja.design.net.jsonOf
import cashcalibur.halleluja.design.ui.AccountTile
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BookingTile
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Tile
import cashcalibur.halleluja.design.ui.settings.settingGlyph
import cashcalibur.halleluja.design.ui.settings.settingName
import cashcalibur.halleluja.design.ui.tap
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphData
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import java.text.NumberFormat
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

private const val FIRST = 3
private const val FIRST_BOOKINGS = 5

@Composable
fun SearchPage() = Paged {
    val session = App.session
    val books = App.books
    val view = session.view
    val typed = view.seek
    val hits = remember(books, typed) { books.found(typed) }

    /** A word counts as looked for once it has led somewhere. */
    fun follow(to: () -> Unit) {
        val words = withLatest(session.prefs.searched, typed)
        if (words != session.prefs.searched) session.run { session.prefer(searched(words)) }
        to()
    }

    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space8)) {
        if (typed.isBlank()) Recent()
        Hits(t("Accounts"), hits.accounts) { a ->
            val sub = if (a.archived) t("Archived") else a.bank?.let(::named) ?: t("Kept by hand")
            ListRow(named(a.name), sub = sub, value = money(books.worthOf(a)), tile = { AccountTile(a) }) { follow { view.go(Page.Account, a.id) } }
        }
        Hits(t("Contracts"), hits.contracts) { c ->
            ListRow(c.name, sub = named(c.sub ?: c.category.orEmpty()).ifEmpty { null }, value = money(c.amount), tile = { CategoryTile(c.category, c.sub) }) { follow { session.open(Sheet.ContractCard(c.name)) } }
        }
        Hits(t("Loans"), hits.loans) { l ->
            ListRow(l.name, sub = t("{amount} a month", "amount" to money(l.pay)), tile = { ArtTile(l.art) }) { follow { session.open(Sheet.LoanEdit(l.id)) } }
        }
        Hits(t("Savings goals"), hits.goals) { g ->
            ListRow(g.name, sub = t("of {amount}", "amount" to euros(g.target)), value = euros(g.inside), tile = { ArtTile(g.art) }) { follow { session.open(Sheet.GoalEdit(g.id)) } }
        }
        Hits(t("Collections"), hits.projects) { p -> ListRow(p.name, tile = { ArtTile(p.art) }) { follow { view.go(Page.Collections, p.id) } } }
        Hits(t("Categories"), hits.categories) { (c, sub, name) ->
            val month = monthRange(Now.month)
            val spent = if (c.kind == null) money(if (sub == null) books.spentIn(c.name, month) else books.spentIn(c.name, month, sub)) else null
            ListRow(name, sub = sub?.let { named(c.name) }, value = spent, under = spent?.let { t("this month") }, tile = { CategoryTile(c.name, sub) }) { follow { session.toCategory(c.name, month) } }
        }
        Hits(t("Settings"), hits.settings) { s ->
            ListRow(s.name, sub = settingName(s.page), tile = { Tile(settingGlyph(s.page) ?: GlimGlyphs.gear) }) { follow { view.go(Page.Settings, s.page) } }
        }
        Hits(t("Receipts with a warranty"), hits.receipts, onAll = { follow { session.showBookings(Filter(guarantee = true)) } }) { b ->
            ListRow(nameOf(b), sub = b.guarantee?.let(::guaranteeSaid), value = signed(b.amount), tile = { BookingTile(b) }) { follow { session.open(Sheet.BookingCard(b.id)) } }
        }
        Hits(t("Transactions"), hits.bookings, FIRST_BOOKINGS, onAll = {
            follow {
                view.listing = Listing(find = typed.trim(), archive = books.data.accounts.any { it.archived })
                view.go(Page.Bookings)
            }
        }) { b ->
            val place = named(b.sub ?: b.category.orEmpty()).ifEmpty { if (b.fix) t("Balance adjusted") else t("without a category") }
            ListRow(nameOf(b), sub = "${shortDay(b.day)}, $place", value = signed(b.amount), tile = { if (b.fix) ArtTile("a-waage") else BookingTile(b) }) { follow { session.open(Sheet.BookingCard(b.id)) } }
        }
        if (typed.isNotBlank() && hits.isEmpty) Nothing(t("Nothing found for “{text}”.", "text" to typed.trim()))
    }
}

private fun searched(words: List<String>): JsonObject = buildJsonObject { put("searched", jsonOf(words)) }

/** The words that have led somewhere before. */
@Composable
private fun Recent() {
    val session = App.session
    val words = session.prefs.searched
    if (words.isEmpty()) return Nothing(t("Search for transactions, contracts, amounts or settings."))
    Column {
        Heading(t("Recent searches"), t("Clear")) { session.run { session.prefer(searched(emptyList())) } }
        Rows { for (word in words) ListRow(word, tile = { Tile(GlimGlyphs.search) }) { session.view.seek = word } }
    }
}

/** The first few hits of a kind. The rest unfolds below them, or [onAll] leads to a page that has them all. */
@Composable
private fun <T> Hits(name: String, items: List<T>, first: Int = FIRST, onAll: (() -> Unit)? = null, row: @Composable (T) -> Unit) {
    if (items.isEmpty()) return
    var more by remember(App.session.view.seek) { mutableStateOf(false) }
    Column {
        if (items.size > first && !more) {
            val number = NumberFormat.getIntegerInstance(Words.language.locale).format(items.size)
            Heading(name, t("All {n}", "n" to number), if (onAll == null) GlimGlyphs.moveDown else GlimGlyphs.forward, onAll ?: { more = true })
        } else {
            Heading(name)
        }
        Rows { for (item in if (more) items else items.take(first)) row(item) }
    }
}

@Composable
private fun Heading(name: String, aside: String? = null, glyph: GlimGlyphData? = null, onAside: () -> Unit = {}) = Row(Modifier.fillMaxWidth().heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
    val c = GlimTheme.colors
    GlimText(name, Modifier.weight(1f).semantics { heading() }, GlimTextStep.Section, GlimType.strong)
    if (aside == null) return@Row
    Row(Modifier.heightIn(min = 44.dp).tap(name = "$aside, $name", onClick = onAside).padding(horizontal = GlimMetrics.space2), Arrangement.spacedBy(GlimMetrics.space2), Alignment.CenterVertically) {
        GlimText(aside, step = GlimTextStep.Subline, weight = GlimType.medium, color = c.stoneTextSub)
        if (glyph != null) GlimGlyph(glyph, size = 12.dp, color = c.stoneTextSub)
    }
}
