package com.slidedeck.volumekeys

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.provider.Settings
import android.view.KeyEvent
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class InterceptArgs {
    var interceptEnabled: Boolean = true
}

@InvokeArg
class HapticArgs {
    var pattern: String = "NextSlideTick"
}

@InvokeArg
class FloatingBubbleArgs {
    var enabled: Boolean = false
}

@TauriPlugin
class VolumeKeysPlugin(private val activity: Activity) : Plugin(activity) {
    @Volatile
    private var interceptEnabled: Boolean = true

    @Command
    fun setInterceptEnabled(invoke: Invoke) {
        val args = invoke.parseArgs(InterceptArgs::class.java)
        interceptEnabled = args.interceptEnabled
        invoke.resolve()
    }

    @Command
    fun triggerHaptic(invoke: Invoke) {
        val args = invoke.parseArgs(HapticArgs::class.java)
        fireHaptic(args.pattern)
        invoke.resolve()
    }

    @Command
    fun setFloatingBubbleEnabled(invoke: Invoke) {
        val args = invoke.parseArgs(FloatingBubbleArgs::class.java)
        val granted = Settings.canDrawOverlays(activity)
        if (args.enabled && !granted) {
            val intent = Intent(
                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                Uri.parse("package:${activity.packageName}"),
            )
            activity.startActivity(intent)
            invoke.resolve(bubbleStateObject(permissionGranted = false, active = false))
            return
        }

        val serviceIntent = Intent(activity, FloatingFabOverlayService::class.java)
        if (args.enabled) {
            activity.startService(serviceIntent)
        } else {
            activity.stopService(serviceIntent)
        }
        invoke.resolve(bubbleStateObject(permissionGranted = granted, active = args.enabled && granted))
    }

    @Command
    fun getFloatingBubbleState(invoke: Invoke) {
        val granted = Settings.canDrawOverlays(activity)
        invoke.resolve(
            bubbleStateObject(
                permissionGranted = granted,
                active = FloatingFabOverlayService.isRunning,
            ),
        )
    }

    private fun bubbleStateObject(permissionGranted: Boolean, active: Boolean): JSObject {
        return JSObject().apply {
            put("supported", true)
            put("permissionGranted", permissionGranted)
            put("active", active)
        }
    }

    fun onVolumeKeyEvent(keyCode: Int, event: KeyEvent): Boolean {
        if (!interceptEnabled) return false
        val nowMs = System.currentTimeMillis()
        val payload = JSObject()
        val ts = JSObject().apply { put("timestamp_ms", nowMs) }

        when (keyCode) {
            KeyEvent.KEYCODE_VOLUME_UP -> {
                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                    payload.put("UpDown", ts)
                    trigger("volume-key-event", payload)
                    return true
                }
                if (event.action == KeyEvent.ACTION_UP) {
                    payload.put("UpRelease", ts)
                    trigger("volume-key-event", payload)
                    return true
                }
            }
            KeyEvent.KEYCODE_VOLUME_DOWN -> {
                if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                    payload.put("DownDown", ts)
                    trigger("volume-key-event", payload)
                    return true
                }
                if (event.action == KeyEvent.ACTION_UP) {
                    payload.put("DownRelease", ts)
                    trigger("volume-key-event", payload)
                    return true
                }
            }
        }
        return false
    }

    private fun fireHaptic(pattern: String) {
        val vibrator = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val mgr = activity.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as VibratorManager
            mgr.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            activity.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val effect = when (pattern) {
                "PrevSlideDoubleTick" -> VibrationEffect.createWaveform(longArrayOf(0, 25, 60, 25), -1)
                "BlankHeavyPulse" -> VibrationEffect.createOneShot(80, VibrationEffect.DEFAULT_AMPLITUDE)
                else -> VibrationEffect.createOneShot(25, VibrationEffect.DEFAULT_AMPLITUDE)
            }
            vibrator.vibrate(effect)
        }
    }
}
