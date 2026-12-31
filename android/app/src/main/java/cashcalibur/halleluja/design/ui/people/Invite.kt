package cashcalibur.halleluja.design.ui.people

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Invitation
import cashcalibur.halleluja.design.logic.linkOf
import cashcalibur.halleluja.design.logic.turned
import cashcalibur.halleluja.design.net.command
import cashcalibur.halleluja.design.net.isAtHome
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Cap
import cashcalibur.halleluja.design.ui.Field
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Glyphs
import cashcalibur.halleluja.design.ui.Portrait
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SaveFoot
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.ui.Typed
import cashcalibur.halleluja.design.ui.copy
import cashcalibur.halleluja.design.ui.mail
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.share
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

@Composable
fun InviteWindow() {
    val session = App.session
    val books = App.books
    val busy = rememberBusy()
    val nameless = remember { books.data.person.name.isEmpty() }
    var own by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf("") }
    var sees by rememberSaveable { mutableStateOf(emptyList<String>()) }
    var link: String? by rememberSaveable { mutableStateOf(null) }
    val parts = link?.let { invitationParts(name.trim(), it) } ?: FrameParts(
        t("Invite someone"),
        t("After that you get a link to pass on yourself."),
        at = "form",
        foot = {
            SaveFoot(t("Invite"), Glyphs.send, name.isNotBlank() && (!nameless || own.isNotBlank()) && !busy.on, busy.on) {
                session.run { busy.run { link = session.invite(name.trim(), sees, own.trim().takeIf { nameless }) } }
            }
        },
    ) {
        Field(t("Name"), name, { name = it }, hint = t("Who are you inviting?"), typed = Typed.Name, onDone = if (nameless) null else ({}))
        if (nameless) Field(t("Your name"), own, { own = it }, hint = t("So people know who you are"), typed = Typed.Name, onDone = {})
        val mine = books.active.filter(books::isMine)
        if (mine.isNotEmpty()) {
            Cap(t("Can see these accounts"), t("You can change this at any time. Nobody sees your accounts unless you share them."))
            Sees(mine, sees) { sees = sees.turned(it) }
        }
    }
    SheetFrame(parts)
}

/** Lets somebody in and says where their link leads. The person inviting them gives their [own] name first where it is missing. */
private suspend fun Session.invite(name: String, sees: List<String>, own: String?): String? {
    if (own != null && !tell(command("putPerson", "id" to books.data.person.id, "name" to own))) return null
    val made = attempt { access.confirmed { act(command("invite", "name" to name, "sees" to sees)) } } ?: return null
    return linkOf(server.address, made.jsonObject.getValue("code").jsonPrimitive.content)
}

/** The step with a new link, which the person sends on their own. */
@Composable
internal fun invitationParts(name: String, link: String, back: (() -> Unit)? = null): FrameParts {
    val session = App.session
    val context = LocalContext.current
    val invitation = remember(name, link) { Invitation(name, link) }
    return FrameParts(
        t("Invitation for {name}", "name" to name),
        at = "sent",
        back = back,
        foot = {
            Btn(t("Done"), GlimGlyphs.check) { session.close() }
            Btn(t("By email"), GlimGlyphs.mail) { context.mail(session, invitation.mail) }
            Btn(t("Copy the link"), GlimGlyphs.copy) { context.copy(session, link, t("The link is copied."), secret = true) }
            Btn(t("Share the link"), Glyphs.send, main = true) { context.share("${invitation.text}\n\n$link", invitation.title) }
        },
    ) {
        val c = GlimTheme.colors
        val wide = Modifier.fillMaxWidth()
        Portrait("p-herz")
        Said(t("Send {name} this link. It sets up their own access.", "name" to name), wide, TextAlign.Center)
        SelectionContainer {
            BasicText(
                link,
                wide.glimSurface(c.stoneSurface2, glimOutline(c.shape.control)).padding(horizontal = GlimMetrics.space7, vertical = GlimMetrics.space6),
                glimType(14.sp, GlimType.TRACKING_BODY, color = c.stoneText).copy(lineHeight = 21.sp, textAlign = TextAlign.Center),
            )
        }
        GlimText(t("The link is valid for seven days and works only once."), wide, GlimTextStep.Subline, color = c.stoneTextMuted, textAlign = TextAlign.Center)
        if (isAtHome(session.server.address.host)) {
            GlimText(t("It only opens when {name} is on your Wi-Fi or has a VPN to it.", "name" to name), wide, GlimTextStep.Subline, color = c.stoneTextMuted, textAlign = TextAlign.Center)
        }
    }
}
