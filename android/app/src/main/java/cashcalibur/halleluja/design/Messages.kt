package cashcalibur.halleluja.design

import android.Manifest
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.compose.ui.graphics.toArgb
import cashcalibur.halleluja.design.data.Phone
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.logic.Message
import cashcalibur.halleluja.design.logic.month
import cashcalibur.halleluja.design.logic.said
import cashcalibur.halleluja.design.logic.spot
import cashcalibur.halleluja.design.net.WIRE
import cashcalibur.halleluja.design.ui.colourOf
import cashcalibur.halleluja.design.words.t
import java.time.LocalTime
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * Shows what happened to the money while nobody looks at the app. The app asks its own server for it now and then, so
 * no service of anybody else takes part.
 */
class Messages(private val context: Context, private val phone: Phone) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val jobs = context.getSystemService(JobScheduler::class.java)

    val allowed: Boolean get() = manager.areNotificationsEnabled()

    /** Starts to ask the server regularly, which goes on after the phone was started anew. */
    fun hear() {
        phone.hears = true
        jobs.schedule(
            JobInfo.Builder(ROUND, ComponentName(context, MessageJob::class.java))
                .setPeriodic(HOUR)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .build(),
        )
    }

    /** Android forgets the round when somebody stops the app by force. */
    fun resume() {
        if (phone.hears && jobs.getPendingJob(ROUND) == null) hear()
    }

    fun hush() {
        phone.hears = false
        jobs.cancel(ROUND)
    }

    suspend fun tell() {
        // Nobody wants to be woken up by a price.
        if (!phone.hears || !allowed || LocalTime.now().hour !in AWAKE) return
        val new = phone.messages()
        if (new.isEmpty()) return
        manager.createNotificationChannel(NotificationChannel(CHANNEL, t("Notifications"), NotificationManager.IMPORTANCE_DEFAULT))
        for (message in new) message.said()?.let { manager.notify(message.tag, 0, notification(message, it.title, it.body)) }
    }

    private fun notification(message: Message, title: String, body: String): Notification {
        // The address keeps the messages apart, since Android takes two intents that differ only in their extras for one.
        val door = Intent(Intent.ACTION_VIEW, Uri.fromParts("message", message.tag, null), context, MessageDoor::class.java).putExtra(MESSAGE, WIRE.encodeToString(message))
        return Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.message)
            .setColor(colourOf(phone.look.accent).toArgb())
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(PendingIntent.getActivity(context, 0, door, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            .setAutoCancel(true)
            .build()
    }

    companion object {
        const val MESSAGE = "message"
        private const val CHANNEL = "money"
        private const val ROUND = 1
        private const val HOUR = 60 * 60_000L
        private val AWAKE = 8..20

        /** What Android asks the person for before the first message, or null where it does not ask. */
        val PERMISSION = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.POST_NOTIFICATIONS else null
    }
}

class MessageJob : JobService() {
    private var round: Job? = null

    override fun onStartJob(params: JobParameters): Boolean {
        val app = application as CashCaliburApp
        round = app.scope.launch {
            app.messages.tell()
            jobFinished(params, false)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        round?.cancel()
        return true
    }
}

/** Leads from a message to what it is about. No other app can open it, since a review sends figures to the assistant. */
class MessageDoor : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val message = WIRE.decodeFromString<Message>(intent.getStringExtra(Messages.MESSAGE)!!)
        (application as CashCaliburApp).phone.session?.let { session ->
            session.view.go(message.spot.page, message.spot.id)
            message.month?.let { session.open(Sheet.KiMonth(it)) }
        }
        startActivity(Intent(this, MainActivity::class.java))
        finish()
    }
}
