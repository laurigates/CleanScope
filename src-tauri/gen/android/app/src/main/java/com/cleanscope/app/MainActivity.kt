package com.cleanscope.app

import android.content.Intent
import android.hardware.usb.UsbManager
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)

    // Enable immersive mode - hide status bar and navigation bar
    enableImmersiveMode()

    // Keep screen on while app is active (useful for endoscope viewing)
    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
  }

  /**
   * Saves a snapshot JPEG to the gallery. Called from Rust over JNI
   * (`snapshot::MediaStoreSink`); kept by proguard-rules.pro for minified builds.
   */
  @Suppress("unused")
  fun saveJpegToGallery(jpeg: ByteArray, displayName: String): String =
    GallerySaver.save(this, jpeg, displayName)

  private fun enableImmersiveMode() {
    // Allow content to extend under system bars
    WindowCompat.setDecorFitsSystemWindows(window, false)

    // Get the insets controller
    val windowInsetsController = WindowCompat.getInsetsController(window, window.decorView)

    // Hide both status bar and navigation bar
    windowInsetsController.hide(WindowInsetsCompat.Type.systemBars())

    // Show bars temporarily when user swipes from edge
    windowInsetsController.systemBarsBehavior =
      WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
  }

  // launchMode="singleTask": a camera plugged in while the app is running arrives here
  // instead of starting a new activity.
  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    // Rust reads the attached device's name from getIntent()
    setIntent(intent)
    if (intent.action == UsbManager.ACTION_USB_DEVICE_ATTACHED) {
      onUsbDeviceAttached()
    }
  }

  /** Implemented in Rust (usb.rs): starts or wakes the camera loop. */
  private external fun onUsbDeviceAttached()

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    // Re-enable immersive mode when window regains focus
    if (hasFocus) {
      enableImmersiveMode()
    }
  }
}
