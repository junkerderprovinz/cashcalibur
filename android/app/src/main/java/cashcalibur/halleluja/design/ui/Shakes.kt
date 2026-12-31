package cashcalibur.halleluja.design.ui

import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import androidx.compose.runtime.Composable
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.lifecycle.compose.LifecycleResumeEffect
import cashcalibur.halleluja.design.logic.Shake
import cashcalibur.halleluja.design.logic.moved
import cashcalibur.halleluja.design.words.t

/** Covers the amounts when somebody shakes the phone, and shows them again the next time. */
@Composable
fun HideOnShake() {
    val session = App.session
    val context = LocalContext.current
    val touch = LocalHapticFeedback.current
    LifecycleResumeEffect(session) {
        val sensors = context.getSystemService(SensorManager::class.java)
        val shake = Shake()
        val listener = object : SensorEventListener {
            override fun onSensorChanged(event: SensorEvent) {
                val (x, y, z) = event.values
                if (!shake.moved(x, y, z, event.timestamp / 1_000_000)) return
                session.hide = !session.hide
                touch.performHapticFeedback(HapticFeedbackType.LongPress)
                session.say(if (session.hide) t("The amounts are hidden.") else t("The amounts are visible again."))
            }

            override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) = Unit
        }
        sensors.getDefaultSensor(Sensor.TYPE_LINEAR_ACCELERATION)?.let { sensors.registerListener(listener, it, SensorManager.SENSOR_DELAY_GAME) }
        onPauseOrDispose { sensors.unregisterListener(listener) }
    }
}
