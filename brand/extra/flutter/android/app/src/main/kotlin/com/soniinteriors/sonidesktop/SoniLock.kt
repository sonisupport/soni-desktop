// Added by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
package com.soniinteriors.sonidesktop

import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.provider.Settings
import android.util.Log
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel

/**
 * Asks for the finger, the face or the code of this phone. Android does all of
 * it, the app only hears yes or no. The pages for it are in soni_lock.dart.
 */
class SoniLock(private val activity: Activity) {
    private val keyguard by lazy { activity.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager }
    private var waiting: MethodChannel.Result? = null

    fun listen(messenger: BinaryMessenger) {
        // The list of open apps shows the sign of this app, not somebody's computer.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) activity.setRecentsScreenshotEnabled(false)
        MethodChannel(messenger, "soni_lock").setMethodCallHandler { call, result ->
            when (call.method) {
                "ready" -> result.success(keyguard.isDeviceSecure)
                "ask" -> ask(call.arguments as? String ?: "Soni Desktop", result)
                "settings" -> result.success(settings())
                else -> result.notImplemented()
            }
        }
    }

    private fun ask(title: String, result: MethodChannel.Result) {
        // Only one question at a time. The one before is over without an answer.
        answer(false)
        waiting = result
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                BiometricPrompt.Builder(activity)
                    .setTitle(title)
                    .setAllowedAuthenticators(Authenticators.BIOMETRIC_WEAK or Authenticators.DEVICE_CREDENTIAL)
                    .setConfirmationRequired(false)
                    .build()
                    .authenticate(CancellationSignal(), activity.mainExecutor, heard)
            } else {
                @Suppress("DEPRECATION")
                activity.startActivityForResult(keyguard.createConfirmDeviceCredentialIntent(title, null), REQUEST)
            }
        } catch (e: Exception) {
            Log.w(TAG, "The phone did not ask: ${e.message}")
            answer(false)
        }
    }

    private val heard by lazy {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) throw IllegalStateException()
        object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) = answer(true)
            override fun onAuthenticationError(code: Int, words: CharSequence?) = answer(false)
        }
    }

    /** True when it was the answer to our question on an older Android. */
    fun onResult(requestCode: Int, resultCode: Int): Boolean {
        if (requestCode != REQUEST) return false
        answer(resultCode == Activity.RESULT_OK)
        return true
    }

    private fun answer(good: Boolean) {
        val result = waiting ?: return
        waiting = null
        result.success(good)
    }

    private fun settings(): Boolean = try {
        activity.startActivity(Intent(Settings.ACTION_SECURITY_SETTINGS))
        true
    } catch (e: Exception) {
        false
    }

    private companion object {
        const val TAG = "SoniLock"
        const val REQUEST = 7744
    }
}
