package cashcalibur.halleluja.design

import android.app.Application
import android.app.NotificationManager
import android.content.res.Resources
import cashcalibur.halleluja.design.data.Phone
import cashcalibur.halleluja.design.data.Preferences
import cashcalibur.halleluja.design.data.SealedShelf
import kotlinx.coroutines.MainScope

class CashCaliburApp : Application() {
    val scope = MainScope()
    private val keep by lazy { Preferences(this) }

    /** Lives here, so that turning the phone or its change to dark loses nothing. */
    val phone by lazy {
        Phone(
            keep, SealedShelf(keep), scope,
            tables = { name -> assets.open("words/$name").bufferedReader().use { it.readText() } },
            clear = { getSystemService(NotificationManager::class.java).cancelAll() },
            spoken = { Resources.getSystem().configuration.locales[0].language },
        )
    }
    val messages by lazy { Messages(this, phone) }
    val widget by lazy { HomeWidget(this, phone, keep).also { it.follow(scope) } }
}
