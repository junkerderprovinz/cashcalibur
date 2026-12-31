package cashcalibur.halleluja.design.ui.people

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.Rect
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.core.graphics.createBitmap
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.logic.middleOf
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Face
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberPhotoPick
import cashcalibur.halleluja.design.words.sentence
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.util.Base64
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val SIDE = 512
private const val QUALITY = 85

/**
 * The middle of a photo, small and upright. Drawing it anew leaves behind what the camera wrote into the file, such as
 * the place. Null for a file the phone cannot open.
 */
private suspend fun portraitFrom(files: ContentResolver, photo: Uri): ByteArray? = withContext(Dispatchers.IO) {
    try {
        val middle = ImageDecoder.decodeBitmap(ImageDecoder.createSource(files, photo)) { decoder, info, _ ->
            val cut = middleOf(info.size.width, info.size.height, SIDE)
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetSize(cut.width, cut.height)
            decoder.crop = Rect(cut.left, cut.top, cut.left + SIDE, cut.top + SIDE)
        }
        val portrait = createBitmap(SIDE, SIDE)
        // What is transparent would turn black in a JPEG.
        Canvas(portrait).run {
            drawColor(Color.WHITE)
            drawBitmap(middle, 0f, 0f, null)
        }
        ByteArrayOutputStream().also { portrait.compress(Bitmap.CompressFormat.JPEG, QUALITY, it) }.toByteArray()
    } catch (e: IOException) {
        null
    }
}

/** The step in which a person gets a name and a picture. What is there stays unless somebody picks another one. */
@Composable
internal fun looksParts(p: Person, title: String, onDone: () -> Unit, back: (() -> Unit)? = null): FrameParts {
    val session = App.session
    val files = LocalContext.current.contentResolver
    val busy = rememberBusy()
    var name by rememberSaveable { mutableStateOf(p.name) }
    var taken: ByteArray? by rememberSaveable { mutableStateOf(null) }
    var none by rememberSaveable { mutableStateOf(false) }
    val pick = rememberPhotoPick { uri ->
        session.run {
            busy.run {
                val photo = portraitFrom(files, uri)
                if (photo == null) session.say(sentence("picture_unknown")) else taken = photo
            }
        }
    }
    return FrameParts(
        title,
        at = "looks",
        back = back,
        foot = {
            SaveFoot(enabled = !busy.on && name.isNotBlank(), busy = busy.on) {
                val picture = taken?.let { mapOf("photo" to Base64.getEncoder().encodeToString(it)) } ?: if (none) "none" else null
                session.run {
                    busy.run {
                        if (session.tell(command("putPerson", "id" to p.id, "name" to name.trim(), "picture" to picture))) {
                            onDone()
                            session.say(t("Saved."))
                        }
                    }
                }
            }
        },
    ) {
        val shown = if (none) p.copy(figure = null, photo = null) else p
        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { Face(shown, name.trim().ifEmpty { App.books.nameOf(p) }, big = true, taken = taken) }
        Field(t("Name"), name, { name = it }, typed = Typed.Name, onDone = {})
        Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
            Btn(t("Photo"), GlimGlyphs.fileImage, Modifier.weight(1f), enabled = !busy.on, onClick = pick)
            if (taken != null || shown.photo != null) {
                Btn(t("No picture"), GlimGlyphs.close, Modifier.weight(1f)) {
                    taken = null
                    none = true
                }
            }
        }
    }
}
