package cashcalibur.halleluja.design.data

import cashcalibur.halleluja.design.net.WIRE
import java.time.Instant
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement
import okhttp3.MultipartBody
import okhttp3.RequestBody

/** When the server backs itself up and how many it keeps. An empty [folder] is the one in its data. */
@Serializable
data class Plan(val on: Boolean = true, val everyDays: Int = 1, val at: String = "03:00", val keep: Int = 7, val folder: String = "")

/** The keys and the access to banks go along while [carry] is on, which takes a password. */
@Serializable
data class BackupSettings(val plan: Plan = Plan(), val carry: Boolean = false)

@Serializable
data class Backup(val name: String, val at: String, val size: Long) {
    val made: Instant get() = Instant.parse(at)
}

/** The backups on the server, the newest first. The receipts of the [lost] bookings are missing from the last one. */
@Serializable
data class KeptBackups(val trouble: String? = null, val lost: List<String> = emptyList(), val list: List<Backup> = emptyList())

/** Somebody whose second factor did not come along with a backup. */
@Serializable
data class Unguarded(val name: String = "", val owner: Boolean = false)

/** What a restored backup has changed. What was there [before] is a backup by that name. */
@Serializable
data class Restored(val before: String? = null, val unguarded: List<Unguarded> = emptyList())

val Reply.backupSettings: BackupSettings? get() = backups?.let { WIRE.decodeFromJsonElement(it) }

suspend fun Session.keptBackups(): KeptBackups = WIRE.decodeFromJsonElement(server.ask("GET", "backups"))

/** Puts a backup the server keeps in place of everything that is here. Null when somebody closes the question for the password. */
suspend fun Session.restore(name: String, password: String?): Restored? = restored {
    val path = server.address.newBuilder().addPathSegment(name).build().encodedPathSegments.last()
    server.ask("POST", "backups/$path/restore", JsonObject(if (password == null) emptyMap() else mapOf("password" to JsonPrimitive(password))), patient = true)
}

/** The same with a file from the phone, which [mark] tells from any other one. The server reads the password before the [file]. */
suspend fun Session.restoreFile(name: String, file: RequestBody, mark: String, password: String?): Restored? = restored {
    val form = MultipartBody.Builder().setType(MultipartBody.FORM).apply { if (password != null) addFormDataPart("password", password) }.addFormDataPart("file", name, file).build()
    server.upload("POST", "backups/restore", form, mark, patient = true)
}

private suspend fun Session.restored(send: suspend () -> JsonElement): Restored? {
    val done = access.confirmed { WIRE.decodeFromJsonElement<Restored>(send()) } ?: return null
    enter()
    return done
}
