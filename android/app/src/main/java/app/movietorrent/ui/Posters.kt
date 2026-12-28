package app.movietorrent.ui

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import app.movietorrent.R
import app.movietorrent.engine.EngineException
import app.movietorrent.engine.EngineInterface
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext

/** Loads small posters, a few at a time, and remembers them (including which movies have none). */
class Posters(private val engine: EngineInterface, private val scope: CoroutineScope) {
    private val slots = Semaphore(6)
    private val cache = LruCache<String, Deferred<ImageBitmap?>>(400)

    /** Loading continues even if the caller scrolls away. */
    suspend fun load(key: String): ImageBitmap? {
        val loading = cache[key] ?: scope.async { fetch(key) }.also { cache.put(key, it) }
        return loading.await()
    }

    private suspend fun fetch(key: String): ImageBitmap? =
        try {
            slots.withPermit { engine.poster(key) }?.let { decodeImage(it) }
        } catch (_: EngineException) {
            // Try again the next time it scrolls into view.
            cache.remove(key)
            null
        }
}

suspend fun decodeImage(bytes: ByteArray): ImageBitmap? =
    withContext(Dispatchers.Default) { BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap() }

/** A poster, or a placeholder while `image` is null. The size comes from `modifier`. */
@Composable
fun Poster(image: ImageBitmap?, modifier: Modifier = Modifier) {
    Box(
        modifier.clip(MaterialTheme.shapes.small).background(MaterialTheme.colorScheme.surfaceContainerHighest),
        Alignment.Center,
    ) {
        if (image != null) {
            Image(image, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        } else {
            Icon(
                painterResource(R.drawable.ic_movie),
                null,
                Modifier.fillMaxWidth(0.5f),
                tint = MaterialTheme.colorScheme.outline,
            )
        }
    }
}
