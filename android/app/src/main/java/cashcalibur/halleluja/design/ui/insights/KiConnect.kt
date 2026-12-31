package cashcalibur.halleluja.design.ui.insights

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Connecting
import cashcalibur.halleluja.design.logic.OWN_SERVER
import cashcalibur.halleluja.design.logic.Service
import cashcalibur.halleluja.design.logic.goesTo
import cashcalibur.halleluja.design.logic.hostIn
import cashcalibur.halleluja.design.logic.serviceOf
import cashcalibur.halleluja.design.logic.servicesLike
import cashcalibur.halleluja.design.logic.usualAddress
import cashcalibur.halleluja.design.net.Refused
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.ArtTile
import cashcalibur.halleluja.design.ui.BackBtn
import cashcalibur.halleluja.design.ui.BrandMark
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.ConnectionRow
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.ForwardFoot
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Note
import cashcalibur.halleluja.design.ui.Nothing
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SearchField
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.TileChoice
import cashcalibur.halleluja.design.ui.Tiles
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberTrial
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimNoticeTone
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.decodeFromJsonElement

@Serializable
private class Model(val id: String, val name: String)

/** What a service without a list of its models answers when it is asked for one. */
private val LISTLESS = setOf("model_unknown", "service_unclear")

/** From here on a list of models wants a search. */
private const val MANY = 12

private enum class KiStep { Services, Form, Models }

/** Connects a service for the assistant. Nothing typed here is remembered beyond the window, since the key belongs to nobody but the server. */
@Composable
fun KiConnectWindow(edit: Boolean) {
    val session = App.session
    val ki = App.books.data.ki
    val busy = rememberBusy()
    var service by remember { mutableStateOf(if (edit) serviceOf(ki.service) else null) }
    var step by remember { mutableStateOf(if (service == null) KiStep.Services else KiStep.Form) }
    var address by remember { mutableStateOf(ki.address) }
    var key by remember { mutableStateOf("") }
    var models by remember { mutableStateOf(emptyList<Model>()) }

    fun pick(id: String) {
        val picked = serviceOf(id)!!
        address = if (id == ki.service) ki.address else usualAddress(picked, session.server.address.host)
        key = ""
        service = picked
        step = KiStep.Form
    }

    fun list(to: Connecting) = session.run {
        busy.run {
            models = session.attempt { session.modelsOf(to.access(ki)) } ?: return@run
            step = KiStep.Models
        }
    }

    fun take(to: Connecting, model: String) = session.run {
        busy.run {
            val access = JsonObject(to.access(ki) + ("model" to JsonPrimitive(model)))
            session.attempt { session.server.ask("POST", "ki/check", access) } ?: return@run
            if (!session.tellConfirmed(command("ki", "patch" to to.patch(ki, model)))) return@run
            key = ""
            session.close()
            session.say(t("{name} is connected.|service", "name" to to.service.name))
        }
    }

    val chosen = service
    val to = chosen?.let { Connecting(it, address, key) }
    SheetFrame(
        when {
            to == null || step == KiStep.Services -> servicesStep(ki.service, ::pick)
            step == KiStep.Form -> FrameParts(
                to.service.name,
                at = "form",
                back = { step = KiStep.Services },
                foot = { ForwardFoot({ step = KiStep.Services }, if (busy.on) t("Checking") else t("Continue"), GlimGlyphs.forward, to.isReady(ki), busy.on) { list(to) } },
            ) { AccessForm(to, ki, address, { address = it }, key) { key = it } }
            models.isEmpty() -> nameStep(to.service, ki.model.takeIf { to.service.id == ki.service }.orEmpty(), busy.on, { step = KiStep.Form }) { take(to, it) }
            else -> modelStep(models, ki.model.takeIf { to.service.id == ki.service }, busy.on, { step = KiStep.Form }) { take(to, it) }
        },
    )
}

private suspend fun Session.modelsOf(access: JsonObject): List<Model> = try {
    WIRE.decodeFromJsonElement(server.ask("POST", "ki/models", access))
} catch (e: Refused) {
    if (e.code in LISTLESS) emptyList() else throw e
}

@Composable
private fun servicesStep(selected: String?, onPick: (String) -> Unit): FrameParts {
    var find by remember { mutableStateOf("") }
    val hits = servicesLike(find)
    return FrameParts(t("Connect an AI"), at = "services") {
        SearchField(t("Search for a service"), find, hint = t("Name of the service")) { find = it }
        val (own, net) = t("Local") to t("Online service")
        val tiles = hits.map { TileChoice(it.id, it.name, if (it.own) own else net, it.mark, GlimGlyphs.server) }
        Tiles(tiles, groups = listOf(own, net).filter { group -> tiles.any { it.group == group } }, selected = selected, onPick = onPick)
        if (hits.isEmpty()) Nothing(t("I can't find this service. If it speaks the OpenAI API, you can connect it with “Other” and its address."))
    }
}

@Composable
private fun AccessForm(to: Connecting, ki: Ki, address: String, onAddress: (String) -> Unit, key: String, onKey: (String) -> Unit) {
    val service = to.service
    if (service.asksAddress) {
        Field(t("Address"), address, onAddress, glyph = GlimGlyphs.server, hint = t("Address, such as {address}", "address" to (service.address ?: t("http://ai-server:11434"))), typed = Typed.Address)
    }
    if (service.takesKey) {
        val label = if (service.own) t("Key, if needed") else t("Key")
        Field(label, key, onKey, glyph = GlimGlyphs.key, hint = if (to.keeps(ki)) t("Key is saved") else label, typed = Typed.Secret)
    }
    // A server of one's own can stand anywhere, so its address decides who gets to see the bookings.
    val reader = if (service.own) goesTo(address) else service.reader
    if (reader == null) Note(t("Your transactions stay on your server."), tone = GlimNoticeTone.Ok) else Note(t("For every answer, transactions go to {reader}.", "reader" to reader), tone = GlimNoticeTone.Warn)
}

/** Asks for the name of a model where the service does not say which there are. */
@Composable
private fun nameStep(service: Service, was: String, busy: Boolean, back: () -> Unit, onTake: (String) -> Unit): FrameParts {
    var model by remember { mutableStateOf(was) }
    return FrameParts(
        t("Which model?"),
        at = "name",
        back = back,
        foot = { ForwardFoot(back, if (busy) t("Checking") else t("Connect"), GlimGlyphs.link, model.isNotBlank(), busy) { onTake(model.trim()) } },
    ) {
        Said(t("{name} doesn't say which models there are. Please enter the name yourself.", "name" to service.name))
        Field(t("Name of the model"), model, { model = it }, glyph = Glyphs.ki, typed = Typed.Code, focus = true)
    }
}

@Composable
private fun modelStep(models: List<Model>, selected: String?, busy: Boolean, back: () -> Unit, onTake: (String) -> Unit): FrameParts {
    var find by remember { mutableStateOf("") }
    val hits = models.filter { it.name.contains(find.trim(), ignoreCase = true) }
    return FrameParts(
        t("Which model?"),
        at = "models",
        back = back,
        foot = { if (busy) Btn(t("Checking"), GlimGlyphs.sync, main = true, busy = true) {} else BackBtn(back) },
        list = {
            items(hits) { ListRow(it.name, tile = { ArtTile("c-chip") }, picked = it.id == selected, plain = true) { if (!busy) onTake(it.id) } }
            if (hits.isEmpty()) item { Nothing(t("I can't find this model.")) }
        },
    ) { if (models.size > MANY) SearchField(t("Search for a model"), find, hint = t("Name of the model")) { find = it } }
}

/** The service that answers for the assistant, while one is connected. */
@Composable
fun KiRow() {
    val session = App.session
    val ki = App.books.data.ki
    val trial = rememberTrial()
    val service = serviceOf(ki.service) ?: return
    val brand = App.phone.looks.brands[service.mark]
    ConnectionRow(
        name = if (service.id == OWN_SERVER) t("Your own server") else service.name,
        status = if (service.own) t("{model} on {server}", "model" to ki.model, "server" to hostIn(ki.address)) else ki.model,
        trial = trial,
        tryLabel = t("Test"),
        tryGlyph = GlimGlyphs.sync,
        onTry = {
            session.run {
                trial.run {
                    val answered = session.attempt { session.server.ask("POST", "ki/check", JsonObject(emptyMap())) } != null
                    if (answered) session.say(t("{name} answers.", "name" to service.name))
                    answered
                }
            }
        },
        editLabel = t("Edit"),
        onEdit = { session.open(Sheet.KiConnect(edit = true)) },
        onRemove = { session.run { if (session.tellConfirmed(command("ki", "patch" to mapOf("on" to false, "service" to null, "key" to "")))) session.say(t("The AI is disconnected.")) } },
        ground = if (brand == null) GlimTheme.colors.accent else colourOf(brand.tile),
    ) { if (brand == null) GlimGlyph(GlimGlyphs.server, size = 28.dp, color = GlimTheme.colors.accentContrast) else BrandMark(service.mark, Modifier.size(32.dp)) }
}
