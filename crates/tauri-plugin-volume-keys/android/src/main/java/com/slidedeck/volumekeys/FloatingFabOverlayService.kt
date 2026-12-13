package com.slidedeck.volumekeys

import android.app.Service
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.IBinder
import android.provider.Settings
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout

/**
 * Optional Android SYSTEM_ALERT_WINDOW floating FAB bubble service for Stage Mode
 * when the presenter switches away from the main controller app.
 */
class FloatingFabOverlayService : Service() {
    private var windowManager: WindowManager? = null
    private var rootView: LinearLayout? = null
    private var menuExpanded: Boolean = false

    companion object {
        const val ACTION_FAB_COMMAND = "com.slidedeck.volumekeys.FAB_ACTION"
        const val EXTRA_COMMAND = "command"

        @Volatile
        var isRunning: Boolean = false
            private set
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        if (!Settings.canDrawOverlays(this)) {
            stopSelf()
            return
        }

        val wm = getSystemService(WINDOW_SERVICE) as WindowManager
        windowManager = wm
        val displayMetrics = resources.displayMetrics
        val screenWidth = displayMetrics.widthPixels

        val layoutType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        } else {
            @Suppress("DEPRECATION")
            WindowManager.LayoutParams.TYPE_PHONE
        }

        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            layoutType,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = screenWidth - 180
            y = displayMetrics.heightPixels / 2
        }

        val container = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }

        val quickMenu = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = View.GONE
        }

        val actions = listOf(
            "Next" to "NextSlide",
            "Prev" to "PrevSlide",
            "Laser" to "ToggleLaser",
            "Blank" to "ToggleBlank",
        )
        for ((label, cmd) in actions) {
            val btn = Button(this).apply {
                text = label
                setTextColor(Color.WHITE)
                textSize = 12f
                background = GradientDrawable().apply {
                    setColor(Color.parseColor("#E618181B"))
                    cornerRadius = 24f
                    setStroke(2, Color.parseColor("#3B82F6"))
                }
                setOnClickListener {
                    sendBroadcast(
                        Intent(ACTION_FAB_COMMAND).apply {
                            setPackage(packageName)
                            putExtra(EXTRA_COMMAND, cmd)
                        },
                    )
                }
            }
            quickMenu.addView(btn)
        }

        val fab = Button(this).apply {
            text = "SD"
            setTextColor(Color.WHITE)
            textSize = 13f
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Color.parseColor("#2563EB"))
                setStroke(3, Color.WHITE)
            }
        }

        var initialX = 0
        var initialY = 0
        var initialTouchX = 0f
        var initialTouchY = 0f
        var moved = false

        fab.setOnTouchListener { _, event ->
            when (event.action) {
                MotionEvent.ACTION_DOWN -> {
                    initialX = params.x
                    initialY = params.y
                    initialTouchX = event.rawX
                    initialTouchY = event.rawY
                    moved = false
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = (event.rawX - initialTouchX).toInt()
                    val dy = (event.rawY - initialTouchY).toInt()
                    if (kotlin.math.hypot(dx.toDouble(), dy.toDouble()) > 10.0) {
                        moved = true
                    }
                    params.x = initialX + dx
                    params.y = initialY + dy
                    wm.updateViewLayout(container, params)
                    true
                }
                MotionEvent.ACTION_UP -> {
                    if (!moved) {
                        menuExpanded = !menuExpanded
                        quickMenu.visibility = if (menuExpanded) View.VISIBLE else View.GONE
                    } else {
                        params.x = if (params.x + 80 < screenWidth / 2) 16 else screenWidth - 180
                        wm.updateViewLayout(container, params)
                    }
                    true
                }
                else -> false
            }
        }

        container.addView(quickMenu)
        container.addView(fab)
        rootView = container
        wm.addView(container, params)
        isRunning = true
    }

    override fun onDestroy() {
        super.onDestroy()
        rootView?.let { view ->
            windowManager?.removeView(view)
        }
        rootView = null
        isRunning = false
    }
}
