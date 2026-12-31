package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Haul
import cashcalibur.halleluja.design.logic.Place
import cashcalibur.halleluja.design.logic.Role
import cashcalibur.halleluja.design.logic.Table
import cashcalibur.halleluja.design.logic.Target
import cashcalibur.halleluja.design.logic.arrived
import cashcalibur.halleluja.design.logic.choices
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.Busy
import cashcalibur.halleluja.design.ui.Picked
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.decodeFromJsonElement
import okhttp3.MultipartBody
import okhttp3.RequestBody

internal sealed interface MoveStep {
    data object File : MoveStep
    data object Columns : MoveStep
    data object Map : MoveStep
    data object Account : MoveStep
    data class Category(val at: Int) : MoveStep
}

@Serializable
private class Moved(val added: Int = 0)

/** What somebody has chosen on the way from another app into this one. */
@Stable
internal class MovingIn(private val session: Session, private val busy: Busy) {
    var from: OldApp? by mutableStateOf(null)
    var step: MoveStep by mutableStateOf(MoveStep.File)
    var haul: Haul? by mutableStateOf(null)
        private set
    var table: Table? by mutableStateOf(null)
        private set
    private var file: Picked? = null
    private var columns: Map<Role, Int>? = null

    /** Where the bookings go that name no account. Empty stands for a new one. */
    private var to: String? = null

    fun toTiles() {
        from = null
        step = MoveStep.File
    }

    fun choose(picked: Picked) {
        file = picked
        columns = null
        to = null
        haul = null
        session.run { look() }
    }

    fun name(columns: Map<Role, Int>) {
        this.columns = columns
        session.run { look() }
    }

    /** Puts the bookings without an account elsewhere. The server looks again then, since it depends on that which are new. */
    fun put(account: String) {
        if (busy.on) return
        session.run {
            val before = to
            to = account
            look()
            if (step == MoveStep.Account) to = before
        }
    }

    fun place(at: Int, place: Place) {
        val seen = haul ?: return
        val target = place.category?.let { Target(it, place.sub) }
        haul = seen.copy(categories = seen.categories.mapIndexed { i, c -> if (i == at) c.copy(place = target) else c })
        step = MoveStep.Map
    }

    private suspend fun look() = busy.run {
        val (app, picked) = from to file
        val seen = session.attempt { WIRE.decodeFromJsonElement<Haul>(send { path, form, mark -> session.server.upload("POST", "move-in/look?$path", form, mark) }) } ?: return@run
        // Somebody who went back meanwhile is past this answer.
        if (from != app || file != picked) return@run
        if (seen.unclear != null) {
            table = seen.unclear
            step = MoveStep.Columns
        } else {
            haul = seen
            step = MoveStep.Map
        }
    }

    fun take() {
        val app = checkNotNull(from).title
        val accounts = haul?.accounts.orEmpty()
        session.run {
            busy.run {
                val said = session.attempt {
                    session.changed { send { path, form, mark -> session.server.upload("POST", "move-in?$path&since=${session.since}", form, mark) } }
                } ?: return@run
                session.close()
                session.say(arrived(WIRE.decodeFromJsonElement<Moved>(said).added, accounts, app))
            }
        }
    }

    /** The server reads a form in order and wants to know the choices before the file. */
    private suspend fun send(upload: suspend (path: String, form: RequestBody, mark: String) -> JsonElement): JsonElement {
        val picked = checkNotNull(file)
        val choices = choices(columns, to, haul?.categories).toString()
        val form = MultipartBody.Builder().setType(MultipartBody.FORM).addFormDataPart("choices", choices).addFormDataPart("file", picked.name, picked.body).build()
        return upload("from=${checkNotNull(from).id}", form, "${picked.mark} $choices")
    }
}
