package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import cashcalibur.halleluja.design.data.Rule
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.RuleDraft
import cashcalibur.halleluja.design.logic.allWords
import cashcalibur.halleluja.design.logic.full
import cashcalibur.halleluja.design.logic.gatheringAbout
import cashcalibur.halleluja.design.logic.hitsSaid
import cashcalibur.halleluja.design.logic.onlyChanges
import cashcalibur.halleluja.design.logic.place
import cashcalibur.halleluja.design.logic.rulesAbout
import cashcalibur.halleluja.design.logic.takenWord
import cashcalibur.halleluja.design.logic.words
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.CARD_GAP
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.CategoryPick
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.Keywords
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.people.lasting
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.plural
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimEmptyState
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimPictures
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive

/** The page of the settings with the rules. */
@Composable
fun Rules() = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(CARD_GAP)) {
    val session = App.session
    val books = App.books
    var find by rememberSaveable { mutableStateOf("") }
    Card(t("Rules"), t("When the name of a new transaction has one of the keywords in it, the transaction gets this category by itself. You create a rule by choosing “All” when you categorise.")) {
        if (books.data.rules.isEmpty()) {
            GlimEmptyState(t("No rules yet."), art = GlimPictures.empty, nested = true)
        } else {
            val list = remember(books, find) { books.rulesAbout(find) }
            SearchField(t("Search rules"), find, Modifier.padding(bottom = GlimMetrics.space5), t("Name or category")) { find = it }
            Rows { for (r in list) ListRow(r.words.joinToString(), sub = r.place.full, tile = { CategoryTile(r.category, r.sub) }) { session.open(Sheet.RuleEdit(r.id)) } }
            if (list.isEmpty()) Nothing(t("No rule for “{text}”.", "text" to find.trim()))
        }
    }
    val gathering = remember(books, find) { books.gatheringAbout(find) }
    if (gathering.isNotEmpty()) {
        Card(t("For collections"), t("Matching transactions join the collection by themselves and keep their category."), place = 1) {
            Rows { for (p in gathering) ListRow(p.words.joinToString(), sub = p.name, tile = { ArtTile(p.art) }, onClick = if (p.theirs) null else ({ session.open(Sheet.ProjectEdit(p.id)) })) }
        }
    }
    Btn(t("New rule"), GlimGlyphs.add, main = true, wide = true) { session.open(Sheet.RuleEdit()) }
}

@Composable
fun RuleWindow(id: String?) {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val now = if (id == null) null else lasting(books.data.rules.find { it.id == id }, busy.on) ?: return
    val opened = rememberSaveable(saver = formSaver<RuleDraft>()) { RuleDraft(now?.words.orEmpty(), now?.place) }
    var words by rememberSaveable(stateSaver = formSaver<List<String>>()) { mutableStateOf(opened.words) }
    var text by rememberSaveable { mutableStateOf("") }
    var place by rememberSaveable(stateSaver = formSaver<Place?>()) { mutableStateOf(opened.place) }
    var past by rememberSaveable { mutableStateOf(true) }
    var choosing by rememberSaveable { mutableStateOf(id == null) }
    val all = allWords(words, text)
    // While it is being saved, the rule itself already holds the words.
    val taken = if (busy.on) null else books.takenWord(all, id)
    fun save() = session.run {
        busy.run {
            val typed = RuleDraft(all, place)
            val rule = if (now == null) typed else onlyChanges(opened, typed, RuleDraft(now.words, now.place))
            val n = session.attempt { session.act(command("putRule", "words" to rule.words, "place" to WIRE.encodeToJsonElement(rule.place), "old" to past, "was" to now?.name)).jsonPrimitive.int } ?: return@run
            session.close()
            session.sayDone(if (n == 0) t("The rule applies from now on.") else plural(n, "The rule is active and 1 transaction has a new category.", "The rule is active and {n} transactions have a new category."))
        }
    }
    fun drop(rule: Rule) = session.run {
        busy.run {
            if (!session.tell(command("deleteRule", "name" to rule.name))) return@run
            session.close()
            session.sayDone(t("The rule for {words} has been deleted.", "words" to rule.words.joinToString()))
        }
    }
    SheetFrame(
        if (now == null) t("New rule") else t("Edit rule"),
        steady = true,
        foot = {
            if (now != null) Drop(ask = t("Really delete?"), enabled = !busy.on) { drop(now) }
            SaveFoot(if (now == null) t("Create") else t("Save"), if (now == null) GlimGlyphs.check else GlimGlyphs.save, all.isNotEmpty() && place != null && taken == null && !busy.on, busy.on) { save() }
        },
    ) {
        Keywords(words, text, t("Keyword, such as bakery"), { words = it }, { text = it }) {
            if (taken != null) Note(t("There's already a rule for “{word}”.", "word" to taken), Modifier.announced(urgent = true), GlimNoticeTone.Warn) else Small(remember(books, all) { books.hitsSaid(all, id) })
        }
        val chosen = place
        if (choosing || chosen == null) {
            CategoryPick(chosen, income = true) {
                place = it
                choosing = false
            }
        } else {
            PlaceRow(chosen, if (chosen.sub != null) named(chosen.category.orEmpty()) else t("Category")) { choosing = true }
            SwitchRow(t("For older transactions too"), past, tile = { ArtTile("sanduhr") }) { past = it }
        }
    }
}
