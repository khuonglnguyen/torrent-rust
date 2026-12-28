package app.movietorrent.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.viewmodel.compose.viewModel
import app.movietorrent.EngineHolder
import app.movietorrent.R
import app.movietorrent.engine.Engine
import app.movietorrent.search.SearchScreen
import app.movietorrent.search.SearchViewModel
import kotlinx.coroutines.CancellationException

@Composable
fun App() {
    AppTheme {
        Surface(Modifier.fillMaxSize()) {
            val context = LocalContext.current
            val start by produceState<Result<Engine>?>(null) {
                value = try {
                    Result.success(EngineHolder.get(context).await())
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Throwable) {
                    // Includes UnsatisfiedLinkError: a phone whose CPU the APK wasn't built for.
                    Result.failure(e)
                }
            }
            start?.fold(
                onSuccess = { engine -> SearchScreen(viewModel { SearchViewModel(engine) }) },
                onFailure = {
                    Message(
                        icon = R.drawable.ic_error,
                        title = stringResource(R.string.fatal_title),
                        text = it.message ?: it.toString(),
                        modifier = Modifier.safeDrawingPadding(),
                    )
                },
            ) ?: Starting()
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Starting() {
    Box(Modifier.fillMaxSize(), Alignment.Center) { LoadingIndicator() }
}
