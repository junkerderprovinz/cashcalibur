package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.runtime.saveable.Saver
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import cashcalibur.halleluja.design.logic.Books
import cashcalibur.halleluja.design.words.named
import kotlinx.serialization.json.Json

internal fun Books.accountName(id: String?): String = named(account(id)?.name.orEmpty())

internal fun Modifier.announced(urgent: Boolean = false): Modifier = semantics { liveRegion = if (urgent) LiveRegionMode.Assertive else LiveRegionMode.Polite }

/** Keeps a form with everything typed into it while Android draws the app anew. */
internal inline fun <reified T : Any> formSaver(): Saver<T, String> = Saver({ Json.encodeToString(it) }, { Json.decodeFromString<T>(it) })
