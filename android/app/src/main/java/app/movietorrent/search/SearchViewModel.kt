package app.movietorrent.search

import androidx.compose.ui.graphics.ImageBitmap
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.movietorrent.engine.Category
import app.movietorrent.engine.EngineException
import app.movietorrent.engine.EngineInterface
import app.movietorrent.engine.Movie
import app.movietorrent.engine.Torrent
import app.movietorrent.ui.Posters
import app.movietorrent.ui.decodeImage
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class SortBy { SEEDERS, SIZE, ADDED, NAME }

data class SearchState(
    val category: Category = Category.HD_MOVIES,
    val sortBy: SortBy = SortBy.SEEDERS,
    val minSeeders: Int = 1,
    val searching: Boolean = false,
    /** Everything found; `null` before the first search. */
    val found: List<Torrent>? = null,
    /** Why the last search failed. */
    val error: String? = null,
    /** IDs of torrents being handed to the download engine. */
    val adding: Set<String> = emptySet(),
    val opened: Torrent? = null,
    val details: Details = Details.Loading,
) {
    /** What the list shows: `found`, filtered and sorted. */
    val results: List<Torrent> = found.orEmpty()
        .filter { it.seeders >= minSeeders.toULong() }
        .let { list ->
            when (sortBy) {
                SortBy.SEEDERS -> list.sortedByDescending { it.seeders }
                SortBy.SIZE -> list.sortedByDescending { it.size }
                SortBy.ADDED -> list.sortedByDescending { it.added }
                SortBy.NAME -> list.sortedBy { it.name.lowercase() }
            }
        }
}

/** Movie information for the open torrent. */
sealed interface Details {
    data object Loading : Details
    data object Missing : Details
    data class Failed(val message: String) : Details
    class Ready(val movie: Movie, val poster: ImageBitmap?) : Details
}

/** The outcome of tapping "Tải", shown briefly at the bottom of the screen. */
sealed interface DownloadEvent {
    data class Started(val name: String) : DownloadEvent
    data class Failed(val name: String, val message: String) : DownloadEvent
}

class SearchViewModel(private val engine: EngineInterface) : ViewModel() {
    val posters = Posters(engine, viewModelScope)

    private val _state = MutableStateFlow(SearchState())
    val state: StateFlow<SearchState> = _state.asStateFlow()

    private val _events = Channel<DownloadEvent>(Channel.BUFFERED)
    val events: Flow<DownloadEvent> = _events.receiveAsFlow()

    private val movies = HashMap<String, Details>()
    private var searchJob: Job? = null
    private var detailsJob: Job? = null

    /** What the results came from, for changing category and retrying. `null`: the Top 100. */
    private var query: String? = null

    /** Blank text is ignored. */
    fun search(text: String) {
        if (text.isNotBlank()) load(text.trim())
    }

    fun showTop100() = load(null)

    fun retry() = load(query)

    /** `text` is what's in the search field; if blank, shows the category's Top 100. */
    fun setCategory(category: Category, text: String) {
        if (category == _state.value.category) return
        _state.update { it.copy(category = category) }
        load(text.trim().ifEmpty { null })
    }

    fun setSortBy(sortBy: SortBy) = _state.update { it.copy(sortBy = sortBy) }

    fun setMinSeeders(minSeeders: Int) = _state.update { it.copy(minSeeders = minSeeders) }

    private fun load(newQuery: String?) {
        query = newQuery
        searchJob?.cancel()
        _state.update { it.copy(searching = true, error = null) }
        searchJob = viewModelScope.launch {
            val category = _state.value.category
            try {
                val found = if (newQuery == null) engine.top100(category) else engine.search(newQuery, category)
                _state.update { it.copy(searching = false, found = found) }
            } catch (e: EngineException) {
                _state.update { it.copy(searching = false, found = null, error = e.message) }
            }
        }
    }

    fun download(torrent: Torrent) {
        if (torrent.id in _state.value.adding) return
        _state.update { it.copy(adding = it.adding + torrent.id) }
        viewModelScope.launch {
            val event = try {
                DownloadEvent.Started(engine.addMagnet(torrent.magnet))
            } catch (e: EngineException) {
                DownloadEvent.Failed(torrent.name, e.message.orEmpty())
            }
            _state.update { it.copy(adding = it.adding - torrent.id) }
            _events.send(event)
        }
    }

    fun open(torrent: Torrent) {
        detailsJob?.cancel()
        val key = torrent.posterKey
        val known = if (key == null) Details.Missing else movies[key]
        _state.update { it.copy(opened = torrent, details = known ?: Details.Loading) }
        if (key == null || known != null) return
        detailsJob = viewModelScope.launch {
            val details = try {
                val movie = engine.details(key)
                if (movie == null) Details.Missing else Details.Ready(movie, movie.poster?.let { decodeImage(it) })
            } catch (e: EngineException) {
                Details.Failed(e.message.orEmpty())
            }
            // After a failure, try again the next time it's opened.
            if (details !is Details.Failed) movies[key] = details
            _state.update { it.copy(details = details) }
        }
    }

    fun close() {
        detailsJob?.cancel()
        _state.update { it.copy(opened = null) }
    }
}
