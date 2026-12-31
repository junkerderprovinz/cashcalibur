package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Person
import cashcalibur.halleluja.design.logic.answerOf
import cashcalibur.halleluja.design.logic.nameOf
import cashcalibur.halleluja.design.logic.others
import cashcalibur.halleluja.design.logic.portrait
import cashcalibur.halleluja.design.logic.seers
import cashcalibur.halleluja.design.words.t
import coil3.compose.AsyncImage
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType
import io.github.junkerderprovinz.glimstone.nested

/** A goal, a loan or a collection in a list: its picture, how far it is and what is left. */
@Composable
fun ThingRow(art: String?, name: String, value: String, sub: String? = null, under: String? = null, share: Double? = null, over: Boolean = false, onClick: () -> Unit) = ListRow(
    name,
    sub = sub,
    value = value,
    under = under,
    tile = { Picture(art, Modifier.size(56.dp), name, letterSize = 24.sp) },
    below = if (share == null) null else ({ Bar(share, Modifier.padding(top = 7.dp), over = over) }),
    onClick = onClick,
)

/** What a page or a window is about, large in its middle. */
@Composable
fun Portrait(art: String?, name: String = "") = Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { Picture(art, Modifier.size(128.dp), name, letterSize = 48.sp) }

/** A page that has nothing on it yet: a [picture], what could be there and a [button] to begin. */
@Composable
fun Blank(title: String, text: String? = null, picture: @Composable () -> Unit, button: @Composable () -> Unit = {}) = Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
    Column(
        Modifier.widthIn(max = 320.dp).padding(horizontal = GlimMetrics.space6, vertical = GlimMetrics.space10),
        Arrangement.spacedBy(GlimMetrics.space7),
        Alignment.CenterHorizontally,
    ) {
        picture()
        BasicText(title, Modifier.semantics { heading() }, glimType(20.sp, GlimType.TRACKING_TITLE, GlimType.strong, GlimTheme.colors.stoneText).copy(lineHeight = 26.sp, textAlign = TextAlign.Center))
        if (text != null) Said(text, align = TextAlign.Center)
        button()
    }
}

/** A person wherever one is shown, [big] where the window is about them. The initial stands in while there is no picture, or none that loads. A photo just [taken] shows before it is saved. */
@Composable
fun Face(p: Person?, name: String = p?.let { App.books.nameOf(it) }.orEmpty(), big: Boolean = false, taken: ByteArray? = null) = Box(Modifier.size(if (big) 128.dp else 40.dp), contentAlignment = Alignment.Center) {
    val c = GlimTheme.colors
    val picture = taken ?: p?.portrait?.let { App.session.server.url(it).toString() }
    val isFigure = taken == null && p?.figure != null
    var loaded by remember(picture) { mutableStateOf(false) }
    if (!loaded) {
        Box(Modifier.fillMaxSize().glimSurface(c.stoneSurface2, glimOutline(c.shape.nested)), contentAlignment = Alignment.Center) {
            BasicText(name.take(1).uppercase(), style = glimType(if (big) 48.sp else 16.sp, 0f, GlimType.strong, c.stoneTextSub))
        }
    }
    if (picture != null) {
        AsyncImage(
            picture,
            contentDescription = null,
            LocalPictures.current,
            if (isFigure && !big) Modifier.requiredSize(44.dp) else if (isFigure) Modifier.fillMaxSize() else Modifier.fillMaxSize().clip(CircleShape),
            onSuccess = { loaded = true },
            contentScale = if (isFigure) ContentScale.Fit else ContentScale.Crop,
        )
    }
}

/** What a person is who has not opened the invitation. */
@Composable
fun invited() = t("Invited, but not here yet")

@Composable
fun seeing() = t("Anyone new is asked first. Whoever sees an account can also change transactions on it. Only you can rename or delete it.")

/** The step in which somebody says who else sees the accounts [of], or saves for a goal. */
@Composable
fun Seers(value: List<String>, of: List<Account> = emptyList(), onTurn: (String) -> Unit) = Rows {
    for (p in App.books.others) {
        SwitchRow(App.books.nameOf(p), p.id in value, if (p.joined) answerOf(p.id, of) else invited(), tile = { Face(p) }) { onTurn(p.id) }
    }
}

/** Leads to that step. It is only there once somebody else is. */
@Composable
fun ShareRow(value: List<String>, sub: String = App.books.seers(value), onClick: () -> Unit) {
    if (App.books.others.isNotEmpty()) ListRow(t("Share|with people"), sub = sub, tile = { Tile(GlimGlyphs.accounts) }, onClick = onClick)
}
