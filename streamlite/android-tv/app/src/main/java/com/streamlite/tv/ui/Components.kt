package com.streamlite.tv.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.streamlite.tv.data.LibraryRepository
import com.streamlite.tv.ui.theme.Primary
import com.streamlite.tv.ui.theme.SurfaceDark
import com.streamlite.tv.ui.theme.SurfaceLight
import com.streamlite.tv.ui.theme.TextPrimary
import com.streamlite.tv.ui.theme.TextSecondary
import kotlinx.coroutines.delay
import kotlin.math.abs

/** Arte gerada a partir do título (enquanto não há capas do TMDB). */
fun posterBrush(seed: String): Brush {
    val palette = listOf(
        listOf(Color(0xFF2C3E6B), Color(0xFF6C4AB6)),
        listOf(Color(0xFF1F4E4A), Color(0xFF3F8C7A)),
        listOf(Color(0xFF5A2C4E), Color(0xFFB05A86)),
        listOf(Color(0xFF4A3A1C), Color(0xFFB08A3E)),
        listOf(Color(0xFF23303F), Color(0xFF4F7296)),
        listOf(Color(0xFF3B2340), Color(0xFF7A4A6E)),
    )

    val colors = palette[abs(seed.hashCode()) % palette.size]
    return Brush.linearGradient(colors)
}

@Composable
fun RequestInitialFocus(focusRequester: FocusRequester, key: Any? = Unit) {
    LaunchedEffect(key) {
        delay(150)
        runCatching { focusRequester.requestFocus() }
    }
}

@Composable
fun TopBar(
    onBack: (() -> Unit)? = null,
    trailing: @Composable RowScope.() -> Unit = {},
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 44.dp, end = 44.dp, top = 20.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (onBack != null) {
            ActionButton(text = "‹  Voltar", primary = false, onClick = onBack)
            Spacer(Modifier.width(20.dp))
        }

        Text("Stream", style = MaterialTheme.typography.titleLarge, color = TextPrimary)
        Text("Lite", style = MaterialTheme.typography.titleLarge, color = Primary)
        Text(
            "  TV",
            style = MaterialTheme.typography.labelLarge,
            color = TextSecondary,
            modifier = Modifier.padding(top = 2.dp),
        )

        Spacer(Modifier.weight(1f))

        trailing()
    }
}

@Composable
fun SectionHeader(title: String) {
    Text(
        text = title,
        style = MaterialTheme.typography.titleLarge,
        color = TextPrimary,
        modifier = Modifier.padding(start = 48.dp, top = 22.dp, bottom = 8.dp),
    )
}

@Composable
fun FocusableCard(
    title: String,
    subtitle: String,
    seed: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    progress: Float? = null,
    badge: String? = null,
    width: Int = 184,
    height: Int = 264,
) {
    var focused by remember { mutableStateOf(false) }
    val scale by animateFloatAsState(if (focused) 1.07f else 1f, label = "cardScale")
    val shape = RoundedCornerShape(12.dp)
    val safeProgress = progress?.coerceIn(0f, 1f)

    Column(
        modifier = modifier
            .padding(horizontal = 8.dp, vertical = 10.dp)
            .width(width.dp)
            .scale(scale)
            .onFocusChanged { focused = it.isFocused }
            .clip(shape)
            .background(SurfaceDark, shape)
            .border(
                width = if (focused) 3.dp else 1.dp,
                color = if (focused) Primary else Color(0x22FFFFFF),
                shape = shape,
            )
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(height.dp)
                .background(posterBrush(seed)),
        ) {
            if (badge != null) {
                Text(
                    text = badge,
                    style = MaterialTheme.typography.labelLarge,
                    color = Color.White,
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .padding(10.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(Color(0xAA000000))
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                )
            }

            Column(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .background(
                        Brush.verticalGradient(
                            listOf(Color.Transparent, Color(0xE6000000)),
                        ),
                    )
                    .padding(12.dp),
            ) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    color = Color.White,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )

                if (subtitle.isNotBlank()) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodyMedium,
                        color = Color(0xFFC9CCD8),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            if (safeProgress != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomStart)
                        .fillMaxWidth()
                        .height(4.dp)
                        .background(Color(0x55FFFFFF)),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(safeProgress)
                            .height(4.dp)
                            .background(Primary),
                    )
                }
            }
        }
    }
}

@Composable
fun ActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    primary: Boolean = true,
) {
    var focused by remember { mutableStateOf(false) }
    val scale by animateFloatAsState(if (focused) 1.06f else 1f, label = "buttonScale")
    val shape = RoundedCornerShape(50)

    val background = when {
        primary && focused -> Color.White
        primary -> Primary
        focused -> SurfaceLight
        else -> Color(0x22FFFFFF)
    }

    val textColor = when {
        primary && focused -> Color(0xFF1A1030)
        primary -> Color.White
        else -> TextPrimary
    }

    Box(
        modifier = modifier
            .padding(horizontal = 6.dp, vertical = 6.dp)
            .scale(scale)
            .onFocusChanged { focused = it.isFocused }
            .clip(shape)
            .background(background, shape)
            .border(if (focused) 2.dp else 0.dp, Color.White, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 24.dp, vertical = 11.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelLarge,
            color = textColor,
            maxLines = 1,
        )
    }
}

@Composable
fun FocusableRow(
    title: String,
    subtitle: String,
    onClick: () -> Unit,
    leading: String? = null,
    modifier: Modifier = Modifier,
) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(10.dp)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 48.dp, vertical = 5.dp)
            .onFocusChanged { focused = it.isFocused }
            .clip(shape)
            .background(if (focused) SurfaceLight else SurfaceDark, shape)
            .border(if (focused) 2.dp else 0.dp, Primary, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            Text(
                text = leading,
                style = MaterialTheme.typography.titleMedium,
                color = Primary,
                modifier = Modifier.padding(end = 14.dp),
            )
        }

        Column(Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                color = TextPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )

            if (subtitle.isNotBlank()) {
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = TextSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
fun EmptyState(
    title: String,
    message: String,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    focusRequester: FocusRequester? = null,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 48.dp, vertical = 60.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(
            modifier = Modifier
                .width(84.dp)
                .height(84.dp)
                .clip(RoundedCornerShape(20.dp))
                .background(SurfaceDark),
            contentAlignment = Alignment.Center,
        ) {
            Text("▶", style = MaterialTheme.typography.headlineMedium, color = Primary)
        }

        Text(title, style = MaterialTheme.typography.headlineMedium, color = TextPrimary)
        Text(message, style = MaterialTheme.typography.bodyLarge, color = TextSecondary)

        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(6.dp))
            ActionButton(
                text = actionLabel,
                onClick = onAction,
                modifier = if (focusRequester != null) {
                    Modifier.focusRequester(focusRequester)
                } else {
                    Modifier
                },
            )
        }
    }
}

fun formatClock(milliseconds: Long): String {
    val totalSeconds = (milliseconds / 1000).coerceAtLeast(0)
    val hours = totalSeconds / 3600
    val minutes = (totalSeconds % 3600) / 60
    val seconds = totalSeconds % 60

    return if (hours > 0) {
        "%d:%02d:%02d".format(hours, minutes, seconds)
    } else {
        "%d:%02d".format(minutes, seconds)
    }
}

fun progressOf(entry: com.streamlite.tv.data.MediaEntry, resume: Map<String, com.streamlite.tv.data.ResumeStore.Progress>): Float? {
    val progress = resume[entry.uri.toString()] ?: return null
    if (progress.durationMs <= 0L) return null

    return (progress.positionMs.toFloat() / progress.durationMs.toFloat()).coerceIn(0f, 1f)
}

fun sizeLabel(bytes: Long): String = LibraryRepository.formatBytes(bytes)
