package cashcalibur.halleluja.design.ui.bookings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Booking
import cashcalibur.halleluja.design.logic.NO_CATEGORY
import cashcalibur.halleluja.design.logic.farDay
import cashcalibur.halleluja.design.logic.isPdf
import cashcalibur.halleluja.design.logic.label
import cashcalibur.halleluja.design.logic.money
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.othersOn
import cashcalibur.halleluja.design.logic.piecesOf
import cashcalibur.halleluja.design.logic.usualEnd
import cashcalibur.halleluja.design.logic.whyWhole
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Busy
import cashcalibur.halleluja.design.ui.CategoryTile
import cashcalibur.halleluja.design.ui.DateWheels
import cashcalibur.halleluja.design.ui.Drop
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.LocalPictures
import cashcalibur.halleluja.design.ui.Picked
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Typing
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberCamera
import cashcalibur.halleluja.design.ui.rememberFilePick
import cashcalibur.halleluja.design.ui.showPdf
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import coil3.compose.AsyncImage
import coil3.request.CachePolicy
import coil3.request.ImageRequest
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import kotlin.math.roundToInt
import kotlinx.serialization.json.JsonNull

/** In years. Some makers stand in for a mattress or a pan that long. */
private const val LONGEST_GUARANTEE = 30

/** The step in a booking's window for the photo of its receipt. */
@Composable
internal fun receiptParts(b: Booking, onDone: () -> Unit): FrameParts {
    val session = App.session
    val files = LocalContext.current.contentResolver
    val upload = rememberBusy()
    val reader = rememberBusy()
    var dating by rememberSaveable { mutableStateOf(false) }
    suspend fun read(paper: Paper) = reader.run { session.readReceipt(paper, "booking=${b.id}")?.let { session.view.readings += b.id to it } }
    fun take(picked: Picked) = session.run {
        val paper = upload.run { paperOf(files, picked).takeIf { session.attachReceipt(b.id, it) } } ?: return@run
        if (paper.isPhoto && session.books.confided(b.account) && session.books.data.ki.receipts) read(paper)
    }
    val choose = rememberFilePick("image/*", "application/pdf") { take(it) }
    val shoot = rememberCamera { take(it) }
    return when {
        !b.receipt -> newReceipt(b, upload, onDone, choose, shoot)
        dating -> guaranteeStep(b, upload) { dating = false }
        else -> keptReceipt(b, upload, reader, onDone, { dating = true }, ::read)
    }
}

@Composable
private fun newReceipt(b: Booking, upload: Busy, onDone: () -> Unit, choose: () -> Unit, shoot: () -> Unit) = FrameParts(nameOf(b), at = "receipt-new", back = onDone, foot = { BackBtn(onDone) }) {
    val books = App.books
    val attach = t("Attach a photo of the receipt and you will find it with this transaction again.")
    Said(if (books.confided(b.account) && books.data.ki.receipts) "$attach ${t("Your AI also reads what is on it.")}" else attach)
    Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
        Btn(t("Choose a file"), GlimGlyphs.upload, Modifier.weight(1f), enabled = !upload.on, onClick = choose)
        Btn(t("Take a photo"), Glyphs.receipt, Modifier.weight(1f), main = true, enabled = !upload.on, busy = upload.on, onClick = shoot)
    }
}

/** What a receipt has turned out to be. One is taken for a photo until it cannot be drawn. */
private enum class Kept { Photo, Paper, Lost }

@Composable
private fun keptReceipt(b: Booking, upload: Busy, reader: Busy, onDone: () -> Unit, onDate: () -> Unit, read: suspend (Paper) -> Unit): FrameParts {
    val session = App.session
    val books = App.books
    val context = LocalContext.current
    var kept by remember { mutableStateOf(Kept.Photo) }
    val reading = session.view.readings[b.id]
    val others = if (reading == null || b.split != null) emptyList() else books.othersOn(reading, b)
    fun again() = session.run {
        if (!books.data.ki.receipts && !session.tellConfirmed(command("ki", "patch" to mapOf("receipts" to true)))) return@run
        session.keptReceipt(b.id)?.let { read(it) }
    }
    fun remove() = session.run {
        if (upload.run { session.attempt { session.send("bookings/${b.id}/receipt?since=${session.since}", method = "DELETE") } } == null) return@run
        session.view.readings -= b.id
        onDone()
        session.sayDone(t("The receipt has been removed."))
    }
    return FrameParts(
        nameOf(b),
        at = "receipt",
        back = onDone,
        foot = {
            Drop(t("Remove"), t("Really remove?"), enabled = !upload.on) { remove() }
            BackBtn(onDone)
            if (!reader.on && others.isNotEmpty()) Btn(t("Split it like this"), GlimGlyphs.modules, main = true, enabled = !upload.on) { session.run { if (upload.run { session.divide(b, piecesOf(others)) }) onDone() } }
        },
    ) {
        ListRow(t("Warranty until"), sub = b.guarantee?.let(::farDay) ?: t("I'll remind you in good time"), tile = { ArtTile("z-kalender") }, onClick = onDate)
        when (kept) {
            Kept.Photo -> Photo(b) { session.run { kept = if (session.attempt { session.server.load("bookings/${b.id}/receipt") }?.let(::isPdf) == true) Kept.Paper else Kept.Lost } }
            Kept.Lost -> Btn(t("Try again"), GlimGlyphs.retry, wide = true) { kept = Kept.Photo }
            Kept.Paper -> ListRow(t("Open the receipt"), sub = "PDF", tile = { ArtTile("beleg") }) { session.run { session.attempt { session.server.load("bookings/${b.id}/receipt") }?.let { context.showPdf(session, it) } } }
        }
        when {
            reader.on -> Typing()
            others.isNotEmpty() -> {
                Said(t("Your AI has read that not everything belongs to {category}:", "category" to named(b.sub ?: b.category ?: NO_CATEGORY)))
                Rows { for (item in others) ListRow(item.name, sub = item.place?.label, value = money(item.amount), tile = { CategoryTile(item.place?.category, item.place?.sub) }) }
            }
            b.split != null -> Unit
            reading != null -> Small(books.whyWhole(reading, b), align = TextAlign.Center)
            books.confided(b.account) && kept == Kept.Photo -> ListRow(t("Let the AI read it"), tile = { ArtTile("c-ki") }, plain = true) { again() }
        }
    }
}

private val PAPER = Color(0xFFFBF9F4)

/** The photo on a strip of paper. [onFail] hears of one that did not come or cannot be drawn. */
@Composable
private fun Photo(b: Booking, onFail: () -> Unit) = Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
    val context = LocalContext.current
    val url = App.session.server.url("api/bookings/${b.id}/receipt").toString()
    // A new photo has the address of the one before, and none of them stays on the phone.
    val request = remember(url) { ImageRequest.Builder(context).data(url).diskCachePolicy(CachePolicy.DISABLED).memoryCachePolicy(CachePolicy.DISABLED).build() }
    val name = t("Receipt from {name} for {amount}", "name" to nameOf(b), "amount" to money(-b.amount))
    AsyncImage(
        request,
        name,
        LocalPictures.current,
        Modifier.widthIn(max = 272.dp).fillMaxWidth().background(PAPER, Torn).padding(start = 18.dp, end = 18.dp, top = 20.dp, bottom = 26.dp),
        onError = { onFail() },
        contentScale = ContentScale.FillWidth,
    )
}

/** Paper that was torn off a roll, with teeth along its lower edge. */
private object Torn : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val teeth = (size.width / with(density) { 12.dp.toPx() }).roundToInt().coerceAtLeast(1)
        val half = size.width / teeth / 2
        return Outline.Generic(
            Path().apply {
                lineTo(size.width, 0f)
                lineTo(size.width, size.height - half)
                for (i in 2 * teeth - 1 downTo 0) lineTo(i * half, if (i % 2 == 1) size.height else size.height - half)
                close()
            },
        )
    }
}

@Composable
private fun guaranteeStep(b: Booking, upload: Busy, back: () -> Unit): FrameParts {
    val session = App.session
    val usual = usualEnd(b.day)
    var day by rememberSaveable { mutableStateOf(b.guarantee ?: usual) }
    fun put(until: String) = session.run { if (upload.run { session.patchBooking(b.id, "guarantee" to until) }) back() }
    fun drop() = session.run {
        if (!upload.run { session.patchBooking(b.id, "guarantee" to JsonNull) }) return@run
        back()
        session.sayDone(t("The warranty has been removed."))
    }
    return FrameParts(
        t("How long does the warranty last?"),
        at = "receipt-guarantee",
        back = back,
        foot = {
            if (b.guarantee == null) BackBtn(back) else Btn(t("Remove"), GlimGlyphs.trash, enabled = !upload.on) { drop() }
            Btn(t("Save"), GlimGlyphs.save, main = true, enabled = !upload.on) { put(day) }
        },
    ) {
        ListRow(t("Two years"), sub = t("Until {day}", "day" to farDay(usual)), tile = { ArtTile("z-kalender") }, plain = true, picked = b.guarantee == usual) { put(usual) }
        DateWheels(t("Another day"), day, "${b.day.take(4).toInt() + LONGEST_GUARANTEE}-12-31", first = b.day) { day = it }
    }
}
