package app.movietorrent

import android.content.Context
import android.os.Build
import android.os.Environment
import android.util.Log
import app.movietorrent.engine.Engine
import java.io.File
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The Rust engine (crates/android). It belongs to the process, so it outlives the activity. */
object EngineHolder {
    private const val TAG = "MovieTorrent"

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var engine: Deferred<Engine>? = null

    private val _downloading = MutableStateFlow(false)

    /** Whether at least one torrent is downloading. */
    val downloading: StateFlow<Boolean> = _downloading.asStateFlow()

    /** Starts the engine the first time; if that fails, `await()` throws. */
    @Synchronized
    fun get(context: Context): Deferred<Engine> {
        val app = context.applicationContext
        return engine ?: scope.async { start(app) }.also { engine = it }
    }

    /** Saves state; to be called right before the process is killed. */
    @OptIn(ExperimentalCoroutinesApi::class)
    @Synchronized
    fun shutdown() {
        val started = engine ?: return
        if (started.isCompleted && started.getCompletionExceptionOrNull() == null) {
            started.getCompleted().shutdown()
        }
    }

    private fun start(context: Context): Engine {
        System.loadLibrary("movie_torrent_android")
        initNative(context)
        val engine = Engine(
            outputDir = downloadDir(context).path,
            stateDir = context.filesDir.path,
            updateDir = File(context.filesDir, "updates").path,
        )
        scope.launch { reportProgress(context, engine) }
        return engine
    }

    /** Implemented in crates/android/src/init.rs. */
    private external fun initNative(context: Context)

    /** Keeps the foreground service in step with the engine. */
    private suspend fun reportProgress(context: Context, engine: Engine) {
        while (true) {
            val progress = engine.progress()
            // While downloading, call regularly so that a service that couldn't start is retried.
            if (progress != null || _downloading.value) {
                withContext(Dispatchers.Main) {
                    DownloadService.update(context, progress != null, progress?.text ?: "", progress?.percent ?: 0)
                }
            }
            _downloading.value = progress != null
            delay(2000)
        }
    }

    /**
     * Android 11 and later let the app write directly to Download without any permission; older
     * versions use the app's own directory on shared storage.
     */
    private fun downloadDir(context: Context): File {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val downloads = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
            val shared = File(downloads, "MovieTorrent")
            if (isWritable(shared)) return shared
        }
        return context.getExternalFilesDir(Environment.DIRECTORY_MOVIES) ?: File(context.filesDir, "movies")
    }

    private fun isWritable(dir: File): Boolean =
        try {
            (dir.isDirectory || dir.mkdirs()) && File.createTempFile("probe", ".tmp", dir).delete()
        } catch (e: IOException) {
            Log.w(TAG, "Cannot write to $dir", e)
            false
        }
}
