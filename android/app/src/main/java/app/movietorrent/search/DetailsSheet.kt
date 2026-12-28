package app.movietorrent.search

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.widget.Toast
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import app.movietorrent.R
import app.movietorrent.engine.Movie
import app.movietorrent.engine.Torrent
import app.movietorrent.ui.Poster
import app.movietorrent.ui.Posters
import app.movietorrent.ui.seedColor

/** Movie information and everything that can be done with a search result. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DetailsSheet(
    torrent: Torrent,
    details: Details,
    posters: Posters,
    onDownload: () -> Unit,
    onClose: () -> Unit,
) {
    // Without PartiallyExpanded: always opens at full height.
    val sheet = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))
    ModalBottomSheet(onDismissRequest = onClose, sheetState = sheet) {
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            val movie = (details as? Details.Ready)?.movie
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                // The small poster fills in until the large one arrives.
                val poster = (details as? Details.Ready)?.poster ?: posterImage(torrent.posterKey, posters)
                Poster(poster, Modifier.size(120.dp, 178.dp))
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(movie?.title ?: torrent.name, style = MaterialTheme.typography.titleLarge)
                    if (movie != null) MovieSummary(movie)
                }
            }
            when (details) {
                Details.Loading -> LinearWavyProgressIndicator(Modifier.fillMaxWidth())
                Details.Missing -> Text(stringResource(R.string.details_missing))
                is Details.Failed -> Text(
                    stringResource(R.string.details_failed, details.message),
                    color = MaterialTheme.colorScheme.error,
                )
                is Details.Ready -> MovieText(details.movie)
            }
            HorizontalDivider()
            TorrentText(torrent)
        }
        Actions(torrent, movieUrl = (details as? Details.Ready)?.movie?.imdbUrl, onDownload)
    }
}

@Composable
private fun MovieSummary(movie: Movie) {
    if (movie.rating.isNotEmpty()) {
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(
                painterResource(R.drawable.ic_star),
                null,
                Modifier.size(18.dp),
                tint = MaterialTheme.colorScheme.primary,
            )
            Text(movie.rating, style = MaterialTheme.typography.titleSmall)
        }
    }
    val kind = stringResource(if (movie.isSeries) R.string.series else R.string.movie)
    Text(
        listOf(movie.year, kind, movie.runtime).filter { it.isNotEmpty() }.joinToString(" · "),
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        style = MaterialTheme.typography.bodyMedium,
    )
    if (movie.genres.isNotEmpty()) {
        Text(
            movie.genres.joinToString(", "),
            color = MaterialTheme.colorScheme.primary,
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

@Composable
private fun MovieText(movie: Movie) {
    Text(
        movie.description.ifEmpty { stringResource(R.string.no_description) },
        style = MaterialTheme.typography.bodyMedium,
    )
    Labeled(R.string.director, movie.director.joinToString(", "))
    Labeled(R.string.cast, movie.cast.joinToString(", "))
    Labeled(R.string.awards, movie.awards)
}

/** Shows nothing if `text` is empty. */
@Composable
private fun Labeled(@StringRes label: Int, text: String) {
    if (text.isEmpty()) return
    Column {
        Text(
            stringResource(label),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            style = MaterialTheme.typography.labelMedium,
        )
        Text(text, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun TorrentText(torrent: Torrent) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(torrent.name, style = MaterialTheme.typography.bodyMedium)
        Row {
            Text(
                stringResource(R.string.seeders, torrent.seeders.toString()),
                color = seedColor(torrent.seeders),
                style = MaterialTheme.typography.labelMedium,
            )
            val leechers = stringResource(R.string.leechers, torrent.leechers.toString())
            val rest = listOf(leechers, torrent.sizeText, torrent.uploader, torrent.addedText)
            Text(
                rest.filter { it.isNotEmpty() }.joinToString("") { " · $it" },
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.labelMedium,
            )
        }
    }
}

@Composable
private fun Actions(torrent: Torrent, movieUrl: String?, onDownload: () -> Unit) {
    val context = LocalContext.current
    Column(Modifier.padding(24.dp, 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Secondary(R.drawable.ic_link, R.string.copy_magnet) { copy(context, torrent.magnet) }
            Secondary(R.drawable.ic_open_in_new, R.string.torrent_page) { openUrl(context, torrent.pageUrl) }
            if (movieUrl != null) {
                Secondary(R.drawable.ic_open_in_new, R.string.imdb) { openUrl(context, movieUrl) }
            }
        }
        Button(onDownload, Modifier.fillMaxWidth()) {
            ButtonContent(R.drawable.ic_download, R.string.download)
        }
    }
}

@Composable
private fun Secondary(@DrawableRes icon: Int, @StringRes text: Int, onClick: () -> Unit) {
    FilledTonalButton(onClick, contentPadding = ButtonDefaults.ButtonWithIconContentPadding) { ButtonContent(icon, text) }
}

@Composable
private fun ButtonContent(@DrawableRes icon: Int, @StringRes text: Int) {
    Icon(painterResource(icon), null, Modifier.padding(end = ButtonDefaults.IconSpacing).size(ButtonDefaults.IconSize))
    Text(stringResource(text))
}

private fun copy(context: Context, magnet: String) {
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("magnet", magnet))
    // From Android 13, the system shows its own "copied" notification.
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        Toast.makeText(context, R.string.copied, Toast.LENGTH_SHORT).show()
    }
}

private fun openUrl(context: Context, url: String) {
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(context, R.string.no_browser, Toast.LENGTH_SHORT).show()
    }
}
