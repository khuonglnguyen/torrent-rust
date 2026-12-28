package app.movietorrent.search

import androidx.annotation.StringRes
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SuggestionChip
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.movietorrent.R
import app.movietorrent.engine.Category
import app.movietorrent.ui.Message
import kotlinx.coroutines.flow.collectLatest

@Composable
fun SearchScreen(model: SearchViewModel) {
    val state by model.state.collectAsStateWithLifecycle()
    val snackbar = remember { SnackbarHostState() }
    val resources = LocalResources.current
    LaunchedEffect(model, resources) {
        model.events.collectLatest {
            snackbar.showSnackbar(
                when (it) {
                    is DownloadEvent.Started -> resources.getString(R.string.download_started, it.name)
                    is DownloadEvent.Failed -> resources.getString(R.string.download_failed, it.name, it.message)
                },
            )
        }
    }

    var text by rememberSaveable { mutableStateOf("") }
    Scaffold(
        topBar = {
            Column(
                Modifier
                    .fillMaxWidth()
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                SearchField(
                    text,
                    onTextChange = { text = it },
                    onSearch = { model.search(text) },
                    Modifier.widthIn(max = CONTENT_WIDTH).fillMaxWidth().padding(16.dp, 8.dp),
                )
                Filters(state, model, text, Modifier.widthIn(max = CONTENT_WIDTH))
            }
        },
        snackbarHost = { SnackbarHost(snackbar) },
        contentWindowInsets = WindowInsets.safeDrawing,
    ) { padding ->
        Results(state, model, padding)
    }

    state.opened?.let { torrent ->
        DetailsSheet(
            torrent,
            state.details,
            model.posters,
            onDownload = {
                model.close()
                model.download(torrent)
            },
            onClose = model::close,
        )
    }
}

/** Lines longer than this are hard to scan on tablets. */
private val CONTENT_WIDTH = 840.dp

@Composable
private fun SearchField(
    text: String,
    onTextChange: (String) -> Unit,
    onSearch: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val focus = LocalFocusManager.current
    TextField(
        text,
        onTextChange,
        modifier,
        placeholder = { Text(stringResource(R.string.search_hint), maxLines = 1) },
        leadingIcon = { Icon(painterResource(R.drawable.ic_search), null) },
        trailingIcon = if (text.isEmpty()) {
            null
        } else {
            {
                IconButton(onClick = { onTextChange("") }) {
                    Icon(painterResource(R.drawable.ic_close), stringResource(R.string.clear))
                }
            }
        },
        singleLine = true,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(
            onSearch = {
                focus.clearFocus()
                onSearch()
            },
        ),
        shape = MaterialTheme.shapes.extraLarge,
        colors = TextFieldDefaults.colors(
            focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
        ),
    )
}

@Composable
private fun Filters(state: SearchState, model: SearchViewModel, text: String, modifier: Modifier = Modifier) {
    Row(
        modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        SuggestionChip(
            onClick = model::showTop100,
            label = { Text(stringResource(R.string.top100)) },
            icon = { Icon(painterResource(R.drawable.ic_local_fire_department), null, Modifier.size(18.dp)) },
        )
        Choice(Category.entries, state.category, { stringResource(it.label) }) { model.setCategory(it, text) }
        Choice(SortBy.entries, state.sortBy, { stringResource(it.label) }, model::setSortBy)
        Choice(
            listOf(0, 1, 5, 10, 50, 100),
            state.minSeeders,
            { stringResource(R.string.min_seeders, it) },
            model::setMinSeeders,
        )
    }
}

/** A chip that opens a menu of `options`. */
@Composable
private fun <T> Choice(options: List<T>, selected: T, label: @Composable (T) -> String, onSelect: (T) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        FilterChip(
            selected = true,
            onClick = { open = true },
            label = { Text(label(selected)) },
            trailingIcon = { Icon(painterResource(R.drawable.ic_arrow_drop_down), null, Modifier.size(18.dp)) },
        )
        DropdownMenu(open, onDismissRequest = { open = false }) {
            for (option in options) {
                DropdownMenuItem(
                    text = { Text(label(option)) },
                    onClick = {
                        open = false
                        onSelect(option)
                    },
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Results(state: SearchState, model: SearchViewModel, padding: PaddingValues) {
    val inside = Modifier.padding(padding)
    when {
        state.error != null -> Message(
            R.drawable.ic_error,
            stringResource(R.string.search_failed_title),
            state.error,
            inside,
        ) { Button(onClick = model::retry) { Text(stringResource(R.string.retry)) } }

        state.found == null && state.searching ->
            Box(inside.fillMaxSize(), Alignment.Center) { LoadingIndicator(Modifier.size(64.dp)) }

        state.found == null -> Message(
            R.drawable.ic_movie,
            stringResource(R.string.search_start_title),
            stringResource(R.string.search_start_text),
            inside,
        ) { Button(onClick = model::showTop100) { Text(stringResource(R.string.top100)) } }

        else -> Box(Modifier.fillMaxSize(), Alignment.TopCenter) {
            if (state.results.isEmpty()) {
                Message(
                    R.drawable.ic_search,
                    stringResource(R.string.search_nothing_title),
                    if (state.found.isEmpty()) {
                        stringResource(R.string.search_nothing_text)
                    } else {
                        stringResource(R.string.search_filtered_text, state.found.size, state.minSeeders)
                    },
                    inside,
                )
            } else {
                ResultList(state, model, padding)
            }
            // The previous results stay visible while loading new ones.
            if (state.searching) LinearWavyProgressIndicator(inside.fillMaxWidth())
        }
    }
}

@Composable
private fun ResultList(state: SearchState, model: SearchViewModel, padding: PaddingValues) {
    val list = rememberLazyListState()
    // New results or a new order: start from the top.
    var shown by remember { mutableStateOf(state.found to state.sortBy) }
    LaunchedEffect(state.found, state.sortBy) {
        if (shown.first !== state.found || shown.second != state.sortBy) list.scrollToItem(0)
        shown = state.found to state.sortBy
    }
    LazyColumn(
        Modifier.widthIn(max = CONTENT_WIDTH).fillMaxSize().padding(horizontal = 16.dp),
        list,
        contentPadding = padding,
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        item(key = "count") {
            Text(
                pluralStringResource(R.plurals.result_count, state.results.size, state.results.size),
                Modifier.padding(top = 12.dp, bottom = 8.dp),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.labelLarge,
            )
        }
        itemsIndexed(state.results) { index, torrent ->
            TorrentRow(
                torrent,
                model.posters,
                adding = torrent.id in state.adding,
                index,
                state.results.size,
                onOpen = { model.open(torrent) },
                onDownload = { model.download(torrent) },
            )
        }
    }
}

@get:StringRes
private val Category.label: Int
    get() = when (this) {
        Category.ALL_VIDEO -> R.string.category_all_video
        Category.MOVIES -> R.string.category_movies
        Category.HD_MOVIES -> R.string.category_hd_movies
        Category.UHD_MOVIES -> R.string.category_uhd_movies
        Category.TV_SHOWS -> R.string.category_tv_shows
        Category.HD_TV_SHOWS -> R.string.category_hd_tv_shows
    }

@get:StringRes
private val SortBy.label: Int
    get() = when (this) {
        SortBy.SEEDERS -> R.string.sort_seeders
        SortBy.SIZE -> R.string.sort_size
        SortBy.ADDED -> R.string.sort_added
        SortBy.NAME -> R.string.sort_name
    }
