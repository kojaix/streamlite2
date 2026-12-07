package com.streamlite.tv.data

import android.content.Context
import android.net.wifi.WifiManager
import org.w3c.dom.Document
import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.ByteArrayInputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.SocketTimeoutException
import java.net.URI
import java.net.URL
import javax.xml.parsers.DocumentBuilderFactory

data class DlnaDevice(
    val name: String,
    val udn: String,
    val location: String,
    val controlUrl: String,
)

data class DlnaItem(
    val id: String,
    val title: String,
    val isDir: Boolean,
    val url: String?,
    val duration: String?,
    val size: Long?,
)

/**
 * Cliente DLNA/UPnP mínimo, sem dependências externas: descoberta via SSDP
 * (M-SEARCH) e navegação via SOAP ContentDirectory.
 */
class DlnaClient(private val context: Context) {

    private val contentDirectory = "urn:schemas-upnp-org:service:ContentDirectory:1"

    fun discover(timeoutMs: Long = 4000L): List<DlnaDevice> {
        val locations = discoverLocations(timeoutMs)
        val devices = mutableListOf<DlnaDevice>()

        for (location in locations) {
            val xml = httpGet(location) ?: continue
            val device = parseDevice(location, xml) ?: continue

            if (devices.none { it.controlUrl == device.controlUrl }) {
                devices += device
            }
        }

        return devices.sortedBy { it.name.lowercase() }
    }

    fun browse(controlUrl: String, objectId: String): List<DlnaItem> {
        val body = """
            <?xml version="1.0" encoding="utf-8"?>
            <s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">
              <s:Body>
                <u:Browse xmlns:u="$contentDirectory">
                  <ObjectID>$objectId</ObjectID>
                  <BrowseFlag>BrowseDirectChildren</BrowseFlag>
                  <Filter>*</Filter>
                  <StartingIndex>0</StartingIndex>
                  <RequestedCount>500</RequestedCount>
                  <SortCriteria></SortCriteria>
                </u:Browse>
              </s:Body>
            </s:Envelope>
        """.trimIndent()

        val response = httpPost(controlUrl, body)
            ?: throw IllegalStateException("O servidor DLNA não respondeu.")

        val document = parseXml(response)
            ?: throw IllegalStateException("Resposta DLNA inválida.")

        val result = document.getElementsByTagName("Result").item(0)?.textContent
            ?: return emptyList()

        return parseDidl(result)
    }

    // --- SSDP -------------------------------------------------------------

    private fun discoverLocations(timeoutMs: Long): List<String> {
        val lock = acquireMulticastLock()

        try {
            DatagramSocket().use { socket ->
                socket.soTimeout = 400
                socket.broadcast = true

                val request = buildString {
                    append("M-SEARCH * HTTP/1.1\r\n")
                    append("HOST: 239.255.255.250:1900\r\n")
                    append("MAN: \"ssdp:discover\"\r\n")
                    append("MX: 2\r\n")
                    append("ST: urn:schemas-upnp-org:device:MediaServer:1\r\n")
                    append("\r\n")
                }

                val payload = request.toByteArray(Charsets.US_ASCII)
                val group = InetAddress.getByName("239.255.255.250")

                repeat(2) {
                    runCatching {
                        socket.send(DatagramPacket(payload, payload.size, group, 1900))
                    }
                }

                val deadline = System.currentTimeMillis() + timeoutMs
                val locations = mutableListOf<String>()
                val buffer = ByteArray(4096)

                while (System.currentTimeMillis() < deadline) {
                    val packet = DatagramPacket(buffer, buffer.size)

                    try {
                        socket.receive(packet)
                    } catch (_: SocketTimeoutException) {
                        continue
                    }

                    val text = String(packet.data, 0, packet.length)
                    val location = header(text, "location") ?: continue

                    if (location !in locations) locations += location
                }

                return locations
            }
        } finally {
            runCatching { lock?.release() }
        }
    }

    private fun acquireMulticastLock(): WifiManager.MulticastLock? {
        val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            ?: return null

        return runCatching {
            wifi.createMulticastLock("streamlite-dlna").apply {
                setReferenceCounted(false)
                acquire()
            }
        }.getOrNull()
    }

    private fun header(response: String, name: String): String? {
        for (line in response.lineSequence()) {
            val separator = line.indexOf(':')
            if (separator <= 0) continue

            if (line.substring(0, separator).trim().equals(name, ignoreCase = true)) {
                return line.substring(separator + 1).trim()
            }
        }

        return null
    }

    // --- Descrição do dispositivo ----------------------------------------

    private fun parseDevice(location: String, xml: String): DlnaDevice? {
        val document = parseXml(xml) ?: return null

        val name = textOf(document, "friendlyName") ?: "Servidor DLNA"
        val udn = textOf(document, "UDN") ?: ""

        val services = document.getElementsByTagName("service")

        for (index in 0 until services.length) {
            val service = services.item(index) as? Element ?: continue
            val type = childText(service, "serviceType") ?: continue

            if (!type.contains(contentDirectory) && !type.contains("ContentDirectory")) continue

            val control = childText(service, "controlURL") ?: continue

            return DlnaDevice(
                name = name,
                udn = udn,
                location = location,
                controlUrl = resolve(location, control),
            )
        }

        return null
    }

    private fun resolve(base: String, relative: String): String {
        if (relative.startsWith("http://") || relative.startsWith("https://")) return relative

        return runCatching { URI(base).resolve(relative).toString() }.getOrElse {
            val origin = runCatching {
                val uri = URI(base)
                "${uri.scheme}://${uri.authority}"
            }.getOrDefault("")

            if (relative.startsWith("/")) "$origin$relative" else "$origin/$relative"
        }
    }

    // --- DIDL -------------------------------------------------------------

    private fun parseDidl(xml: String): List<DlnaItem> {
        val document = parseXml(xml) ?: return emptyList()
        val items = mutableListOf<DlnaItem>()

        val containers = document.getElementsByTagName("container")

        for (index in 0 until containers.length) {
            val container = containers.item(index) as? Element ?: continue
            val id = container.getAttribute("id")
            if (id.isBlank()) continue

            items += DlnaItem(
                id = id,
                title = childText(container, "dc:title") ?: childText(container, "title") ?: "Sem título",
                isDir = true,
                url = null,
                duration = null,
                size = null,
            )
        }

        val entries = document.getElementsByTagName("item")

        for (index in 0 until entries.length) {
            val entry = entries.item(index) as? Element ?: continue
            val id = entry.getAttribute("id")
            if (id.isBlank()) continue

            val upnpClass = childText(entry, "upnp:class")
                ?: childText(entry, "class")
                ?: ""

            val resource = bestResource(entry) ?: continue
            val (url, duration, size) = resource

            val isVideo = upnpClass.contains("videoItem") || looksLikeVideo(url)
            if (!isVideo) continue

            items += DlnaItem(
                id = id,
                title = childText(entry, "dc:title") ?: childText(entry, "title") ?: "Sem título",
                isDir = false,
                url = url,
                duration = duration,
                size = size,
            )
        }

        return items
    }

    private fun bestResource(entry: Element): Triple<String, String?, Long?>? {
        val resources = entry.getElementsByTagName("res")
        var fallback: Triple<String, String?, Long?>? = null

        for (index in 0 until resources.length) {
            val resource = resources.item(index) as? Element ?: continue
            val url = resource.textContent.trim()
            if (url.isEmpty()) continue

            val candidate = Triple(
                url,
                resource.getAttribute("duration").ifBlank { null },
                resource.getAttribute("size").toLongOrNull(),
            )

            val protocol = resource.getAttribute("protocolInfo").lowercase()

            if (protocol.contains("video") || looksLikeVideo(url)) return candidate

            if (fallback == null) fallback = candidate
        }

        return fallback
    }

    private fun looksLikeVideo(url: String): Boolean {
        val lower = url.substringBefore('?').lowercase()

        return listOf(
            ".mkv", ".mp4", ".avi", ".mov", ".webm", ".m4v", ".ts",
            ".m2ts", ".mpg", ".mpeg", ".wmv", ".flv", ".3gp", ".ogv",
        ).any { lower.endsWith(it) }
    }

    // --- HTTP / XML -------------------------------------------------------

    private fun httpGet(url: String): String? {
        return runCatching {
            val connection = URL(url).openConnection() as HttpURLConnection
            connection.connectTimeout = 4000
            connection.readTimeout = 6000
            connection.requestMethod = "GET"
            connection.setRequestProperty("User-Agent", "StreamLiteTV/0.1 UPnP/1.0")

            try {
                if (connection.responseCode in 200..299) {
                    connection.inputStream.bufferedReader().use { it.readText() }
                } else {
                    null
                }
            } finally {
                connection.disconnect()
            }
        }.getOrNull()
    }

    private fun httpPost(url: String, body: String): String? {
        return runCatching {
            val connection = URL(url).openConnection() as HttpURLConnection
            connection.connectTimeout = 4000
            connection.readTimeout = 10000
            connection.requestMethod = "POST"
            connection.doOutput = true
            connection.setRequestProperty("Content-Type", "text/xml; charset=\"utf-8\"")
            connection.setRequestProperty("SOAPACTION", "\"$contentDirectory#Browse\"")
            connection.setRequestProperty("User-Agent", "StreamLiteTV/0.1 UPnP/1.0")

            try {
                connection.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }

                val stream = if (connection.responseCode in 200..299) {
                    connection.inputStream
                } else {
                    connection.errorStream
                }

                stream?.bufferedReader()?.use { it.readText() }
            } finally {
                connection.disconnect()
            }
        }.getOrNull()
    }

    private fun parseXml(xml: String): Document? {
        return runCatching {
            val factory = DocumentBuilderFactory.newInstance()
            factory.isNamespaceAware = false

            runCatching {
                factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
            }
            runCatching {
                factory.setFeature("http://xml.org/sax/features/external-general-entities", false)
            }
            runCatching {
                factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false)
            }

            factory.newDocumentBuilder().parse(ByteArrayInputStream(xml.toByteArray(Charsets.UTF_8)))
        }.getOrNull()
    }

    private fun textOf(document: Document, tag: String): String? {
        val nodes = document.getElementsByTagName(tag)
        if (nodes.length == 0) return null

        return nodes.item(0).textContent?.trim()?.ifBlank { null }
    }

    private fun childText(parent: Element, tag: String): String? {
        val children = parent.childNodes

        for (index in 0 until children.length) {
            val node: Node = children.item(index)
            if (node.nodeType != Node.ELEMENT_NODE) continue

            val name = node.nodeName.substringAfter(':')

            if (node.nodeName == tag || name == tag.substringAfter(':')) {
                val text = node.textContent?.trim()
                if (!text.isNullOrBlank()) return text
            }
        }

        return null
    }
}
