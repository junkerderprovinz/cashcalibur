package cashcalibur.halleluja.design.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import cashcalibur.halleluja.design.data.Look
import cashcalibur.halleluja.design.data.Phone
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.logic.Books
import coil3.ImageLoader

val LocalPhone = staticCompositionLocalOf<Phone> { error("no phone") }
val LocalSession = staticCompositionLocalOf<Session> { error("no server") }

/** Fetches the pictures from the server with the sign-in of the app. */
val LocalPictures = staticCompositionLocalOf<ImageLoader> { error("no server") }

/** What a page reads. */
object App {
    val phone: Phone @Composable @ReadOnlyComposable get() = LocalPhone.current
    val session: Session @Composable @ReadOnlyComposable get() = LocalSession.current
    val books: Books @Composable @ReadOnlyComposable get() = LocalSession.current.books
    val look: Look @Composable @ReadOnlyComposable get() = LocalPhone.current.look
}
