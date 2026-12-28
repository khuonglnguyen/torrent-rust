package app.movietorrent.search

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.movietorrent.R
import app.movietorrent.engine.Torrent
import app.movietorrent.ui.Poster
import app.movietorrent.ui.Posters
import app.movietorrent.ui.seedColor

/** One search result; `index` and `count` decide which corners are rounded. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun TorrentRow(
    torrent: Torrent,
    posters: Posters,
    adding: Boolean,
    index: Int,
    count: Int,
    onOpen: () -> Unit,
    onDownload: () -> Unit,
) {
    SegmentedListItem(
        onClick = onOpen,
        shapes = ListItemDefaults.segmentedShapes(index, count),
        leadingContent = { Poster(posterImage(torrent.posterKey, posters), Modifier.size(56.dp, 84.dp)) },
        supportingContent = {
            FlowRow(Modifier.padding(top = 4.dp), Arrangement.spacedBy(12.dp)) {
                Peers(
                    R.drawable.ic_arrow_upward,
                    torrent.seeders.toString(),
                    stringResource(R.string.seeders, torrent.seeders.toString()),
                    seedColor(torrent.seeders),
                )
                Peers(
                    R.drawable.ic_arrow_downward,
                    torrent.leechers.toString(),
                    stringResource(R.string.leechers, torrent.leechers.toString()),
                    LocalContentColor.current,
                )
                Text(torrent.sizeText)
            }
        },
        trailingContent = {
            FilledTonalIconButton(onClick = onDownload, enabled = !adding) {
                if (adding) {
                    LoadingIndicator(Modifier.size(24.dp))
                } else {
                    Icon(painterResource(R.drawable.ic_download), stringResource(R.string.download))
                }
            }
        },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            torrent.name,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.titleSmall,
        )
    }
}

/** The poster for a `posterKey`, or null while loading or if there isn't one. */
@Composable
fun posterImage(key: String?, posters: Posters): ImageBitmap? {
    val image by produceState<ImageBitmap?>(null, key, posters) { value = key?.let { posters.load(it) } }
    return image
}

@Composable
private fun Peers(@DrawableRes icon: Int, count: String, description: String, color: Color) {
    Row(
        Modifier.clearAndSetSemantics { contentDescription = description },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(painterResource(icon), null, Modifier.size(16.dp), tint = color)
        Text(count, color = color)
    }
}
