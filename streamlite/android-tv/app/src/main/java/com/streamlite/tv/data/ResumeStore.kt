package com.streamlite.tv.data

import android.content.Context

/** Guarda em que ponto cada vídeo foi interrompido. */
class ResumeStore(context: Context) {

    private val prefs = context.getSharedPreferences("streamlite_tv_resume", Context.MODE_PRIVATE)

    data class Progress(
        val positionMs: Long,
        val durationMs: Long,
        val updatedAt: Long,
    )

    fun get(key: String): Progress? {
        if (!prefs.contains("at_$key")) return null

        return Progress(
            positionMs = prefs.getLong("pos_$key", 0L),
            durationMs = prefs.getLong("dur_$key", 0L),
            updatedAt = prefs.getLong("at_$key", 0L),
        )
    }

    fun all(): Map<String, Progress> {
        val result = mutableMapOf<String, Progress>()

        for ((prefKey, value) in prefs.all) {
            if (!prefKey.startsWith("at_") || value !is Long) continue

            val uri = prefKey.removePrefix("at_")
            result[uri] = get(uri) ?: continue
        }

        return result
    }

    fun save(key: String, positionMs: Long, durationMs: Long) {
        prefs.edit()
            .putLong("pos_$key", positionMs.coerceAtLeast(0L))
            .putLong("dur_$key", durationMs.coerceAtLeast(0L))
            .putLong("at_$key", System.currentTimeMillis())
            .apply()
    }

    fun clear(key: String) {
        prefs.edit()
            .remove("pos_$key")
            .remove("dur_$key")
            .remove("at_$key")
            .apply()
    }
}
