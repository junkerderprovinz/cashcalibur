package cashcalibur.halleluja.design

import android.app.KeyguardManager
import android.content.Intent
import android.graphics.Color
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.SystemClock
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.Stage
import cashcalibur.halleluja.design.ui.Root
import cashcalibur.halleluja.design.ui.isDark
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimSignInScene

class MainActivity : ComponentActivity() {
    private val phone get() = (application as CashCaliburApp).phone
    private var asking: CancellationSignal? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            val dark = phone.look.isDark()
            // The stained glass is dark at the top on a light page too, where a dark clock would be lost.
            val glass = phone.look.scene == GlimSignInScene.Glass && when (phone.session?.stage) {
                Stage.Locked, Stage.Moved -> true
                Stage.Ready -> phone.cover.locked
                else -> false
            }
            LaunchedEffect(dark, glass) {
                fun bar(dark: Boolean) = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { dark }
                enableEdgeToEdge(bar(dark || glass), bar(dark))
            }
            // Figures that are locked away should not show in the list of recent apps either.
            LaunchedEffect(phone.lock) {
                val secure = WindowManager.LayoutParams.FLAG_SECURE
                window.setFlags(if (phone.lock) secure else 0, secure)
            }
            Root(phone, ::unlock)
        }
        (application as CashCaliburApp).run {
            widget
            messages.resume()
        }
        // The list of recent apps brings the intent of the widget along once more.
        if (savedInstanceState == null && intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) follow(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    /** Goes where the widget sent somebody. */
    private fun follow(intent: Intent) {
        val session = phone.session ?: return
        when (intent.action) {
            HomeWidget.SHOW -> session.view.go(Page.Overview)
            HomeWidget.ADD -> {
                session.view.go(Page.Bookings)
                session.open(Sheet.Add())
            }
            HomeWidget.ADJUST -> session.open(Sheet.Widget)
        }
    }

    override fun onStart() {
        super.onStart()
        phone.speak()
        phone.cover.entered(phone.lock, getSystemService(KeyguardManager::class.java).isDeviceSecure, SystemClock.elapsedRealtime())
        phone.front()
    }

    override fun onStop() {
        super.onStop()
        phone.cover.left(SystemClock.elapsedRealtime())
        phone.back()
    }

    /** Asks for the finger, the face or the screen lock, whichever the phone has. */
    private fun unlock() {
        asking?.cancel()
        val signal = CancellationSignal()
        asking = signal
        val prompt = BiometricPrompt.Builder(this).setTitle(t("CashCalibur is locked."))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            prompt.setAllowedAuthenticators(Authenticators.BIOMETRIC_WEAK or Authenticators.DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION")
            prompt.setDeviceCredentialAllowed(true)
        }
        prompt.build().authenticate(signal, mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = phone.cover.unlocked()
            override fun onAuthenticationFailed() = phone.cover.refused()
        })
    }
}
