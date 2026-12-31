package cashcalibur.halleluja.design.ui.signin

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp

/** The face of the name on the sign-in. */
val NAME_FACE: FontFamily = FontFamily.Serif

/** What the sign-in stands in front of. */
@Composable
fun Scene(content: @Composable BoxScope.() -> Unit) =
    Box(Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState()).padding(16.dp), contentAlignment = Alignment.Center, content = content)
