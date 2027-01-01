package cashcalibur.halleluja.design

import android.app.Activity
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.view.View
import android.widget.RemoteViews
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import cashcalibur.halleluja.design.data.GLANCE
import cashcalibur.halleluja.design.data.Keep
import cashcalibur.halleluja.design.data.Look
import cashcalibur.halleluja.design.data.Phone
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.data.Theme
import cashcalibur.halleluja.design.data.isHex
import cashcalibur.halleluja.design.logic.Glance
import cashcalibur.halleluja.design.logic.Now
import cashcalibur.halleluja.design.logic.fitted
import cashcalibur.halleluja.design.logic.glance
import cashcalibur.halleluja.design.logic.glanceOf
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimColors
import io.github.junkerderprovinz.glimstone.glimColors
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.encodeToString

/** The widget on the home screen. The figures it showed last are written down, so it has something to say before the server answers. */
class HomeWidget(private val context: Context, private val phone: Phone, private val keep: Keep) {
    private val manager = AppWidgetManager.getInstance(context)
    private val name = ComponentName(context, WidgetReceiver::class.java)
    private val onScreen get() = manager.getAppWidgetIds(name)

    /** Redraws the widget with every change for as long as the app is open. */
    fun follow(scope: CoroutineScope) = scope.launch {
        snapshotFlow { phone.session.let { listOf(it?.stage, it?.books, it?.prefs, Now.hide, phone.look, phone.turn) } }.collectLatest { renew() }
    }

    /** Asks the server what changed, for no longer than Android gives a widget. */
    suspend fun update() {
        draw()
        withTimeoutOrNull(PATIENCE) { phone.session?.sync() }
        renew()
    }

    private suspend fun renew() {
        if (onScreen.isEmpty()) return
        val session = phone.session
        when (session?.stage) {
            null, Stage.Locked -> keep[GLANCE] = null
            Stage.Ready -> {
                val (books, prefs) = session.books to session.prefs.widget
                keep[GLANCE] = WIRE.encodeToString(withContext(Dispatchers.Default) { books.glance(prefs) })
            }
            else -> Unit
        }
        draw()
    }

    fun draw() {
        val shown = keep[GLANCE]?.let(::glanceOf)
        for (id in onScreen) manager.updateAppWidget(id, views(shown, manager.getAppWidgetOptions(id)))
    }

    private fun views(shown: Glance?, room: Bundle) = RemoteViews(context.packageName, R.layout.widget).apply {
        val width = room.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH)
        val fitted = shown?.fitted(width)
        val away = phone.session == null || phone.session?.stage == Stage.Locked
        val label = shown?.label ?: context.getString(R.string.app_name)
        val value = shown?.value ?: if (away) t("Sign in") else ""
        setTextViewText(R.id.label, fitted?.label ?: label)
        setTextViewText(R.id.value, value)
        setTextViewText(R.id.spent_label, fitted?.spentLabel)
        setTextViewText(R.id.spent, shown?.spent)
        setTextViewText(R.id.earned_label, fitted?.earnedLabel)
        setTextViewText(R.id.earned, shown?.earned)
        val roomy = room.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT) >= ROOMY_HEIGHT && width >= ROOMY_WIDTH
        setViewVisibility(R.id.pair, if (shown != null && roomy) View.VISIBLE else View.GONE)
        setViewVisibility(R.id.add, if (shown != null) View.VISIBLE else View.GONE)
        setContentDescription(android.R.id.background, "$label, $value. ${t("Open the app")}")
        setContentDescription(R.id.add, t("Add a transaction"))
        setOnClickPendingIntent(android.R.id.background, opening(SHOW))
        setOnClickPendingIntent(R.id.add, opening(ADD))

        val look = phone.look
        paint(look, R.id.ground, "setColorFilter") { it.stoneSurface }
        paint(look, R.id.add_ground, "setColorFilter") { it.accent }
        paint(look, R.id.add_glyph, "setColorFilter") { it.accentContrast }
        for (text in listOf(R.id.label, R.id.spent_label, R.id.earned_label)) paint(look, text, "setTextColor") { it.stoneTextSub }
        for (text in listOf(R.id.value, R.id.spent, R.id.earned)) paint(look, text, "setTextColor") { it.stoneText }
    }

    private fun RemoteViews.paint(look: Look, view: Int, method: String, pick: (GlimColors) -> Color) {
        val (day, night) = listOf(false, true).map { pick(look.colours(it)).toArgb() }
        val dark = when (look.theme) {
            Theme.Light -> false
            Theme.Dark -> true
            Theme.System -> context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        }
        if (look.theme == Theme.System && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) setColorInt(view, method, day, night) else setInt(view, method, if (dark) night else day)
    }

    private fun Look.colours(dark: Boolean) = glimColors(dark, shape, oled, colourOf(accent), tone.takeIf(::isHex)?.let(::colourOf), strength)

    private fun opening(action: String): PendingIntent =
        PendingIntent.getActivity(context, 0, Intent(action, null, context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    companion object {
        const val SHOW = "cashcalibur.halleluja.design.SHOW"
        const val ADD = "cashcalibur.halleluja.design.ADD"
        const val ADJUST = "cashcalibur.halleluja.design.ADJUST"

        private const val PATIENCE = 8000L
        private const val ROOMY_HEIGHT = 110
        private const val ROOMY_WIDTH = 180

        fun canPin(context: Context): Boolean = AppWidgetManager.getInstance(context).isRequestPinAppWidgetSupported

        /** Has Android ask whether the widget may go onto the home screen. */
        fun pin(context: Context) {
            AppWidgetManager.getInstance(context).requestPinAppWidget(ComponentName(context, WidgetReceiver::class.java), null, null)
        }
    }
}

class WidgetReceiver : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val app = context.applicationContext as CashCaliburApp
        val done = goAsync()
        app.scope.launch {
            try {
                app.widget.update()
            } finally {
                done.finish()
            }
        }
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) = (context.applicationContext as CashCaliburApp).widget.draw()
}

/** Android opens this to set the widget up and waits for its answer, which the app itself could only give after it was closed. */
class WidgetSetup : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
        setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id))
        startActivity(Intent(HomeWidget.ADJUST, null, this, MainActivity::class.java))
        finish()
    }
}
