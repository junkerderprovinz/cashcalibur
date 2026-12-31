package cashcalibur.halleluja.design.ui.bookings

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Reading
import cashcalibur.halleluja.design.logic.shrunk
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.Picked
import java.io.ByteArrayOutputStream
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.decodeFromJsonElement
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody

private const val LONGEST = 2000
private const val QUALITY = 85

/** A receipt on its way to the server. Only a photo can be read by the assistant, a PDF goes out as it is. */
internal class Paper(val body: RequestBody, val mark: String, val isPhoto: Boolean)

/** Brings a photo to the size the assistant takes and leaves behind what the camera wrote into it, such as the place. */
internal suspend fun paperOf(files: ContentResolver, picked: Picked): Paper = withContext(Dispatchers.IO) {
    try {
        val photo = ImageDecoder.decodeBitmap(ImageDecoder.createSource(files, picked.uri)) { decoder, info, _ ->
            val (width, height) = shrunk(info.size.width, info.size.height, LONGEST)
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetSize(width, height)
        }
        val bytes = ByteArrayOutputStream().also { photo.compress(Bitmap.CompressFormat.JPEG, QUALITY, it) }.toByteArray()
        Paper(photoBody(bytes), picked.mark, isPhoto = true)
    } catch (e: IOException) {
        Paper(picked.body, picked.mark, isPhoto = false)
    }
}

private fun photoBody(bytes: ByteArray) = bytes.toRequestBody("image/jpeg".toMediaType())

/** The receipt a booking has, for the assistant to read. */
internal suspend fun Session.keptReceipt(id: String): Paper? = attempt { server.load("bookings/$id/receipt") }?.let { Paper(photoBody(it.bytes), id, isPhoto = true) }

/**
 * Lets the assistant read a photo. It is about a booking or the account of a new one, which [of] names, since whoever
 * holds the account decides whether the assistant may know of it.
 */
internal suspend fun Session.readReceipt(paper: Paper, of: String): Reading? = attempt { WIRE.decodeFromJsonElement<Reading>(server.upload("POST", "ki/receipt?$of", paper.body, paper.mark)) }

internal suspend fun Session.attachReceipt(id: String, paper: Paper): Boolean = attempt { changed { server.upload("PUT", "bookings/$id/receipt?since=$since", paper.body, paper.mark) } } != null
