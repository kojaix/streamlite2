package com.streamlite.tv.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.Box
import com.streamlite.tv.data.TvViewModel
import com.streamlite.tv.ui.theme.Primary
import com.streamlite.tv.ui.theme.TextSecondary

@Composable
fun SettingsScreen(
    viewModel: TvViewModel,
    onBack: () -> Unit,
    onAddFolder: () -> Unit,
    onOpenNetwork: () -> Unit,
) {
    val addFocus = remember { FocusRequester() }

    RequestInitialFocus(addFocus, key = viewModel.sources.size)

    Column(Modifier.fillMaxSize()) {
        TopBar(onBack = onBack)

        Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState()),
        ) {
            SectionHeader("Fontes de mídia")

            Text(
                text = "Pastas autorizadas para leitura. Funciona com armazenamento interno, " +
                    "cartões, pendrives e HDs USB.",
                style = MaterialTheme.typography.bodyLarge,
                color = TextSecondary,
                modifier = Modifier.padding(start = 48.dp, end = 48.dp, bottom = 10.dp),
            )

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 48.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ActionButton(
                    text = "Adicionar pasta",
                    onClick = onAddFolder,
                    modifier = Modifier.focusRequester(addFocus),
                )

                ActionButton(
                    text = "Escanear agora",
                    onClick = { viewModel.scan() },
                    primary = false,
                )

                ActionButton(
                    text = "Rede DLNA",
                    onClick = onOpenNetwork,
                    primary = false,
                )
            }

            if (viewModel.sources.isEmpty()) {
                Text(
                    text = "Nenhuma pasta adicionada ainda.",
                    style = MaterialTheme.typography.bodyLarge,
                    color = TextSecondary,
                    modifier = Modifier.padding(start = 48.dp, top = 14.dp),
                )
            } else {
                viewModel.sources.forEach { source ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(end = 48.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(Modifier.weight(1f)) {
                            FocusableRow(
                                title = viewModel.sourceName(source),
                                subtitle = source.toString(),
                                leading = "📁",
                                onClick = {},
                            )
                        }

                        ActionButton(
                            text = "Remover",
                            onClick = { viewModel.removeSource(source) },
                            primary = false,
                        )
                    }
                }
            }

            SectionHeader("Reprodução")

            Text(
                text = "Player embutido com Media3/ExoPlayer, retomada automática de posição " +
                    "e controles pelo D-pad. Formatos suportados dependem dos decodificadores do " +
                    "aparelho; MKV, MP4, WebM e HLS costumam funcionar bem.",
                style = MaterialTheme.typography.bodyLarge,
                color = TextSecondary,
                modifier = Modifier.padding(horizontal = 48.dp),
            )

            SectionHeader("Sobre")

            Text(
                text = "StreamLite TV 0.1.0",
                style = MaterialTheme.typography.titleMedium,
                color = Primary,
                modifier = Modifier.padding(horizontal = 48.dp),
            )

            Text(
                text = "Cliente de streaming leve para Android TV: biblioteca local, " +
                    "rede DLNA e reprodução embutida. Inspirado no StreamLite para desktop.",
                style = MaterialTheme.typography.bodyLarge,
                color = TextSecondary,
                modifier = Modifier.padding(start = 48.dp, end = 48.dp, top = 4.dp),
            )

            Spacer(Modifier.height(40.dp))
        }
    }
}
