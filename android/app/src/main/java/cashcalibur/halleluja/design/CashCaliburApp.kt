package cashcalibur.halleluja.design

import android.app.Application
import android.content.res.Resources
import cashcalibur.halleluja.design.data.Phone
import cashcalibur.halleluja.design.data.Preferences
import cashcalibur.halleluja.design.data.SealedShelf
import kotlinx.coroutines.MainScope

class CashCaliburApp : Application() {
    /** Lives here, so that turning the phone or its change to dark loses nothing. */
    val phone by lazy {
        val keep = Preferences(this)
        Phone(keep, SealedShelf(keep), MainScope(), { name -> assets.open("words/$name").bufferedReader().use { it.readText() } }, { Resources.getSystem().configuration.locales[0].language })
    }
}
