package cashcalibur.halleluja.design.ui.accounts

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.BankQuestion
import cashcalibur.halleluja.design.data.BankStep
import cashcalibur.halleluja.design.logic.flickerCode
import cashcalibur.halleluja.design.logic.frames
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.Blank
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Pick
import cashcalibur.halleluja.design.ui.Rows
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.Seg
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import kotlinx.coroutines.delay

/** What the bank wants to know while somebody signs in there. */
@Composable
internal fun Asked(name: String, q: BankQuestion, stop: () -> Unit, answer: (String) -> Unit, frame: Frame) {
    val at = q.nr.toString()
    when {
        q.step == BankStep.Method -> frame(
            FrameParts(t("How do you approve?"), at = at, back = stop, foot = { BackBtn(stop) }) {
                Rows { for (method in q.methods) ListRow(method.name, plain = true) { answer(method.id) } }
            },
        )
        q.step == BankStep.Device && q.devices.isNotEmpty() -> frame(
            FrameParts(t("On which device?"), at = at, back = stop, foot = { BackBtn(stop) }) {
                Rows { for (device in q.devices) ListRow(device, tile = { ArtTile(PHONE) }, plain = true) { answer(device) } }
            },
        )
        q.step == BankStep.Device -> ToType(t("On which device?"), t("Name of the device"), at, stop, answer, frame) {
            Said(t("The bank doesn't say which devices you have. What is yours called there?"))
        }
        q.step == BankStep.Tan -> ToType(name, "TAN", at, stop, answer, frame) { Challenge(q) }
        else -> {
            val confirms = q.step == BankStep.Confirm
            frame(
                FrameParts(name, at = at, back = stop, foot = { if (confirms && q.button) ForwardFoot(stop, t("I've approved it"), GlimGlyphs.check) { answer("ok") } else BackBtn(stop) }) {
                    if (!confirms) AskingBank()
                    else Blank(t("Approve the sign-in in your banking app"), picture = { ArtTile(PHONE, big = true) }) { if (q.text.isNotEmpty()) Remark(q.text) }
                },
            )
        }
    }
}

private const val PHONE = "c-smartphone"

/** Asks for something to type. It is gone with the question it belongs to. */
@Composable
private fun ToType(title: String, label: String, at: String, stop: () -> Unit, answer: (String) -> Unit, frame: Frame, about: @Composable ColumnScope.() -> Unit) {
    var typed by remember(at) { mutableStateOf("") }
    val go = { answer(typed.trim()) }
    frame(
        FrameParts(title, at = at, back = stop, foot = { ForwardFoot(stop, t("Continue"), GlimGlyphs.forward, typed.isNotBlank(), onForward = go) }) {
            about()
            Field(label, typed, { typed = it }, typed = Typed.Code, focus = true, onDone = if (typed.isBlank()) null else go)
        },
    )
}

/** What the bank sends along for the TAN. A picture is as large as the window, since a generator or a phone reads it from the screen. */
@Composable
private fun ColumnScope.Challenge(q: BankQuestion) {
    if (q.wrong) Note(t("The bank didn't accept this TAN."), tone = GlimNoticeTone.Warn)
    Said(q.text.ifEmpty { t("The bank wants a TAN from you.") })
    val picture = remember(q.picture) { q.picture?.let(::pictureIn) }
    if (picture != null) {
        Image(
            picture,
            t("Picture for your TAN generator"),
            Modifier.align(Alignment.CenterHorizontally).fillMaxWidth().widthIn(max = 360.dp).background(Color.White).padding(GlimMetrics.space5),
            contentScale = ContentScale.FillWidth,
        )
    }
    val code = remember(q.flicker) { q.flicker?.let(::flickerCode) }
    if (code != null) Flicker(code)
}

/** The picture inside a data address. */
private fun pictureIn(address: String): ImageBitmap? {
    val bytes = Base64.decode(address.substringAfter(','), Base64.DEFAULT)
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
}

private const val FRAME = 50L
private const val BARS = 5

/** The flashing bars a TAN generator reads when it is held against them. Its sensors lie apart by a fixed distance, so the width can be set. */
@Composable
private fun ColumnScope.Flicker(code: String) {
    val pictures = remember(code) { frames(code) }
    var at by remember(code) { mutableIntStateOf(0) }
    var width by rememberSaveable { mutableIntStateOf(220) }
    val name = t("Flashing graphic for your TAN generator")
    LaunchedEffect(code) {
        while (true) {
            delay(FRAME)
            at = (at + 1) % pictures.size
        }
    }
    Canvas(Modifier.align(Alignment.CenterHorizontally).semantics { contentDescription = name; role = Role.Image }.size(width.dp, 130.dp).background(Color.Black).padding(12.dp)) {
        val gap = 14.dp.toPx()
        val wide = (size.width - gap * (BARS - 1)) / BARS
        pictures[at].forEachIndexed { i, on -> if (on) drawRect(Color.White, Offset(i * (wide + gap), 0f), Size(wide, size.height)) }
    }
    Seg(t("Width of the graphic"), listOf(Pick(160, t("Narrow")), Pick(220, t("Medium")), Pick(280, t("Wide"))), width) { width = it }
}
