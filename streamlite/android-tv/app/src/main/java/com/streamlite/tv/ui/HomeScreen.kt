package com.streamlite.tv.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.streamlite.tv.data.MediaEntry
import com.streamlite.tv.data.TvViewModel
import com.streamlite.tv.ui.theme.Primary
import com.streamlite.tv.ui.theme.TextPrimary
import com.streamlite.tv.ui.theme.TextSecondary

@Composable
fun HomeScreen(
    viewModel: TvViewModel,
    onOpenLibrary: () -> Unit,
    onOpenNetwork: () -> Unit,
    onOpenSettings: () -> Unit,
    onAddFolder: () -> Unit,
    onPlay: (MediaEntry) -> Unit,
) {
    val continueItems = viewModel.continueWatching()
    val recent = viewModel.items
    val featured = continueItems.firstOrNull() ?: recent.firstOrNull()

    val playFocus = remember { FocusRequester() }
    val emptyFocus = remember { FocusRequester() }

    if (featured != null) {
        RequestInitialFocus(playFocus, key = featured.uri.toString())
    } else {
        RequestInitialFocus(emptyFocus, key = "empty")
    }

    Column(Modifier.fillMaxSize()) {
        TopBar(
            trailing = {
                ActionButton("Biblioteca", onOpenLibrary, primary = false)
                ActionButton("Rede DLNA", onOpenNetwork, primary = false)
                ActionButton("Ajustes", onOpenSettings, primary = false)
            },
        )

        if (featured == null) {
            EmptyState(
                title = "Sua biblioteca está vazia",
                message = "Adicione uma pasta com filmes e séries para começar. " +
                    "Também é possível navegar por servidores DLNA.",
                actionLabel = "Adicionar pasta",
                onAction = onAddFolder,
                focusRequester = emptyFocus,
            )
        } else {
            Column(
                Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
            ) {
                Hero(
                    entry = featured,
                    viewModel = viewModel,
                    focusRequester = playFocus,
                    onPlay = onPlay,
                    onOpenLibrary = onOpenLibrary,
                )

                if (continueItems.isNotEmpty()) {
                    SectionHeader("Continuar assistindo")

                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 40.dp),
                        horizontalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        items(continueItems, key = { it.uri.toString() }) { entry ->
                            FocusableCard(
                                title = entry.title,
                                subtitle = entry.subtitle.ifBlank {
                                    sizeLabel(entry.sizeBytes)
                                },
                                seed = entry.title,
                                onClick = { onPlay(entry) },
                                progress = progressOf(entry, viewModel.resume),
                                badge = "RETOMAR",
                            )
                        }
                    }
                }

                SectionHeader("Adicionados recentemente")

                LazyRow(
                    contentPadding = PaddingValues(horizontal = 40.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    items(recent.take(40), key = { it.uri.toString() }) { entry ->
                        FocusableCard(
                            title = entry.title,
                            subtitle = entry.subtitle.ifBlank {
                                entry.folder.ifBlank { sizeLabel(entry.sizeBytes) }
                            },
                            seed = entry.title,
                            onClick = { onPlay(entry) },
                            progress = progressOf(entry, viewModel.resume),
                        )
                    }
                }

                Spacer(Modifier.height(34.dp))
            }
        }
    }
}

@Composable
private fun Hero(
    entry: MediaEntry,
    viewModel: TvViewModel,
    focusRequester: FocusRequester,
    onPlay: (MediaEntry) -> Unit,
    onOpenLibrary: () -> Unit,
) {
    val progress = viewModel.progressFor(entry.uri.toString())
    val fraction = progress
        ?.takeIf { it.durationMs > 0L }
        ?.let { (it.positionMs.toFloat() / it.durationMs.toFloat()).coerceIn(0f, 1f) }

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 44.dp, vertical = 6.dp)
            .height(300.dp)
            .clip(RoundedCornerShape(22.dp))
            .background(posterBrush(entry.title)),
    ) {
        Box(
            modifier = Modifier
                .matchParentSize()
                .background(
                    Brush.horizontalGradient(
                        listOf(
                            Color(0xF50F1117),
                            Color(0xCC0F1117),
                            Color(0x220F1117),
                        ),
                    ),
                ),
        )

        Column(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(36.dp)
                .widthIn(max = 760.dp),
        ) {
            Text(
                text = "EM DESTAQUE",
                style = MaterialTheme.typography.labelLarge,
                color = Primary,
            )

            Spacer(Modifier.height(6.dp))

            Text(
                text = entry.title,
                style = MaterialTheme.typography.displaySmall,
                color = TextPrimary,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )

            Spacer(Modifier.height(6.dp))

            val details = listOf(entry.subtitle, entry.folder, sizeLabel(entry.sizeBytes))
                .filter { it.isNotBlank() }
                .joinToString("   •   ")

            Text(
                text = details,
                style = MaterialTheme.typography.bodyLarge,
                color = TextSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )

            if (progress != null && fraction != null) {
                Spacer(Modifier.height(12.dp))

                Box(
                    modifier = Modifier
                        .width(280.dp)
                        .height(5.dp)
                        .clip(RoundedCornerShape(3.dp))
                        .background(Color(0x55FFFFFF)),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(fraction)
                            .height(5.dp)
                            .background(Primary),
                    )
                }

                Spacer(Modifier.height(6.dp))

                Text(
                    text = "${formatClock(progress.positionMs)} de ${formatClock(progress.durationMs)}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = TextSecondary,
                )
            }

            Spacer(Modifier.height(18.dp))

            Row {
                ActionButton(
                    text = if (fraction != null) "Continuar" else "Assistir",
                    onClick = { onPlay(entry) },
                    modifier = Modifier.focusRequester(focusRequester),
                )

                ActionButton(
                    text = "Ver biblioteca",
                    onClick = onOpenLibrary,
                    primary = false,
                )
            }
        }
    }
}
