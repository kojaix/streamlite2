package com.streamlite.tv.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import com.streamlite.tv.data.PlayRequest
import kotlinx.coroutines.delay

@Composable
fun PlayerScreen(
    request: PlayRequest,
    onBack: () -> Unit,
    onSaveProgress: (Long, Long) -> Unit,
    onNext: (() -> Unit)? = null,
) {
    val context = LocalContext.current

    val exoPlayer = remember(request.key) {
        ExoPlayer.Builder(context).build().apply {
            setMediaItem(
                MediaItem.Builder()
                    .setUri(request.uri)
                    .setMediaId(request.key)
                    .build(),
                request.positionMs.coerceAtLeast(0L),
            )
            prepare()
            playWhenReady = true
        }
    }

    DisposableEffect(exoPlayer) {
        val listener = object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                if (playbackState == Player.STATE_ENDED) {
                    val duration = exoPlayer.duration
                    if (duration > 0L) onSaveProgress(duration, duration)
                    onNext?.invoke()
                }
            }
        }

        exoPlayer.addListener(listener)

        onDispose {
            val duration = exoPlayer.duration
            val position = exoPlayer.currentPosition

            if (duration > 0L && position > 0L) {
                onSaveProgress(position, duration)
            }

            exoPlayer.removeListener(listener)
            exoPlayer.release()
        }
    }

    LaunchedEffect(exoPlayer) {
        while (true) {
            delay(5000)

            val duration = exoPlayer.duration
            val position = exoPlayer.currentPosition

            if (duration > 0L && position > 0L) {
                onSaveProgress(position, duration)
            }
        }
    }

    BackHandler { onBack() }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
        AndroidView(
            factory = { ctx ->
                PlayerView(ctx).apply {
                    useController = true
                    controllerShowTimeoutMs = 4200
                    setShowBuffering(PlayerView.SHOW_BUFFERING_WHEN_PLAYING)
                    keepScreenOn = true
                }
            },
            update = { view -> view.player = exoPlayer },
            modifier = Modifier.fillMaxSize(),
        )

        Row(
            modifier = Modifier
                .align(Alignment.TopStart)
                .padding(28.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color(0xAA000000))
                .padding(horizontal = 16.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = request.title,
                style = MaterialTheme.typography.titleMedium,
                color = Color.White,
            )
        }
    }
}
