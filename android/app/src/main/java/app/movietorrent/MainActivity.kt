package app.movietorrent

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Process
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.lifecycle.lifecycleScope
import app.movietorrent.ui.App
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        // Before Android 12, Back on the first screen destroys the activity, which quits the app.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) {
            onBackPressedDispatcher.addCallback(this) { moveTaskToBack(true) }
        }
        setContent { App() }
        lifecycleScope.launch {
            EngineHolder.downloading.first { it }
            askNotificationPermission()
        }
    }

    /** Swiping the app away from the recent apps quits it completely, including downloads. */
    override fun onDestroy() {
        super.onDestroy()
        if (isFinishing) {
            DownloadService.update(this, false, "", 0)
            EngineHolder.shutdown()
            Process.killProcess(Process.myPid())
        }
    }

    private fun askNotificationPermission() {
        if (askedNotificationPermission) return
        askedNotificationPermission = true
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
        }
    }

    private companion object {
        /** At most once each time the app runs. */
        var askedNotificationPermission = false
    }
}
