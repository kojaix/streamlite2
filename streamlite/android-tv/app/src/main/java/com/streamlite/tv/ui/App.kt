package com.streamlite.tv.ui

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.streamlite.tv.data.MediaEntry
import com.streamlite.tv.data.PlayRequest
import com.streamlite.tv.data.TvViewModel
import com.streamlite.tv.ui.theme.Background
import com.streamlite.tv.ui.theme.Primary
import com.streamlite.tv.ui.theme.TextPrimary
import kotlinx.coroutines.delay

sealed interface Screen {
    data object Home : Screen
    data object Library : Screen
    data object Network : Screen
    data object Settings : Screen
    data class Player(val request: PlayRequest) : Screen
}

@Composable
fun AppRoot() {
    val viewModel: TvViewModel = viewModel()
    val context = LocalContext.current

    val stack = remember { mutableStateListOf<Screen>(Screen.Home) }
    var message by remember { mutableStateOf<String?>(null) }

    val folderPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult

        runCatching {
            context.contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        }

        viewModel.addSource(uri)
    }

    fun openFolderPicker() {
        runCatching { folderPicker.launch(null) }
            .onFailure { message = "Não foi possível abrir o seletor de pastas." }
    }

    fun push(screen: Screen) {
        if (stack.lastOrNull() is Screen.Player) return
        stack.add(screen)
    }

    fun back() {
        if (stack.size > 1) stack.removeAt(stack.lastIndex)
    }

    fun resumePosition(key: String): Long {
        val progress = viewModel.progressFor(key) ?: return 0L

        val valid = progress.positionMs > 15_000L &&
            (progress.durationMs <= 0L || progress.positionMs < progress.durationMs - 30_000L)

        return if (valid) progress.positionMs else 0L
    }

    fun play(entry: MediaEntry) {
        val key = entry.uri.toString()
        push(
            Screen.Player(
                PlayRequest(
                    uri = entry.uri,
                    title = entry.title,
                    key = key,
                    positionMs = resumePosition(key),
                ),
            ),
        )
    }

    fun playUrl(url: String, title: String) {
        val uri = runCatching { Uri.parse(url) }.getOrNull() ?: return
        push(
            Screen.Player(
                PlayRequest(
                    uri = uri,
                    title = title,
                    key = url,
                    positionMs = resumePosition(url),
                ),
            ),
        )
    }

    LaunchedEffect(viewModel.message) {
        val visible = viewModel.message ?: return@LaunchedEffect
        message = visible
        delay(4200)
        viewModel.dismissMessage()
        message = null
    }

    BackHandler(enabled = stack.size > 1) { back() }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Background),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.radialGradient(
                        colors = listOf(Color(0x2A8C6CFF), Color(0x00000000)),
                        radius = 1500f,
                    ),
                ),
        )

        when (val screen = stack.last()) {
            Screen.Home -> HomeScreen(
                viewModel = viewModel,
                onOpenLibrary = { push(Screen.Library) },
                onOpenNetwork = { push(Screen.Network) },
                onOpenSettings = { push(Screen.Settings) },
                onAddFolder = { openFolderPicker() },
                onPlay = ::play,
            )

            Screen.Library -> LibraryScreen(
                viewModel = viewModel,
                onBack = { back() },
                onPlay = ::play,
            )

            Screen.Network -> NetworkScreen(
                viewModel = viewModel,
                onBack = { back() },
                onPlayUrl = ::playUrl,
            )

            Screen.Settings -> SettingsScreen(
                viewModel = viewModel,
                onBack = { back() },
                onAddFolder = { openFolderPicker() },
                onOpenNetwork = { push(Screen.Network) },
            )

            is Screen.Player -> PlayerScreen(
                request = screen.request,
                onBack = { back() },
                onSaveProgress = { position, duration ->
                    viewModel.saveProgress(screen.request.key, position, duration)
                },
                onNext = viewModel.nextEpisode(screen.request.key)?.let { next ->
                    {
                        val nextKey = next.uri.toString()
                        stack[stack.lastIndex] = Screen.Player(
                            PlayRequest(
                                uri = next.uri,
                                title = next.title + " • " + next.subtitle,
                                key = nextKey,
                                positionMs = 0L,
                            ),
                        )
                        message = "Próximo episódio: ${next.subtitle}"
                    }
                },
            )
        }

        message?.let { text ->
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 30.dp)
                    .widthIn(max = 900.dp)
                    .clip(RoundedCornerShape(50))
                    .background(Color(0xEE1B1F2B))
                    .padding(horizontal = 26.dp, vertical = 13.dp),
            ) {
                Column {
                    Text(
                        text = text,
                        style = MaterialTheme.typography.bodyLarge,
                        color = TextPrimary,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}
