package com.plyg.airgallery

import android.content.Intent
import android.os.Bundle
import dev.kompozr.KompozActivity

/** Gallery's activity: drawn by KompozR (libgallery.so); GalleryBridge is what the Rust side calls for Android's media. */
class MainActivity : KompozActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        GalleryBridge.init(this)
        GalleryBridge.handleIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        GalleryBridge.handleIntent(intent)
    }

    @Deprecated("Activity's own result path (KompozActivity is a plain Activity)")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION") super.onActivityResult(requestCode, resultCode, data)
        GalleryBridge.activityResult(requestCode, resultCode, data)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        GalleryBridge.permissionsResult()
    }

    override fun onResume() {
        super.onResume()
        // A permission changed in the system's settings while away: the library is read again.
        GalleryBridge.resumed()
    }
}
