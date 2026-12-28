package app.movietorrent.search

import app.movietorrent.engine.Category
import app.movietorrent.engine.EngineException
import app.movietorrent.engine.EngineInterface
import app.movietorrent.engine.Movie
import app.movietorrent.engine.Torrent
import java.lang.reflect.Proxy
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class SearchViewModelTest {
    private val engine = FakeEngine()
    private val model by lazy { SearchViewModel(engine) }
    private val names get() = model.state.value.results.map { it.name }

    @Before
    fun setMain() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @After
    fun resetMain() = Dispatchers.resetMain()

    @Test
    fun filtersAndSorts() {
        engine.answer = {
            listOf(
                torrent("b", seeders = 10, size = 1, added = 3),
                torrent("A", seeders = 20, size = 2, added = 2),
                torrent("c", seeders = 0, size = 3, added = 1),
            )
        }
        model.search(" dune ")
        assertEquals(listOf("dune/HD_MOVIES"), engine.requests)
        // By default, dead torrents are hidden.
        assertEquals(listOf("A", "b"), names)

        model.setMinSeeders(0)
        model.setSortBy(SortBy.SIZE)
        assertEquals(listOf("c", "A", "b"), names)
        model.setSortBy(SortBy.ADDED)
        assertEquals(listOf("b", "A", "c"), names)
        model.setSortBy(SortBy.NAME)
        assertEquals(listOf("A", "b", "c"), names)
    }

    @Test
    fun changingCategorySearchesAgain() {
        model.search("  ")
        assertTrue(engine.requests.isEmpty())

        model.setCategory(Category.MOVIES, "")
        model.setCategory(Category.MOVIES, "")
        model.setCategory(Category.TV_SHOWS, "dune")
        assertEquals(listOf("top/MOVIES", "dune/TV_SHOWS"), engine.requests)
    }

    @Test
    fun newSearchReplacesUnfinishedOne() {
        val slow = CompletableDeferred<List<Torrent>>()
        engine.answer = { if (it.startsWith("old")) slow.await() else listOf(torrent("new")) }
        model.search("old")
        model.search("new")
        slow.complete(listOf(torrent("old")))
        assertEquals(listOf("new"), names)
        assertEquals(false, model.state.value.searching)
    }

    @Test
    fun retriesAfterFailure() {
        engine.answer = { throw EngineException.Failed("no network") }
        model.search("dune")
        assertEquals("no network", model.state.value.error)

        engine.answer = { listOf(torrent("a")) }
        model.retry()
        assertNull(model.state.value.error)
        assertEquals(listOf("a"), names)
        assertEquals(listOf("dune/HD_MOVIES", "dune/HD_MOVIES"), engine.requests)
    }

    @Test
    fun detailsAreRememberedUnlessTheyFailed() {
        engine.movie = { throw EngineException.Failed("no network") }
        val torrent = torrent("a")
        model.open(torrent)
        assertEquals(Details.Failed("no network"), model.state.value.details)

        engine.movie = { null }
        model.open(torrent)
        model.close()
        model.open(torrent)
        assertEquals(Details.Missing, model.state.value.details)
        assertEquals(2, engine.movieRequests)

        model.open(torrent("b").copy(posterKey = null))
        assertEquals(Details.Missing, model.state.value.details)
        assertEquals(2, engine.movieRequests)
    }

    @Test
    fun reportsDownloads() = runTest {
        val added = CompletableDeferred<String>()
        engine.added = { added.await() }
        val torrent = torrent("a")
        model.download(torrent)
        model.download(torrent)
        assertEquals(setOf("a"), model.state.value.adding)

        added.complete("Dune")
        assertEquals(DownloadEvent.Started("Dune"), model.events.first())
        assertTrue(model.state.value.adding.isEmpty())
        assertEquals(1, engine.addRequests)

        engine.added = { throw EngineException.Failed("bad magnet") }
        model.download(torrent)
        assertEquals(DownloadEvent.Failed("a", "bad magnet"), model.events.first())
    }

    private fun torrent(name: String, seeders: Int = 1, size: Int = 0, added: Int = 0) = Torrent(
        id = name,
        name = name,
        seeders = seeders.toULong(),
        leechers = 0uL,
        size = size.toULong(),
        sizeText = "",
        added = added.toULong(),
        addedText = "",
        uploader = "",
        magnet = "magnet:$name",
        pageUrl = "",
        posterKey = name,
    )
}

/** Only what the search screen uses; anything else throws. */
private class FakeEngine(
    private val unused: EngineInterface = Proxy.newProxyInstance(
        EngineInterface::class.java.classLoader,
        arrayOf(EngineInterface::class.java),
    ) { _, method, _ -> error("unexpected call: ${method.name}") } as EngineInterface,
) : EngineInterface by unused {
    val requests = mutableListOf<String>()
    var movieRequests = 0
    var addRequests = 0
    var answer: suspend (String) -> List<Torrent> = { emptyList() }
    var movie: suspend (String) -> Movie? = { null }
    var added: suspend (String) -> String = { it }

    override suspend fun search(query: String, category: Category) = request("$query/$category")

    override suspend fun top100(category: Category) = request("top/$category")

    private suspend fun request(what: String): List<Torrent> {
        requests += what
        return answer(what)
    }

    override suspend fun details(key: String): Movie? {
        movieRequests++
        return movie(key)
    }

    override suspend fun addMagnet(magnet: String): String {
        addRequests++
        return added(magnet)
    }
}
