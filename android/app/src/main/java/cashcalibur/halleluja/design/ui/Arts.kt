package cashcalibur.halleluja.design.ui

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.selectable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import cashcalibur.halleluja.design.logic.Drawing
import cashcalibur.halleluja.design.words.pictureName
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface

private const val COLUMNS = 3

/**
 * The step of a window in which somebody picks a picture out of all there are. It starts with the [usual] ones or with
 * the group of [value], and the search goes through everything.
 */
@Composable
fun artParts(value: String?, back: () -> Unit, usual: List<Drawing>? = null, hint: String = t("For example car or garden"), foot: (@Composable () -> Unit)? = null, onPick: (String) -> Unit): FrameParts {
    val catalog = App.phone.catalog
    var typed by rememberSaveable { mutableStateOf("") }
    var group by rememberSaveable { mutableStateOf(catalog.groupOf(value)) }
    val first = usual ?: catalog.pictures
    val shown = remember(typed, group, first) {
        if (typed.isNotBlank()) catalog.find(typed, first) else catalog.reserve.find { it.first == group }?.second ?: first
    }
    return FrameParts(
        title = t("Choose a picture"),
        at = "art",
        back = back,
        foot = foot ?: { BackBtn(back) },
        list = {
            items(shown.chunked(COLUMNS)) { line ->
                Row(Modifier.fillMaxWidth().padding(bottom = GlimMetrics.space2), Arrangement.spacedBy(GlimMetrics.space3)) {
                    for (drawing in line) ArtButton(drawing, drawing.art == value, Modifier.weight(1f)) { onPick(drawing.art) }
                    repeat(COLUMNS - line.size) { Spacer(Modifier.weight(1f)) }
                }
            }
            if (shown.isEmpty()) item { Nothing(t("There's no picture for that.")) }
        },
    ) {
        SearchField(t("Search pictures"), typed, hint = hint) { typed = it }
        if (typed.isBlank()) {
            val suggestions = Option<String?>(null, t("Suggestions"))
            Select(t("Group"), listOf(suggestions) + catalog.reserve.map { (name) -> Option(name, pictureName(name)) }, group) { group = it }
        }
    }
}

@Composable
private fun ArtButton(drawing: Drawing, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = GlimTheme.colors
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val name = pictureName(drawing.name)
    Box(
        modifier
            .glimSurface(if (on) c.accent else if (pressed) c.stoneSurface2 else Color.Transparent, glimOutline(c.shape.control))
            .selectable(on, source, indication = null, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = name }
            .padding(horizontal = GlimMetrics.space1, vertical = GlimMetrics.space5),
        contentAlignment = Alignment.Center,
    ) { Picture(drawing.art, Modifier.widthIn(max = 104.dp).fillMaxWidth().aspectRatio(1f)) }
}

/** What stands where a list or a search has nothing to show. */
@Composable
fun Nothing(text: String) = Said(text, Modifier.fillMaxWidth().padding(horizontal = GlimMetrics.space6, vertical = GlimMetrics.space12), TextAlign.Center)
