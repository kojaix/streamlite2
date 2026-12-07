package com.streamlite.tv.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.documentfile.provider.DocumentFile

/**
 * Biblioteca baseada em pastas escolhidas pelo usuário (Storage Access Framework),
 * o que funciona com armazenamento interno, pendrives/HDs USB e pastas locais.
 */
class LibraryRepository(private val context: Context) {

    private val prefs = context.getSharedPreferences("streamlite_tv", Context.MODE_PRIVATE)

    fun sources(): List<Uri> =
        prefs.getStringSet(KEY_SOURCES, emptySet())
            ?.mapNotNull { value -> runCatching { Uri.parse(value) }.getOrNull() }
            ?.sortedBy { it.toString() }
            .orEmpty()

    fun sourceName(uri: Uri): String {
        val fromDocument = runCatching { DocumentFile.fromTreeUri(context, uri)?.name }.getOrNull()
        return fromDocument ?: uri.lastPathSegment ?: uri.toString()
    }

    fun addSource(uri: Uri) {
        val current = prefs.getStringSet(KEY_SOURCES, emptySet())?.toMutableSet() ?: mutableSetOf()
        current.add(uri.toString())
        prefs.edit().putStringSet(KEY_SOURCES, current).apply()
    }

    fun removeSource(uri: Uri) {
        val current = prefs.getStringSet(KEY_SOURCES, emptySet())?.toMutableSet() ?: return
        current.remove(uri.toString())
        prefs.edit().putStringSet(KEY_SOURCES, current).apply()

        runCatching {
            context.contentResolver.releasePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        }
    }

    fun scan(): List<MediaEntry> {
        val found = mutableListOf<MediaEntry>()

        for (source in sources()) {
            val root = runCatching { DocumentFile.fromTreeUri(context, source) }.getOrNull() ?: continue
            walk(root, root.name ?: "Biblioteca", found, 0)
        }

        return found
            .distinctBy { it.uri.toString() }
            .sortedByDescending { it.lastModified }
    }

    private fun walk(
        directory: DocumentFile,
        folder: String,
        out: MutableList<MediaEntry>,
        depth: Int,
    ) {
        if (depth > 12) return

        val children = runCatching { directory.listFiles() }.getOrNull() ?: return

        for (child in children) {
            val name = child.name ?: continue
            if (name.startsWith(".")) continue

            val lower = name.lowercase()

            if (child.isDirectory) {
                if (lower == "sample" || lower == "samples" || lower == "trailers" || lower == "extras") continue
                walk(child, name, out, depth + 1)
            } else if (isVideo(name) && !isIgnored(lower)) {
                out += buildEntry(child, name, folder)
            }
        }
    }

    private fun buildEntry(file: DocumentFile, name: String, folder: String): MediaEntry {
        val cleaned = cleanTitle(name)

        return MediaEntry(
            uri = file.uri,
            title = cleaned.title,
            subtitle = cleaned.subtitle,
            folder = folder,
            isTv = cleaned.isTv,
            sizeBytes = runCatching { file.length() }.getOrDefault(0L),
            lastModified = runCatching { file.lastModified() }.getOrDefault(0L),
            season = cleaned.season,
            episode = cleaned.episode,
        )
    }

    data class CleanTitle(
        val title: String,
        val subtitle: String,
        val isTv: Boolean,
        val season: Int = 0,
        val episode: Int = 0,
    )

    companion object {
        private const val KEY_SOURCES = "sources"

        private val VIDEO_EXTENSIONS = setOf(
            "mkv", "mp4", "avi", "mov", "webm", "m4v", "ts", "m2ts", "mpg", "mpeg",
            "wmv", "flv", "3gp", "ogv", "divx", "vob", "mts",
        )

        private val JUNK_TAGS = listOf(
            "1080p", "720p", "2160p", "480p", "4k", "uhd", "bluray", "blu-ray", "brrip",
            "web-dl", "webrip", "web", "hdrip", "dvdrip", "hdtv", "remux", "x264", "x265",
            "h264", "h265", "hevc", "avc", "aac", "ac3", "dts", "ddp", "atmos", "dublado",
            "legendado", "dual", "5.1", "7.1", "hdr", "10bit", "proper", "repack", "extended",
        )

        private val EPISODE = Regex("(?i)\\bS(\\d{1,2})[ ._-]?E(\\d{1,3})\\b")
        private val YEAR = Regex("\\b(19\\d{2}|20\\d{2})\\b")

        fun isVideo(name: String): Boolean {
            val extension = name.substringAfterLast('.', "").lowercase()
            return extension in VIDEO_EXTENSIONS
        }

        fun isIgnored(lowerName: String): Boolean =
            lowerName.contains("sample") || lowerName.contains("trailer")

        fun cleanTitle(fileName: String): CleanTitle {
            var base = fileName.substringBeforeLast('.', fileName)
            base = base.replace(Regex("[._]+"), " ")
            base = base.replace("[", " ").replace("]", " ").replace("(", " ").replace(")", " ")
            base = base.replace(Regex("\\s+"), " ").trim()

            var isTv = false
            var subtitle = ""
            var season = 0
            var episode = 0

            EPISODE.find(base)?.let { match ->
                isTv = true
                season = match.groupValues[1].toIntOrNull() ?: 1
                episode = match.groupValues[2].toIntOrNull() ?: 1
                subtitle = "Temporada $season • Episódio $episode"
                base = base.replace(match.value, " ").trim()
            }

            YEAR.find(base)?.let { match ->
                if (subtitle.isEmpty()) subtitle = match.value
                base = base.replace(match.value, " ").trim()
            }

            for (tag in JUNK_TAGS) {
                base = base.replace(Regex("(?i)\\b${Regex.escape(tag)}\\b"), " ")
            }

            base = base.replace(Regex("\\s+"), " ").trim(' ', '-', '–', '|')

            if (base.isBlank()) base = fileName.substringBeforeLast('.')

            return CleanTitle(base.trim(), subtitle, isTv, season, episode)
        }

        fun formatBytes(bytes: Long): String {
            if (bytes <= 0L) return ""
            val units = arrayOf("B", "KB", "MB", "GB", "TB")
            var value = bytes.toDouble()
            var unit = 0

            while (value >= 1024.0 && unit < units.lastIndex) {
                value /= 1024.0
                unit++
            }

            return if (unit == 0) "$bytes B" else "%.1f %s".format(value, units[unit])
        }
    }
}
