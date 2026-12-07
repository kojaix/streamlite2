//! Descoberta e navegação DLNA/UPnP (ContentDirectory), sem dependências externas
//! além de `reqwest` (bloqueante). Roda sempre em uma thread separada.

use std::net::UdpSocket;
use std::time::{Duration, Instant};

const SEARCH_TARGET: &str = "239.255.255.250:1900";
const CONTENT_DIRECTORY: &str = "urn:schemas-upnp-org:service:ContentDirectory:1";

#[derive(Debug, Clone)]
pub struct DlnaDevice {
    pub friendly_name: String,
    pub udn: String,
    pub location: String,
    pub control_url: String,
}

#[derive(Debug, Clone)]
pub struct DlnaItem {
    pub id: String,
    pub title: String,
    pub is_dir: bool,
    pub url: Option<String>,
    pub duration: Option<String>,
    pub size: Option<u64>,
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("StreamLite/0.2.0 UPnP/1.0")
        .build()
        .map_err(|error| format!("Erro ao criar cliente HTTP: {error}"))
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let gt = xml[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = xml[gt..].find(&close)? + gt;

    Some(unescape(xml[gt..end].trim()))
}

fn attr(block: &str, key: &str) -> Option<String> {
    let head = match block.find('>') {
        Some(index) => &block[..index],
        None => block,
    };

    let pattern = format!(" {key}=");
    let index = head.find(&pattern)? + pattern.len();
    let rest = &head[index..];
    let quote = rest.chars().next()?;

    if quote != '"' && quote != '\'' {
        return None;
    }

    let rest = &rest[1..];
    let end = rest.find(quote)?;

    Some(unescape(&rest[..end]))
}

/// Extrai a primeira tag `<res ...>URL</res>` que pareça ser de vídeo.
fn best_res(block: &str) -> Option<(String, Option<String>, Option<u64>)> {
    let mut rest = block;
    let mut fallback: Option<(String, Option<String>, Option<u64>)> = None;

    while let Some(start) = rest.find("<res") {
        let Some(gt) = rest[start..].find('>') else { break };
        let gt = start + gt + 1;

        let Some(end) = rest[gt..].find("</res>") else { break };
        let end = gt + end;

        let opening = &rest[start..gt];
        let text = unescape(rest[gt..end].trim());

        let protocol = attr(opening, "protocolInfo").unwrap_or_default().to_lowercase();
        let duration = attr(opening, "duration");
        let size = attr(opening, "size").and_then(|value| value.parse::<u64>().ok());

        let candidate = (text.clone(), duration.clone(), size);

        if protocol.contains("video") || looks_like_video_url(&text) {
            return Some(candidate);
        }

        fallback.get_or_insert(candidate);

        rest = &rest[end + "</res>".len()..];
    }

    fallback
}

fn looks_like_video_url(url: &str) -> bool {
    let url = url.split('?').next().unwrap_or(url).to_lowercase();

    [".mkv", ".mp4", ".avi", ".mov", ".webm", ".m4v", ".ts", ".m2ts", ".mpg", ".mpeg", ".wmv"]
        .iter()
        .any(|extension| url.ends_with(extension))
}

fn parse_didl(didl: &str) -> Vec<DlnaItem> {
    let mut items = Vec::new();
    let mut rest = didl;

    loop {
        let container = rest.find("<container");
        let item = rest.find("<item");

        let (start, tag) = match (container, item) {
            (Some(a), Some(b)) if a <= b => (a, "container"),
            (Some(_), Some(b)) => (b, "item"),
            (Some(a), None) => (a, "container"),
            (None, Some(b)) => (b, "item"),
            (None, None) => break,
        };

        let close = format!("</{tag}>");
        let Some(end) = rest[start..].find(&close) else { break };
        let end = start + end + close.len();

        let block = &rest[start..end];

        let id = attr(block, "id").unwrap_or_default();
        let title = tag_text(block, "dc:title")
            .or_else(|| tag_text(block, "title"))
            .unwrap_or_else(|| "Sem título".to_string());

        if tag == "container" {
            if !id.is_empty() {
                items.push(DlnaItem {
                    id,
                    title,
                    is_dir: true,
                    url: None,
                    duration: None,
                    size: None,
                });
            }
        } else {
            let res = best_res(block);
            let class = tag_text(block, "upnp:class").unwrap_or_default();
            let is_video = class.contains("videoItem")
                || res
                    .as_ref()
                    .map(|(url, _, _)| looks_like_video_url(url))
                    .unwrap_or(false);

            if is_video {
                if let Some((url, duration, size)) = res {
                    if !id.is_empty() && !url.is_empty() {
                        items.push(DlnaItem {
                            id,
                            title,
                            is_dir: false,
                            url: Some(url),
                            duration,
                            size,
                        });
                    }
                }
            }
        }

        rest = &rest[end..];
    }

    items
}

fn split_origin(url: &str) -> (&str, &str) {
    match url.find("://") {
        Some(scheme_end) => {
            let rest = &url[scheme_end + 3..];

            match rest.find('/') {
                Some(slash) => (&url[..scheme_end + 3 + slash], &rest[slash..]),
                None => (url, ""),
            }
        }
        None => ("", url),
    }
}

fn resolve(base: &str, relative: &str) -> String {
    if relative.starts_with("http://") || relative.starts_with("https://") {
        return relative.to_string();
    }

    if relative.starts_with('/') {
        let (origin, _) = split_origin(base);
        return format!("{origin}{relative}");
    }

    let (origin, path) = split_origin(base);
    let directory = match path.rsplit_once('/') {
        Some((directory, _)) => directory,
        None => "",
    };

    format!("{origin}{directory}/{relative}")
}

fn parse_device(location: &str, xml: &str) -> Option<DlnaDevice> {
    let friendly_name = tag_text(xml, "friendlyName").unwrap_or_else(|| "Servidor DLNA".into());
    let udn = tag_text(xml, "UDN").unwrap_or_default();

    let service_index = xml.find(CONTENT_DIRECTORY)?;

    let block_start = xml[..service_index]
        .rfind("<service>")
        .or_else(|| xml[..service_index].rfind("<service "))
        .unwrap_or(service_index);

    let block_end = service_index + xml[service_index..].find("</service>")?;

    let block = &xml[block_start..block_end];
    let control = tag_text(block, "controlURL")?;
    let control_url = resolve(location, &control);

    Some(DlnaDevice {
        friendly_name,
        udn,
        location: location.to_string(),
        control_url,
    })
}

/// Envia M-SEARCH e monta a lista de servidores de mídia encontrados.
pub fn discover(timeout: Duration) -> Vec<DlnaDevice> {
    let mut locations: Vec<String> = Vec::new();

    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        socket
            .set_read_timeout(Some(Duration::from_millis(350)))
            .ok();
        socket.set_multicast_ttl_v4(4).ok();

        let request = format!(
            "M-SEARCH * HTTP/1.1\r\n\
             HOST: {SEARCH_TARGET}\r\n\
             MAN: \"ssdp:discover\"\r\n\
             MX: 2\r\n\
             ST: urn:schemas-upnp-org:device:MediaServer:1\r\n\r\n"
        );

        // Duas tentativas aumentam a chance de resposta em redes com perda.
        for _ in 0..2 {
            let _ = socket.send_to(request.as_bytes(), SEARCH_TARGET);
        }

        let deadline = Instant::now() + timeout;
        let mut buffer = [0u8; 4096];

        while Instant::now() < deadline {
            match socket.recv_from(&mut buffer) {
                Ok((size, _)) => {
                    let response = String::from_utf8_lossy(&buffer[..size]).to_string();

                    if let Some(location) = header(&response, "location") {
                        if !locations.iter().any(|known| known == &location) {
                            locations.push(location);
                        }
                    }
                }
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(_) => break,
            }
        }
    }

    let Ok(client) = client() else {
        return Vec::new();
    };

    let mut devices: Vec<DlnaDevice> = Vec::new();

    for location in locations {
        let Ok(response) = client.get(&location).send() else {
            continue;
        };

        if !response.status().is_success() {
            continue;
        }

        let Ok(xml) = response.text() else {
            continue;
        };

        if let Some(device) = parse_device(&location, &xml) {
            if !devices
                .iter()
                .any(|known| known.control_url == device.control_url)
            {
                devices.push(device);
            }
        }
    }

    devices.sort_by_cached_key(|device| device.friendly_name.to_lowercase());

    devices
}

fn header(response: &str, name: &str) -> Option<String> {
    for line in response.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };

        if key.trim().eq_ignore_ascii_case(name) {
            return Some(value.trim().to_string());
        }
    }

    None
}

/// Lista o conteúdo de um container (`"0"` costuma ser a raiz).
pub fn browse(control_url: &str, object_id: &str) -> Result<Vec<DlnaItem>, String> {
    let client = client()?;

    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
         <s:Body>\
         <u:Browse xmlns:u=\"{CONTENT_DIRECTORY}\">\
         <ObjectID>{object_id}</ObjectID>\
         <BrowseFlag>BrowseDirectChildren</BrowseFlag>\
         <Filter>*</Filter>\
         <StartingIndex>0</StartingIndex>\
         <RequestedCount>500</RequestedCount>\
         <SortCriteria></SortCriteria>\
         </u:Browse>\
         </s:Body>\
         </s:Envelope>"
    );

    let response = client
        .post(control_url)
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header(
            "SOAPACTION",
            format!("\"{CONTENT_DIRECTORY}#Browse\""),
        )
        .body(body)
        .send()
        .map_err(|error| format!("Erro ao consultar o servidor DLNA: {error}"))?;

    let status = response.status();

    let text = response
        .text()
        .map_err(|error| format!("Erro ao ler a resposta DLNA: {error}"))?;

    if !status.is_success() {
        let detail = tag_text(&text, "errorDescription").unwrap_or_default();
        return Err(format!(
            "O servidor DLNA respondeu {status}{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        ));
    }

    let result = tag_text(&text, "Result").unwrap_or_default();

    Ok(parse_didl(&unescape(&result)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_relative_urls() {
        assert_eq!(
            resolve("http://192.168.0.2:8200/desc.xml", "/ctl/Content"),
            "http://192.168.0.2:8200/ctl/Content"
        );
        assert_eq!(
            resolve("http://192.168.0.2:8200/desc.xml", "ctl/Content"),
            "http://192.168.0.2:8200/ctl/Content"
        );
        assert_eq!(
            resolve("http://host:1/x/y.xml", "http://other/z"),
            "http://other/z"
        );
    }

    #[test]
    fn parses_didl_containers_and_videos() {
        let didl = r#"<DIDL-Lite xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/">
<container id="1" parentID="0" childCount="2"><dc:title>Filmes &amp; Séries</dc:title><upnp:class>object.container.storageFolder</upnp:class></container>
<item id="2" parentID="1"><dc:title>Meu Filme</dc:title><upnp:class>object.item.videoItem.movie</upnp:class><res protocolInfo="http-get:*:video/x-matroska:*" duration="01:30:00.000" size="12345">http://host/video.mkv</res></item>
<item id="3" parentID="1"><dc:title>Foto</dc:title><upnp:class>object.item.imageItem.photo</upnp:class><res protocolInfo="http-get:*:image/jpeg:*">http://host/foto.jpg</res></item>
</DIDL-Lite>"#;

        let items = parse_didl(didl);

        assert_eq!(items.len(), 2);
        assert!(items[0].is_dir);
        assert_eq!(items[0].title, "Filmes & Séries");
        assert!(!items[1].is_dir);
        assert_eq!(items[1].title, "Meu Filme");
        assert_eq!(items[1].url.as_deref(), Some("http://host/video.mkv"));
        assert_eq!(items[1].duration.as_deref(), Some("01:30:00.000"));
        assert_eq!(items[1].size, Some(12345));
    }

    #[test]
    fn parses_device_description() {
        let xml = r#"<root><device><friendlyName>Sala</friendlyName><UDN>uuid:abc</UDN>
<serviceList><service><serviceType>urn:schemas-upnp-org:service:ContentDirectory:1</serviceType>
<controlURL>/upnp/control/content</controlURL></service></serviceList></device></root>"#;

        let device = parse_device("http://10.0.0.5:8200/rootDesc.xml", xml).unwrap();

        assert_eq!(device.friendly_name, "Sala");
        assert_eq!(device.control_url, "http://10.0.0.5:8200/upnp/control/content");
    }
}
