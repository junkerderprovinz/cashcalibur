package cashcalibur.halleluja.design.ui

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.speech.RecognizerIntent
import android.webkit.MimeTypeMap
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.FileProvider
import androidx.core.net.toUri
import cashcalibur.halleluja.design.CashCaliburApp
import cashcalibur.halleluja.design.Messages
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.words.Words
import cashcalibur.halleluja.design.words.t
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.RequestBody
import okio.BufferedSink
import okio.buffer
import okio.source

private const val SHORT = 64 * 1024L

/** A file somebody chose. It is read while it goes out, so a large backup never lies in memory as a whole. */
class Picked(val name: String, val type: String?, val size: Long, private val from: ContentResolver, val uri: Uri) {
    val body: RequestBody = object : RequestBody() {
        override fun contentType(): MediaType? = type?.toMediaTypeOrNull()
        override fun contentLength(): Long = size
        override fun writeTo(sink: BufferedSink) {
            open().source().use(sink::writeAll)
        }
    }

    fun open(): InputStream = try {
        from.openInputStream(uri) ?: throw IOException("$uri is gone")
    } catch (e: SecurityException) {
        throw IOException(e)
    }

    /** What a short text says, or null where this is none or cannot be read. */
    suspend fun text(): String? = withContext(Dispatchers.IO) {
        try {
            open().source().buffer().use { if (it.request(SHORT)) null else it.readUtf8() }
        } catch (e: IOException) {
            null
        }
    }

    /** Tells this file from any other one. */
    val mark: String get() = "$name $size $uri"
}

/** The file at an address another app has handed out. */
fun pickedFrom(from: ContentResolver, uri: Uri): Picked {
    val columns = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
    val (name, size) = from.query(uri, columns, null, null, null)?.use { found ->
        if (found.moveToFirst()) found.getString(0) to (if (found.isNull(1)) -1L else found.getLong(1)) else null
    } ?: (null to -1L)
    return Picked(name ?: uri.lastPathSegment.orEmpty(), from.getType(uri), size, from, uri)
}

/** Lets somebody choose a file of one of the [types]. Nothing comes back when they think better of it. */
@Composable
fun rememberFilePick(vararg types: String, onPick: (Picked) -> Unit): () -> Unit {
    val from = LocalContext.current.contentResolver
    val session = App.session
    val picked by rememberUpdatedState(onPick)
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) picked(pickedFrom(from, uri)) }
    return { session.reach { launcher.launch(arrayOf(*types)) } }
}

/** Lets somebody pick a photo that is on the phone. */
@Composable
fun rememberPhotoPick(onPick: (Uri) -> Unit): () -> Unit {
    val session = App.session
    val picked by rememberUpdatedState(onPick)
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri -> if (uri != null) picked(uri) }
    return { session.reach { launcher.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) } }
}

private const val SHOTS = "shots"
private const val DOWNLOAD = "download"

/** Another app gets to one file of this one and to nothing beside it. */
private fun Context.lend(file: File): Uri = FileProvider.getUriForFile(this, "$packageName.files", file)

private fun Context.shelf(name: String): File = File(cacheDir, SHOTS).apply { mkdirs() }.resolve(name)

/** Throws away the receipts that are still in the cache. */
@Composable
fun ForgetReceipts() {
    val context = LocalContext.current
    LaunchedEffect(Unit) { withContext(Dispatchers.IO) { File(context.cacheDir, SHOTS).deleteRecursively() } }
}

/** Takes a photo with the camera app. The next one takes the place of the last. */
@Composable
fun rememberCamera(onPick: (Picked) -> Unit): () -> Unit {
    val context = LocalContext.current
    val session = App.session
    val picked by rememberUpdatedState(onPick)
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { taken ->
        val file = context.shelf("receipt.jpg")
        if (taken && file.length() > 0) picked(Picked(file.name, "image/jpeg", file.length(), context.contentResolver, context.lend(file)))
    }
    return { session.reach { launcher.launch(context.lend(context.shelf("receipt.jpg").apply { delete() })) } }
}

/** Runs what another app has to do, and says so where the phone has none for it. Tells whether it did. */
private fun Session.reach(launch: () -> Unit): Boolean = try {
    launch()
    true
} catch (e: ActivityNotFoundException) {
    say(t("Your phone has no app for this."))
    false
}

/** Opens a page in the browser of the phone. Tells whether there is one. */
fun Context.browse(session: Session, address: String): Boolean = session.reach { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(address))) }

/** Keeps a file where somebody wants it on the phone. [onDone] comes once it is there or nobody wants it any more. */
@Composable
fun rememberSave(onDone: () -> Unit = {}): (name: String, type: String, write: (OutputStream) -> Unit) -> Unit {
    val from = LocalContext.current.contentResolver
    val session = App.session
    var waiting: ((OutputStream) -> Unit)? by remember { mutableStateOf(null) }
    var called by rememberSaveable { mutableStateOf("") }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val uri = result.data?.data
        val write = waiting
        waiting = null
        if (uri == null || write == null) {
            onDone()
            return@rememberLauncherForActivityResult
        }
        session.run {
            val kept = put(from, uri, write)
            onDone()
            session.say(if (kept) t("{name} is saved.", "name" to called) else t("The file couldn't be saved there. Try another folder."))
        }
    }
    return { name, type, write ->
        waiting = write
        called = name
        val asked = session.reach { launcher.launch(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(type).putExtra(Intent.EXTRA_TITLE, name)) }
        if (!asked) onDone()
    }
}

private suspend fun put(to: ContentResolver, uri: Uri, write: (OutputStream) -> Unit): Boolean = withContext(Dispatchers.IO) {
    try {
        (to.openOutputStream(uri, "wt") ?: throw IOException("$uri is gone")).use(write)
        true
    } catch (e: IOException) {
        false
    } catch (e: SecurityException) {
        false
    }
}

/** Fetches the file at a path of the server and asks where to keep it. Until then it lies in the cache. */
@Composable
fun rememberDownload(): suspend (path: String, method: String) -> Unit {
    val context = LocalContext.current
    val session = App.session
    val save = rememberSave { context.shelf(DOWNLOAD).delete() }
    return { path, method ->
        val file = context.shelf(DOWNLOAD)
        val name = session.attempt { session.server.fetch(path, method, file) }
        if (name == null) {
            file.delete()
        } else {
            save(name, MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.')) ?: "application/octet-stream") { out -> file.inputStream().use { it.copyTo(out) } }
        }
    }
}

/** Shows a PDF in the app the phone has for it. It lies in the cache of this app until the next one. */
suspend fun Context.showPdf(session: Session, bytes: ByteArray) {
    val file = shelf("receipt.pdf")
    withContext(Dispatchers.IO) { file.writeBytes(bytes) }
    session.reach { startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(lend(file), "application/pdf").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)) }
}

/** Hands a [text] to another app, such as one for messages. */
fun Context.share(text: String, subject: String? = null) {
    val intent = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
    if (subject != null) intent.putExtra(Intent.EXTRA_SUBJECT, subject)
    startActivity(Intent.createChooser(intent, null))
}

/** Opens the mail app with what the [address] says, one that starts with mailto. */
fun Context.mail(session: Session, address: String) = session.reach { startActivity(Intent(Intent.ACTION_SENDTO, address.toUri())) }

/** Puts [text] on the clipboard and says [done]. A [secret] one does not show in the preview of the phone. */
fun Context.copy(session: Session, text: String, done: String, secret: Boolean = false) {
    val clip = ClipData.newPlainText(null, text)
    if (secret) clip.description.extras = android.os.PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
    getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
    session.say(done)
}

/** Listens with the dictation of the phone, or is null where it has none. */
@Composable
fun rememberDictation(onHeard: (String) -> Unit): (() -> Unit)? {
    val context = LocalContext.current
    val session = App.session
    val heard by rememberUpdatedState(onHeard)
    val listen = remember(Words.language) {
        Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE, Words.language.locale.toLanguageTag())
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        result.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()?.trim()?.ifEmpty { null }?.let(heard)
    }
    val hears = remember { listen.resolveActivity(context.packageManager) != null }
    return if (hears) ({ session.reach { launcher.launch(listen) } }) else null
}

/** Whether this phone shows notifications, and what turns them on and off. */
class Hearing(val on: Boolean, val set: (Boolean) -> Unit)

/** Asks for the leave to show notifications where Android wants that. */
@Composable
fun rememberMessages(): Hearing {
    val messages = (LocalContext.current.applicationContext as CashCaliburApp).messages
    val phone = App.phone
    val session = App.session
    fun answered() = if (messages.allowed) messages.hear() else session.say(t("CashCalibur isn't allowed to show notifications. You can allow it in the settings of your phone."))
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { answered() }
    return Hearing(phone.hears && messages.allowed) { on ->
        if (!on) messages.hush() else if (messages.allowed || Messages.PERMISSION == null) answered() else launcher.launch(Messages.PERMISSION)
    }
}
