package com.streamlite.tv.data

import android.app.Application
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class TvViewModel(application: Application) : AndroidViewModel(application) {

    private val repository = LibraryRepository(application)
    private val resumeStore = ResumeStore(application)
    private val dlnaClient = DlnaClient(application)

    var items by mutableStateOf<List<MediaEntry>>(emptyList())
        private set

    var sources by mutableStateOf<List<Uri>>(emptyList())
        private set

    var resume by mutableStateOf<Map<String, ResumeStore.Progress>>(emptyMap())
        private set

    var scanning by mutableStateOf(false)
        private set

    var message by mutableStateOf<String?>(null)
        private set

    // --- DLNA ---

    var dlnaDevices by mutableStateOf<List<DlnaDevice>>(emptyList())
        private set

    var dlnaDiscovering by mutableStateOf(false)
        private set

    var dlnaServer by mutableStateOf<DlnaDevice?>(null)
        private set

    var dlnaStack by mutableStateOf<List<Pair<String, String>>>(emptyList())
        private set

    var dlnaItems by mutableStateOf<List<DlnaItem>>(emptyList())
        private set

    var dlnaBrowsing by mutableStateOf(false)
        private set

    var dlnaError by mutableStateOf<String?>(null)
        private set

    init {
        sources = repository.sources()
        resume = resumeStore.all()
        scan()
    }

    fun sourceName(uri: Uri): String = repository.sourceName(uri)

    fun addSource(uri: Uri) {
        repository.addSource(uri)
        sources = repository.sources()
        message = "Pasta adicionada. Escaneando…"
        scan()
    }

    fun removeSource(uri: Uri) {
        repository.removeSource(uri)
        sources = repository.sources()
        scan()
    }

    fun scan() {
        if (scanning) return

        scanning = true

        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { repository.scan() }
            }

            scanning = false

            result
                .onSuccess { entries ->
                    items = entries
                    resume = resumeStore.all()
                    message = if (entries.isEmpty()) {
                        "Nenhum vídeo encontrado nas fontes."
                    } else {
                        "${entries.size} vídeo(s) na biblioteca."
                    }
                }
                .onFailure { error ->
                    message = "Falha ao escanear: ${error.message ?: "erro desconhecido"}"
                }
        }
    }

    fun refreshResume() {
        resume = resumeStore.all()
    }

    fun saveProgress(key: String, positionMs: Long, durationMs: Long) {
        resumeStore.save(key, positionMs, durationMs)
        refreshResume()
    }

    fun clearProgress(key: String) {
        resumeStore.clear(key)
        refreshResume()
    }

    fun progressFor(key: String): ResumeStore.Progress? = resume[key]

    fun continueWatching(): List<MediaEntry> {
        val inProgress = items
            .filter { entry ->
                val progress = resume[entry.uri.toString()] ?: return@filter false
                val duration = progress.durationMs
                progress.positionMs > 15_000L &&
                    (duration <= 0L || progress.positionMs < duration - 30_000L)
            }
            .sortedByDescending { resume[it.uri.toString()]?.updatedAt ?: 0L }

        return inProgress + upNext().filter { next -> inProgress.none { it.uri == next.uri } }
    }

    private fun isFinished(entry: MediaEntry): Boolean {
        val progress = resume[entry.uri.toString()] ?: return false
        return progress.durationMs > 0L && progress.positionMs >= progress.durationMs - 30_000L
    }

    private fun isEpisode(entry: MediaEntry) = entry.isTv && entry.season > 0 && entry.episode > 0

    /** Próximo episódio (por temporada/episódio) da mesma série, se existir. */
    fun nextEpisode(key: String): MediaEntry? {
        val current = items.firstOrNull { it.uri.toString() == key } ?: return null
        if (!isEpisode(current)) return null

        return items
            .filter { isEpisode(it) && it.title.equals(current.title, ignoreCase = true) }
            .filter { (it.season to it.episode).isAfter(current.season to current.episode) }
            .minWithOrNull(compareBy<MediaEntry>({ it.season }, { it.episode }))
    }

    private fun Pair<Int, Int>.isAfter(other: Pair<Int, Int>) =
        first > other.first || (first == other.first && second > other.second)

    /** Séries cujo último episódio assistido terminou e o seguinte ainda não foi iniciado. */
    fun upNext(): List<MediaEntry> {
        return items
            .filter { isEpisode(it) && isFinished(it) }
            .groupBy { it.title.lowercase() }
            .mapNotNull { (_, episodes) ->
                val last = episodes.maxWithOrNull(compareBy<MediaEntry>({ it.season }, { it.episode }))
                    ?: return@mapNotNull null
                nextEpisode(last.uri.toString())?.takeIf { resume[it.uri.toString()] == null }
            }
    }

    fun dismissMessage() {
        message = null
    }

    // --- DLNA ---

    fun discoverDlna() {
        if (dlnaDiscovering) return

        dlnaDiscovering = true
        dlnaError = null

        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { dlnaClient.discover() }
            }

            dlnaDiscovering = false

            result
                .onSuccess { devices ->
                    dlnaDevices = devices
                    if (devices.isEmpty()) {
                        dlnaError = "Nenhum servidor DLNA encontrado. Verifique se ele está na mesma rede."
                    }
                }
                .onFailure { error ->
                    dlnaError = error.message ?: "Falha na descoberta DLNA."
                }
        }
    }

    fun openDlnaServer(device: DlnaDevice) {
        dlnaServer = device
        dlnaStack = emptyList()
        browseDlna(device.controlUrl, "0")
    }

    fun enterDlnaFolder(item: DlnaItem) {
        val server = dlnaServer ?: return
        dlnaStack = dlnaStack + (item.id to item.title)
        browseDlna(server.controlUrl, item.id)
    }

    fun dlnaUp() {
        val server = dlnaServer ?: return
        val stack = dlnaStack.dropLast(1)
        dlnaStack = stack
        browseDlna(server.controlUrl, stack.lastOrNull()?.first ?: "0")
    }

    fun closeDlnaServer() {
        dlnaServer = null
        dlnaStack = emptyList()
        dlnaItems = emptyList()
        dlnaError = null
    }

    fun browseDlna(controlUrl: String, objectId: String) {
        if (dlnaBrowsing) return

        dlnaBrowsing = true
        dlnaError = null

        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { dlnaClient.browse(controlUrl, objectId) }
            }

            dlnaBrowsing = false

            result
                .onSuccess { dlnaItems = it }
                .onFailure { dlnaError = it.message ?: "Falha ao navegar no DLNA." }
        }
    }

    fun clearDlnaError() {
        dlnaError = null
    }
}
