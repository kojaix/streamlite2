package com.streamlite.tv.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.streamlite.tv.data.TvViewModel
import com.streamlite.tv.ui.theme.Primary
import com.streamlite.tv.ui.theme.TextSecondary

@Composable
fun NetworkScreen(
    viewModel: TvViewModel,
    onBack: () -> Unit,
    onPlayUrl: (String, String) -> Unit,
) {
    val server = viewModel.dlnaServer
    val devicesFocus = remember { FocusRequester() }
    val itemsFocus = remember { FocusRequester() }

    LaunchedEffect(Unit) {
        if (viewModel.dlnaDevices.isEmpty() && !viewModel.dlnaDiscovering) {
            viewModel.discoverDlna()
        }
    }

    BackHandler(enabled = server != null) {
        if (viewModel.dlnaStack.isNotEmpty()) {
            viewModel.dlnaUp()
        } else {
            viewModel.closeDlnaServer()
        }
    }

    Column(Modifier.fillMaxSize()) {
        TopBar(
            onBack = onBack,
            trailing = {
                if (server == null) {
                    ActionButton(
                        text = if (viewModel.dlnaDiscovering) "Procurando…" else "Procurar",
                        onClick = { viewModel.discoverDlna() },
                        primary = false,
                    )
                } else {
                    ActionButton(
                        text = "Acima",
                        onClick = {
                            if (viewModel.dlnaStack.isNotEmpty()) {
                                viewModel.dlnaUp()
                            } else {
                                viewModel.closeDlnaServer()
                            }
                        },
                        primary = false,
                    )
                    ActionButton(
                        text = "Servidores",
                        onClick = { viewModel.closeDlnaServer() },
                        primary = false,
                    )
                }
            },
        )

        if (server == null) {
            DeviceList(viewModel, devicesFocus)
        } else {
            Browser(
                viewModel = viewModel,
                serverName = server.name,
                focusRequester = itemsFocus,
                onPlayUrl = onPlayUrl,
            )
        }
    }
}

@Composable
private fun DeviceList(viewModel: TvViewModel, focusRequester: FocusRequester) {
    RequestInitialFocus(focusRequester, key = viewModel.dlnaDevices)

    when {
        viewModel.dlnaDiscovering -> Loading("Procurando servidores DLNA na rede…")

        viewModel.dlnaDevices.isEmpty() -> EmptyState(
            title = "Nenhum servidor encontrado",
            message = viewModel.dlnaError
                ?: "Verifique se o servidor DLNA está ligado e na mesma rede Wi-Fi.",
            actionLabel = "Procurar novamente",
            onAction = { viewModel.discoverDlna() },
            focusRequester = focusRequester,
        )

        else -> Column(
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState()),
        ) {
            Text(
                text = "Servidores DLNA",
                style = MaterialTheme.typography.headlineMedium,
                color = Primary,
                modifier = Modifier.padding(start = 48.dp, top = 18.dp, bottom = 10.dp),
            )

            viewModel.dlnaDevices.forEachIndexed { index, device ->
                FocusableRow(
                    title = device.name,
                    subtitle = device.location,
                    leading = "📺",
                    onClick = { viewModel.openDlnaServer(device) },
                    modifier = if (index == 0) {
                        Modifier.focusRequester(focusRequester)
                    } else {
                        Modifier
                    },
                )
            }

            Spacer(Modifier.padding(bottom = 28.dp))
        }
    }
}

@Composable
private fun Browser(
    viewModel: TvViewModel,
    serverName: String,
    focusRequester: FocusRequester,
    onPlayUrl: (String, String) -> Unit,
) {
    val path = (listOf(serverName) + viewModel.dlnaStack.map { it.second })
        .joinToString("   ›   ")

    Text(
        text = path,
        style = MaterialTheme.typography.titleMedium,
        color = TextSecondary,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = Modifier.padding(start = 48.dp, end = 48.dp, top = 14.dp, bottom = 6.dp),
    )

    when {
        viewModel.dlnaBrowsing -> Loading("Carregando…")

        viewModel.dlnaError != null -> EmptyState(
            title = "Não foi possível abrir",
            message = viewModel.dlnaError ?: "",
            actionLabel = "Tentar novamente",
            onAction = {
                val control = viewModel.dlnaServer?.controlUrl
                if (control != null) {
                    val objectId = viewModel.dlnaStack.lastOrNull()?.first ?: "0"
                    viewModel.clearDlnaError()
                    viewModel.browseDlna(control, objectId)
                }
            },
            focusRequester = focusRequester,
        )

        viewModel.dlnaItems.isEmpty() -> EmptyState(
            title = "Pasta vazia",
            message = "Nenhum vídeo ou pasta nesta parte do servidor.",
        )

        else -> {
            RequestInitialFocus(focusRequester, key = viewModel.dlnaItems)

            Column(
                Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
            ) {
                viewModel.dlnaItems.forEachIndexed { index, item ->
                    val subtitle = if (item.isDir) {
                        "Pasta"
                    } else {
                        listOfNotNull(
                            item.duration,
                            item.size?.let { sizeLabel(it) }?.ifBlank { null },
                        ).joinToString("   •   ")
                    }

                    FocusableRow(
                        title = item.title,
                        subtitle = subtitle,
                        leading = if (item.isDir) "📁" else "▶",
                        onClick = {
                            if (item.isDir) {
                                viewModel.enterDlnaFolder(item)
                            } else {
                                item.url?.let { onPlayUrl(it, item.title) }
                            }
                        },
                        modifier = if (index == 0) {
                            Modifier.focusRequester(focusRequester)
                        } else {
                            Modifier
                        },
                    )
                }

                Spacer(Modifier.padding(bottom = 28.dp))
            }
        }
    }
}

@Composable
private fun Loading(message: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 48.dp, vertical = 40.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircularProgressIndicator(
            color = Primary,
            strokeWidth = 4.dp,
            modifier = Modifier.size(26.dp),
        )

        Spacer(Modifier.width(18.dp))

        Text(
            text = message,
            style = MaterialTheme.typography.bodyLarge,
            color = TextSecondary,
        )
    }
}
