package com.streamlite.tv.data

import android.net.Uri

/** Um vídeo encontrado nas fontes configuradas. */
data class MediaEntry(
    val uri: Uri,
    val title: String,
    val subtitle: String,
    val folder: String,
    val isTv: Boolean,
    val sizeBytes: Long,
    val lastModified: Long,
    val season: Int = 0,
    val episode: Int = 0,
)

/** Pedido de reprodução, com posição inicial (retomada). */
data class PlayRequest(
    val uri: Uri,
    val title: String,
    val key: String,
    val positionMs: Long = 0L,
)
