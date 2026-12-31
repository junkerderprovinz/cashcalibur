package cashcalibur.halleluja.design.ui.people

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import cashcalibur.halleluja.design.ui.App

/**
 * What a window is about, which closes once that is gone, perhaps on another device. Until it is out of sight it shows
 * what was there last. With [wait] it stays open, since what comes next is still on its way.
 */
@Composable
internal fun <T : Any> lasting(now: T?, wait: Boolean = false): T? {
    val session = App.session
    var last by remember { mutableStateOf(now) }
    if (now != null) last = now
    val gone = now == null && !wait
    LaunchedEffect(gone) { if (gone) session.close() }
    return last
}
