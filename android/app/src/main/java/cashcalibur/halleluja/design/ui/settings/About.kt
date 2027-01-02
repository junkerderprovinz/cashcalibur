package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.BuildConfig
import cashcalibur.halleluja.design.data.ServerVersion
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Freshness
import cashcalibur.halleluja.design.logic.ago
import cashcalibur.halleluja.design.logic.componentsOf
import cashcalibur.halleluja.design.logic.freshnessOf
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.App
import cashcalibur.halleluja.design.ui.Btn
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.IconBtn
import cashcalibur.halleluja.design.ui.ListRow
import cashcalibur.halleluja.design.ui.Named
import cashcalibur.halleluja.design.ui.Said
import cashcalibur.halleluja.design.ui.SwitchRow
import cashcalibur.halleluja.design.ui.browse
import cashcalibur.halleluja.design.ui.mail
import cashcalibur.halleluja.design.ui.rememberBusy
import cashcalibur.halleluja.design.ui.rememberSave
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimButtonRow
import io.github.junkerderprovinz.glimstone.GlimCoffeeMark
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimReadmeButton
import io.github.junkerderprovinz.glimstone.GlimReadmeButtons
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTextStep
import io.github.junkerderprovinz.glimstone.GlimTheme
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonPrimitive

private const val REPO = "https://github.com/junkerderprovinz/cashcalibur"

private suspend fun Session.serverVersion(method: String): ServerVersion = WIRE.decodeFromJsonElement(server.ask(method, "version"))

@Composable
internal fun About() {
    val session = App.session
    val phone = App.phone
    var known: ServerVersion? by remember { mutableStateOf(null) }
    LaunchedEffect(Unit) {
        known = session.attempt({ null }) { session.serverVersion("GET") }
    }
    VersionCard(known) { known = it }
    Components(known)
    Help()
    Forge()
    if (App.books.data.locked) SignOut()
    Btn(t("Use another server"), GlimGlyphs.server, wide = true) { phone.part() }
}

@Composable
private fun VersionCard(known: ServerVersion?, onKnown: (ServerVersion) -> Unit) = Card(t("Version"), place = 0) {
    val session = App.session
    val context = LocalContext.current
    val busy = rememberBusy()
    var failed by remember { mutableStateOf(false) }
    val state = freshnessOf(known, busy.on, failed)
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space6)) {
        ListRow("CashCalibur", value = known?.version) { context.browse(session, "$REPO/releases/latest") }
        GlimText(
            when (state) {
                Freshness.Checking -> t("Checking …")
                Freshness.Failed -> t("Check failed")
                Freshness.Unchecked -> t("Not checked yet")
                Freshness.Current -> "${t("Up to date")} \u00b7 ${t("Last checked {when}", "when" to ago(known!!.checkedAt!!))}"
                Freshness.Behind -> t("Update to {version} available", "version" to known!!.newest)
            },
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            GlimTextStep.Subline,
            color = if (state == Freshness.Failed) GlimTheme.colors.statusFailText else GlimTheme.colors.stoneTextSub,
        )
        SwitchRow(
            t("Update automatically"), false,
            hint = t("Once a day CashCalibur looks for a new version and downloads it in the background. It starts the next time you open it, so running work notices nothing.") + " " + t("CashCalibur can't replace itself inside a container."), enabled = false,
        ) {}
        GlimButtonRow(Modifier.padding(top = GlimMetrics.space2)) {
            Btn(t("What's new"), GlimGlyphs.whatsNew) { session.open(Sheet.News) }
            Btn(t("Check for updates"), GlimGlyphs.refresh, busy = busy.on) {
                session.run {
                    busy.run {
                        val now = session.attempt({ null }) { session.serverVersion("POST") }
                        failed = now == null
                        if (now != null) onKnown(now)
                    }
                }
            }
            if (state == Freshness.Behind) Btn(t("How to update"), GlimGlyphs.link, main = true) { context.browse(session, "$REPO#update") }
        }
    }
}

@Composable
private fun Components(known: ServerVersion?) = Card(t("Components"), place = 1) {
    Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
        Part(t("Server"), known?.version, t("Fetches your transactions and adds everything up."), REPO)
        Part(t("App"), BuildConfig.VERSION_NAME, t("Shows everything on your phone."), REPO)
        for (component in componentsOf(known)) Part(component.name, component.version, component.hint, component.address)
        Part("GlimStone", BuildConfig.GLIMSTONE, t("The screens are built with this design system."), "https://github.com/junkerderprovinz/glimstone")
    }
}

@Composable
private fun Part(name: String, version: String?, hint: String, address: String) {
    val session = App.session
    val context = LocalContext.current
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(GlimMetrics.space4), Alignment.CenterVertically) {
        Named(name, hint, Modifier.weight(1f))
        if (version != null) GlimText(version, step = GlimTextStep.Subline, color = GlimTheme.colors.stoneTextSub)
        IconBtn("$name, GitHub", GlimGlyphs.github) { context.browse(session, address) }
    }
}

@Composable
private fun Help() = Card(t("Help"), t("The error report contains the log and your settings, but no amounts, names or credentials."), 2) {
    val session = App.session
    val context = LocalContext.current
    val busy = rememberBusy()
    val save = rememberSave()
    val name = t("CashCalibur error report")
    val colors = GlimTheme.colors
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Said(t("Is something stuck, is something missing or do you have an idea? Feel free to open an issue on GitHub or send an email."))
        GlimReadmeButtons {
            GlimReadmeButton("GitHub", GlimGlyphs.github, colors.brandGithub, DARK, Color.White, { context.browse(session, REPO) })
            GlimReadmeButton(t("Email"), GlimGlyphs.mail, colors.stoneText, DARK, Color.White, { context.mail(session, "mailto:hello@halleluja.design?subject=CashCalibur") })
            GlimReadmeButton(
                t("Error report"), GlimGlyphs.diagnostics, colors.stoneText, DARK, Color.White,
                { if (!busy.on) session.run { busy.run { session.attempt { session.server.ask("GET", "report") }?.let { said -> save("$name.txt", "text/plain") { it.write(said.jsonPrimitive.content.encodeToByteArray()) } } } } },
                sub = t("Download"),
            )
        }
    }
}

@Composable
private fun Forge() = Card(t("About CashCalibur"), place = 3) {
    val session = App.session
    val context = LocalContext.current
    val colors = GlimTheme.colors
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Said(t("I forge CashCalibur all on my own, in my spare time, at a desk that has seen better castles. I'm a simple knight without a full treasury, and my apps don't earn me a single coin. Every line of code, every translation and every bug I fix comes out of my free hours."))
        Said(t("If CashCalibur serves you well, toss a coin to your knight. It really helps, keeps the fire in the forge burning and pays for the coffee or the cola. Depends on my mood."))
        GlimReadmeButtons {
            GlimReadmeButton(t("Buy me a coffee"), GlimCoffeeMark, { context.browse(session, "https://buymeacoffee.com/junkerderprovinz") })
            GlimReadmeButton("PayPal", GlimGlyphs.payPal, colors.brandPaypal, Color(0xFF003087), Color.White, { context.browse(session, "https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS") })
            GlimReadmeButton(t("Crypto"), GlimGlyphs.bitcoin, colors.brandBitcoin, Color(0xFFF7931A), Color(0xFF161616), { context.browse(session, "https://junkerderprovinz.github.io/junkerderprovinz/") })
        }
    }
}

private val DARK = Color(0xFF181717)
