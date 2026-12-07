mod dlna;
mod image_loader;
mod scanner;
mod smb;
mod sources;
mod tmdb;
mod tmdb_images;
mod tmdb_worker;

use eframe::egui;
use std::path::{Path, PathBuf};

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Movies,
    Series,
    Anime,
    Favorites,
    Recent,
    Organize,
    Settings,
    Network,
    Details,
}

#[derive(PartialEq, Clone, Copy)]
enum NetworkTab {
    Dlna,
    Smb,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct MediaDetails {
    title: String,
    subtitle: String,
    image_path: String,
    /// Caminho real do arquivo de vídeo (vazio para itens de demonstração).
    #[serde(default)]
    path: String,
    /// Indica se os metadados devem ser buscados como série no TMDB.
    #[serde(default)]
    is_tv: bool,
}

fn favorites_file() -> Option<PathBuf> {
    let mut path = dirs::data_local_dir()?;
    path.push("streamlite");

    std::fs::create_dir_all(&path).ok()?;

    path.push("favorites.json");

    Some(path)
}

fn load_favorites() -> Vec<MediaDetails> {
    let Some(path) = favorites_file() else {
        return Vec::new();
    };

    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };

    serde_json::from_str(&content).unwrap_or_default()
}

fn save_favorites(favorites: &[MediaDetails]) -> Result<(), String> {
    let path = favorites_file().ok_or("Não foi possível acessar a pasta de dados do StreamLite")?;

    let content = serde_json::to_string_pretty(favorites).map_err(|e| e.to_string())?;

    std::fs::write(path, content).map_err(|e| e.to_string())
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct HistoryEntry {
    title: String,
    subtitle: String,
    image_path: String,
    path: String,
    #[serde(default)]
    is_tv: bool,
    #[serde(default)]
    last_played: u64,
}

fn history_file() -> Option<PathBuf> {
    let mut path = dirs::data_local_dir()?;
    path.push("streamlite");

    std::fs::create_dir_all(&path).ok()?;

    path.push("history.json");

    Some(path)
}

fn load_history() -> Vec<HistoryEntry> {
    let Some(path) = history_file() else {
        return Vec::new();
    };

    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };

    serde_json::from_str(&content).unwrap_or_default()
}

fn save_history(history: &[HistoryEntry]) -> Result<(), String> {
    let path = history_file().ok_or("Não foi possível acessar a pasta de dados do StreamLite")?;

    let content = serde_json::to_string_pretty(history).map_err(|e| e.to_string())?;

    std::fs::write(path, content).map_err(|e| e.to_string())
}

/// Conexão SMB lembrada entre sessões. A senha nunca é persistida.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct SmbConfig {
    #[serde(default)]
    server: String,
    #[serde(default)]
    share: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    domain: String,
}

fn smb_config_file() -> Option<PathBuf> {
    let mut path = dirs::config_dir()?;
    path.push("streamlite");

    std::fs::create_dir_all(&path).ok()?;

    path.push("smb.json");

    Some(path)
}

fn load_smb_config() -> SmbConfig {
    let Some(path) = smb_config_file() else {
        return SmbConfig::default();
    };

    let Ok(content) = std::fs::read_to_string(path) else {
        return SmbConfig::default();
    };

    serde_json::from_str(&content).unwrap_or_default()
}

fn save_smb_config(config: &SmbConfig) {
    let Some(path) = smb_config_file() else {
        return;
    };

    if let Ok(content) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, content);
    }
}

fn command_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths)
                .any(|dir| dir.join(name).is_file())
        })
        .unwrap_or(false)
}

/// Tenta abrir o vídeo (arquivo local ou URL de rede) em um player disponível.
fn play_media(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("Este item não possui um arquivo associado.".to_string());
    }

    let is_stream = path.starts_with("http://")
        || path.starts_with("https://")
        || path.starts_with("rtsp://")
        || path.starts_with("rtp://")
        || path.starts_with("udp://");

    if !is_stream && !Path::new(path).exists() {
        return Err(format!("Arquivo não encontrado: {path}"));
    }

    for player in ["mpv", "vlc", "haruna", "celluloid", "totem", "ffplay"] {
        if command_exists(player) {
            return std::process::Command::new(player)
                .arg(path)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Não foi possível abrir {player}: {e}"));
        }
    }

    if command_exists("xdg-open") {
        return std::process::Command::new("xdg-open")
            .arg(path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Não foi possível abrir o vídeo: {e}"));
    }

    Err("Nenhum player de vídeo encontrado. Instale o mpv, o vlc ou use o ffplay.".to_string())
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

    let mut value = bytes as f64;
    let mut unit = 0;

    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn save_screenshot(path: &Path, shot: &egui::ColorImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).ok();
        }
    }

    let mut bytes = Vec::with_capacity(shot.size[0] * shot.size[1] * 4);

    for pixel in &shot.pixels {
        bytes.extend_from_slice(&pixel.to_array());
    }

    let buffer = image::RgbaImage::from_raw(shot.size[0] as u32, shot.size[1] as u32, bytes)
        .ok_or_else(|| "Não foi possível montar a imagem da captura.".to_string())?;

    // Se o arquivo não tiver extensão (ou tiver uma desconhecida), salva como PNG.
    let format = path
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(image::ImageFormat::from_extension)
        .unwrap_or(image::ImageFormat::Png);

    buffer
        .save_with_format(path, format)
        .map_err(|e| e.to_string())
}

/// Trabalho de captura de tela (`--screenshot`).
struct ScreenshotJob {
    path: PathBuf,
    frames: u64,
    drawn: u64,
    requested: bool,
}

#[derive(clap::Parser, Debug, Clone)]
#[command(name = "StreamLite", version, about = "Cliente de streaming leve e moderno")]
struct Cli {
    /// Salva uma captura de tela em PNG e encerra o aplicativo.
    #[arg(long, value_name = "ARQUIVO")]
    screenshot: Option<PathBuf>,

    /// Quantos quadros devem ser desenhados antes da captura.
    #[arg(long, default_value_t = 120)]
    frames: u64,

    /// Tela inicial (uso interno/automação): home, movies, series, anime,
    /// favorites, recent, settings, organize, network, details.
    #[arg(long, hide = true, default_value = "home")]
    page: String,

    /// Aba da tela de rede: dlna ou smb.
    #[arg(long, hide = true, default_value = "dlna")]
    network_tab: String,
}

fn page_from_name(name: &str) -> Page {
    match name.to_lowercase().as_str() {
        "movies" | "filmes" => Page::Movies,
        "series" | "séries" => Page::Series,
        "anime" | "animes" => Page::Anime,
        "favorites" | "favoritos" => Page::Favorites,
        "recent" | "recentes" => Page::Recent,
        "settings" | "configuracoes" => Page::Settings,
        "organize" | "organizar" => Page::Organize,
        "network" | "rede" => Page::Network,
        _ => Page::Home,
    }
}

fn network_tab_from_name(name: &str) -> NetworkTab {
    if name.eq_ignore_ascii_case("smb") || name.eq_ignore_ascii_case("samba") {
        NetworkTab::Smb
    } else {
        NetworkTab::Dlna
    }
}

struct StreamLiteApp {
    page: Page,
    search: String,
    images: image_loader::ImageCache,
    favorites: Vec<MediaDetails>,
    history: Vec<HistoryEntry>,
    sources: Vec<sources::MediaSource>,
    media_files: Vec<scanner::MediaFile>,
    folder_categories: Vec<scanner::FolderCategory>,
    scan_error: Option<String>,
    new_source_name: String,
    new_source_path: String,
    new_source_network: bool,
    source_error: Option<String>,
    favorite_error: Option<String>,
    status_message: Option<String>,
    selected_media: Option<MediaDetails>,
    previous_page: Page,
    tmdb_receiver: Option<std::sync::mpsc::Receiver<Result<tmdb_worker::LoadedMovie, String>>>,
    tmdb_loading: bool,
    tmdb_result: Option<tmdb_worker::LoadedMovie>,
    tmdb_error: Option<String>,
    screenshot: Option<ScreenshotJob>,

    // --- Rede: DLNA ---
    network_tab: NetworkTab,
    dlna_devices: Vec<dlna::DlnaDevice>,
    dlna_discovering: bool,
    dlna_discover_rx: Option<std::sync::mpsc::Receiver<Vec<dlna::DlnaDevice>>>,
    dlna_server: Option<dlna::DlnaDevice>,
    dlna_items: Vec<dlna::DlnaItem>,
    dlna_stack: Vec<(String, String)>,
    dlna_browsing: bool,
    dlna_browse_rx: Option<std::sync::mpsc::Receiver<Result<Vec<dlna::DlnaItem>, String>>>,
    dlna_error: Option<String>,
    dlna_auto_started: bool,

    // --- Rede: SMB ---
    smb_server: String,
    smb_share: String,
    smb_user: String,
    smb_password: String,
    smb_domain: String,
    smb_connected: bool,
    smb_entries: Vec<smb::SmbEntry>,
    smb_stack: Vec<String>,
    smb_loading: bool,
    smb_rx: Option<std::sync::mpsc::Receiver<Result<Vec<smb::SmbEntry>, String>>>,
    smb_error: Option<String>,
    smb_downloading: Option<String>,
    smb_play_rx: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
}

impl StreamLiteApp {
    fn new(_cc: &eframe::CreationContext<'_>, cli: &Cli) -> Self {
        let initial_page = page_from_name(&cli.page);
        let saved_smb = load_smb_config();

        let mut app = Self {
            page: initial_page,
            search: String::new(),
            images: image_loader::ImageCache::default(),
            favorites: load_favorites(),
            history: load_history(),
            sources: sources::load_sources(),
            media_files: scanner::load_library(),
            folder_categories: scanner::load_folder_categories(),
            scan_error: None,
            new_source_name: String::new(),
            new_source_path: String::new(),
            new_source_network: false,
            source_error: None,
            favorite_error: None,
            status_message: None,
            selected_media: None,
            previous_page: Page::Home,
            tmdb_receiver: None,
            tmdb_loading: false,
            tmdb_result: None,
            tmdb_error: None,
            screenshot: cli.screenshot.as_ref().map(|path| ScreenshotJob {
                path: path.clone(),
                frames: cli.frames.max(1),
                drawn: 0,
                requested: false,
            }),

            network_tab: network_tab_from_name(&cli.network_tab),
            dlna_devices: Vec::new(),
            dlna_discovering: false,
            dlna_discover_rx: None,
            dlna_server: None,
            dlna_items: Vec::new(),
            dlna_stack: Vec::new(),
            dlna_browsing: false,
            dlna_browse_rx: None,
            dlna_error: None,
            dlna_auto_started: false,

            smb_server: saved_smb.server,
            smb_share: saved_smb.share,
            smb_user: saved_smb.user,
            smb_password: String::new(),
            smb_domain: saved_smb.domain,
            smb_connected: false,
            smb_entries: Vec::new(),
            smb_stack: Vec::new(),
            smb_loading: false,
            smb_rx: None,
            smb_error: None,
            smb_downloading: None,
            smb_play_rx: None,
        };

        // Primeira execução com fontes configuradas: monta a biblioteca
        // automaticamente, sem exigir um clique em "Atualizar".
        if app.media_files.is_empty() && app.sources.iter().any(|source| source.enabled) {
            app.scan_library();
        }

        app
    }

    fn page_title(&self) -> &'static str {
        match self.page {
            Page::Home => "Início",
            Page::Movies => "Filmes",
            Page::Series => "Séries",
            Page::Anime => "Animes",
            Page::Favorites => "Favoritos",
            Page::Recent => "Recentes",
            Page::Settings => "Configurações",
            Page::Network => "Rede",
            Page::Details => "Detalhes",
            Page::Organize => "Organizar biblioteca",
        }
    }

    fn navigation_item(ui: &mut egui::Ui, label: &str, page: Page, current: &mut Page) {
        let selected = *current == page;

        let button = egui::Button::new(egui::RichText::new(label).size(14.0).color(if selected {
            egui::Color32::WHITE
        } else {
            egui::Color32::from_rgb(160, 160, 175)
        }))
        .fill(if selected {
            egui::Color32::from_rgb(65, 42, 120)
        } else {
            egui::Color32::TRANSPARENT
        })
        .rounding(8.0);

        if ui.add_sized([ui.available_width(), 38.0], button).clicked() {
            *current = page;
        }
    }

    fn section_title(ui: &mut egui::Ui, title: &str) {
        ui.add_space(22.0);
        ui.label(egui::RichText::new(title).size(19.0).strong());
        ui.add_space(12.0);
    }

    fn kind_label(media: &scanner::MediaFile, folders: &[scanner::FolderCategory]) -> &'static str {
        match scanner::effective_type(media, folders) {
            scanner::DetectedType::Movie => "Filme",
            scanner::DetectedType::Series => "Série",
            scanner::DetectedType::Anime => "Anime",
            scanner::DetectedType::Unclassified => "Vídeo",
        }
    }

    fn media_is_tv(media: &scanner::MediaFile, folders: &[scanner::FolderCategory]) -> bool {
        !matches!(
            scanner::effective_type(media, folders),
            scanner::DetectedType::Movie | scanner::DetectedType::Unclassified
        )
    }

    fn media_subtitle(&self, media: &scanner::MediaFile) -> String {
        let kind = Self::kind_label(media, &self.folder_categories);

        let parent = media
            .path
            .parent()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or("");

        if parent.is_empty() {
            kind.to_string()
        } else {
            format!("{kind} • {parent}")
        }
    }

    fn modified_at(media: &scanner::MediaFile) -> std::time::SystemTime {
        std::fs::metadata(&media.path)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
    }

    fn recent_items(&self, limit: usize) -> Vec<scanner::MediaFile> {
        let mut items = self.media_files.clone();

        items.sort_by(|a, b| Self::modified_at(b).cmp(&Self::modified_at(a)));
        items.truncate(limit);

        items
    }

    fn start_tmdb(&mut self, title: String, is_tv: bool) {
        self.tmdb_receiver = Some(tmdb_worker::search_movie(title, is_tv));
        self.tmdb_loading = true;
        self.tmdb_result = None;
        self.tmdb_error = None;
    }

    fn open_details(
        &mut self,
        title: String,
        subtitle: String,
        image_path: String,
        path: String,
        is_tv: bool,
    ) {
        if self.page != Page::Details {
            self.previous_page = self.page;
        }

        self.selected_media = Some(MediaDetails {
            title: title.clone(),
            subtitle,
            image_path,
            path,
            is_tv,
        });

        self.start_tmdb(title, is_tv);

        self.page = Page::Details;
    }

    fn set_status(&mut self, message: impl Into<String>) {
        self.status_message = Some(message.into());
    }

    /// Registra a reprodução para alimentar "Continue assistindo".
    fn record_history(&mut self, item: &MediaDetails) {
        let key = if item.path.is_empty() {
            item.title.clone()
        } else {
            item.path.clone()
        };

        self.history.retain(|entry| {
            let entry_key = if entry.path.is_empty() {
                entry.title.clone()
            } else {
                entry.path.clone()
            };

            entry_key != key
        });

        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);

        self.history.insert(
            0,
            HistoryEntry {
                title: item.title.clone(),
                subtitle: item.subtitle.clone(),
                image_path: item.image_path.clone(),
                path: item.path.clone(),
                is_tv: item.is_tv,
                last_played: stamp,
            },
        );

        self.history.truncate(30);

        if let Err(error) = save_history(&self.history) {
            self.set_status(format!("Não foi possível salvar o histórico: {error}"));
        }
    }

    fn favorite_matches(favorite: &MediaDetails, path: &str, title: &str) -> bool {
        if path.is_empty() {
            favorite.path.is_empty() && favorite.title == title
        } else {
            favorite.path == path
        }
    }

    fn placeholder_color(title: &str) -> egui::Color32 {
        let hash = title
            .bytes()
            .fold(2166136261u32, |acc, byte| acc.wrapping_mul(16777619) ^ byte as u32);

        let hue = (hash % 360) as f32;

        // Conversão HSL -> RGB (saturação baixa, brilho médio).
        let c = 0.35;
        let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
        let (r, g, b) = match (hue as u32) / 60 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        let lift = 0.12;

        egui::Color32::from_rgb(
            ((r + lift) * 255.0) as u8,
            ((g + lift) * 255.0) as u8,
            ((b + lift) * 255.0) as u8,
        )
    }

    /// Cartão de mídia com pôster (ou placeholder), hover e clique.
    #[allow(clippy::too_many_arguments)]
    fn media_card(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        subtitle: &str,
        image: Option<&str>,
        path: Option<&str>,
        is_tv: bool,
        width: f32,
    ) {
        let mut clicked = false;

        ui.vertical(|ui| {
            ui.set_width(width);

            let height = width * 1.32;
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());

            let texture = image.and_then(|key| {
                if image_loader::embedded_bytes(key).is_some() {
                    self.images.load_embedded(ui.ctx(), key).cloned()
                } else if key.is_empty() {
                    None
                } else {
                    self.images.load(ui.ctx(), key).cloned()
                }
            });

            if let Some(texture) = texture {
                ui.painter().image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                // Placeholder gerado: cor derivada do título + inicial + play.
                ui.painter()
                    .rect_filled(rect, 10.0, Self::placeholder_color(title));

                ui.painter().rect_filled(
                    egui::Rect::from_min_max(
                        rect.left_top(),
                        egui::pos2(rect.right(), rect.center().y),
                    ),
                    10.0,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                );

                let initial = title
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".to_string());

                ui.painter().text(
                    rect.center() - egui::vec2(0.0, height * 0.10),
                    egui::Align2::CENTER_CENTER,
                    initial,
                    egui::FontId::proportional(width * 0.42),
                    egui::Color32::from_rgb(238, 230, 255),
                );

                let circle = rect.center() + egui::vec2(0.0, height * 0.28);

                ui.painter().circle_filled(
                    circle,
                    width * 0.11,
                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, 90),
                );

                ui.painter().text(
                    circle,
                    egui::Align2::CENTER_CENTER,
                    "▶",
                    egui::FontId::proportional(width * 0.10),
                    egui::Color32::WHITE,
                );
            }

            let hover = ui.ctx().animate_value_with_time(
                egui::Id::new(("poster_hover", title)),
                if response.hovered() { 1.0 } else { 0.0 },
                0.16,
            );

            if hover > 0.01 {
                ui.painter().rect_stroke(
                    rect.expand(1.0),
                    10.0,
                    egui::Stroke::new(
                        1.5 + hover,
                        egui::Color32::from_rgba_unmultiplied(160, 115, 255, (hover * 255.0) as u8),
                    ),
                );
            }

            clicked = response.clicked();

            ui.add_space(7.0);
            ui.label(egui::RichText::new(title).strong().size(13.0));
            ui.label(
                egui::RichText::new(subtitle)
                    .size(11.0)
                    .color(egui::Color32::GRAY),
            );
        });

        if clicked {
            self.open_details(
                title.to_string(),
                subtitle.to_string(),
                image.unwrap_or("").to_string(),
                path.unwrap_or("").to_string(),
                is_tv,
            );
        }
    }

    fn home_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("SEU UNIVERSO DE ENTRETENIMENTO")
                .size(11.0)
                .color(egui::Color32::from_rgb(160, 130, 230)),
        );

        ui.add_space(12.0);

        let featured = self.recent_items(1).into_iter().next();

        let banner_title = featured
            .as_ref()
            .map(|media| media.title.clone())
            .unwrap_or_else(|| "Horizontes Distantes".to_string());

        let banner_subtitle = featured
            .as_ref()
            .map(|media| self.media_subtitle(media))
            .unwrap_or_else(|| "Uma jornada além dos limites conhecidos.".to_string());

        let banner_path = featured
            .as_ref()
            .map(|media| media.path.to_string_lossy().to_string())
            .unwrap_or_default();

        let banner_is_tv = featured
            .as_ref()
            .map(|media| Self::media_is_tv(media, &self.folder_categories))
            .unwrap_or(false);

        let banner_width = ui.available_width();
        let banner_height = 235.0;

        let texture = self.images.load_embedded(ui.ctx(), "banner").cloned();

        let mut play_clicked = false;
        let mut info_clicked = false;

        if let Some(texture) = texture {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(banner_width, banner_height),
                egui::Sense::hover(),
            );

            // Recorta a imagem proporcionalmente para preencher o banner.
            let source_aspect = 800.0 / 360.0;
            let target_aspect = banner_width / banner_height;

            let uv = if source_aspect > target_aspect {
                let visible_width = target_aspect / source_aspect;
                let margin = (1.0 - visible_width) / 2.0;

                egui::Rect::from_min_max(egui::pos2(margin, 0.0), egui::pos2(1.0 - margin, 1.0))
            } else {
                let visible_height = source_aspect / target_aspect;
                let margin = (1.0 - visible_height) / 2.0;

                egui::Rect::from_min_max(egui::pos2(0.0, margin), egui::pos2(1.0, 1.0 - margin))
            };

            ui.painter()
                .image(texture.id(), rect, uv, egui::Color32::WHITE);

            // Gradiente escuro gradual para melhorar a leitura dos textos.
            let gradient_width = banner_width * 0.78;
            let strips = 32;

            for i in 0..strips {
                let start = i as f32 / strips as f32;
                let end = (i + 1) as f32 / strips as f32;
                let alpha = (190.0 * (1.0 - end).powf(1.35)) as u8;

                let strip = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + gradient_width * start, rect.top()),
                    egui::pos2(rect.left() + gradient_width * end, rect.bottom()),
                );

                ui.painter().rect_filled(
                    strip,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(8, 8, 15, alpha),
                );
            }

            let bottom = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.bottom() - 35.0),
                rect.right_bottom(),
            );

            ui.painter().rect_filled(
                bottom,
                0.0,
                egui::Color32::from_rgba_unmultiplied(8, 8, 15, 45),
            );

            ui.allocate_ui_at_rect(rect, |ui| {
                ui.set_clip_rect(rect);
                ui.vertical(|ui| {
                    ui.add_space(27.0);

                    ui.label(
                        egui::RichText::new("DESTAQUE")
                            .size(11.0)
                            .strong()
                            .color(egui::Color32::from_rgb(190, 150, 255)),
                    );

                    ui.add_space(9.0);

                    ui.label(
                        egui::RichText::new(&banner_title)
                            .size(27.0)
                            .strong()
                            .color(egui::Color32::WHITE),
                    );

                    ui.add_space(7.0);

                    ui.label(
                        egui::RichText::new(&banner_subtitle)
                            .size(13.0)
                            .color(egui::Color32::from_rgb(225, 225, 235)),
                    );

                    ui.add_space(18.0);

                    ui.horizontal(|ui| {
                        let play = egui::Button::new(
                            egui::RichText::new("▶  Assistir agora").color(egui::Color32::WHITE),
                        )
                        .fill(egui::Color32::from_rgb(112, 65, 220))
                        .rounding(8.0);

                        play_clicked = ui.add(play).clicked();

                        let info = egui::Button::new(
                            egui::RichText::new("ⓘ  Mais informações").color(egui::Color32::WHITE),
                        )
                        .fill(egui::Color32::from_rgba_unmultiplied(35, 35, 48, 220))
                        .rounding(8.0);

                        info_clicked = ui.add(info).clicked();
                    });
                });
            });
        } else {
            ui.label("Não foi possível carregar o banner.");
        }

        if play_clicked {
            if banner_path.is_empty() {
                self.set_status("Destaque de demonstração: adicione uma fonte para assistir.");
            } else {
                match play_media(&banner_path) {
                    Ok(()) => {
                        self.record_history(&MediaDetails {
                            title: banner_title.clone(),
                            subtitle: banner_subtitle.clone(),
                            image_path: String::new(),
                            path: banner_path.clone(),
                            is_tv: banner_is_tv,
                        });
                        self.set_status(format!("Abrindo {banner_title}…"));
                    }
                    Err(error) => self.set_status(error),
                }
            }
        }

        if info_clicked {
            self.open_details(
                banner_title.clone(),
                banner_subtitle.clone(),
                String::new(),
                banner_path.clone(),
                banner_is_tv,
            );
        }

        ui.add_space(8.0);

        // Histórico
        let history_width = ui.available_width();
        Self::section_title(ui, "Continue assistindo");

        if self.history.is_empty() {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(29, 29, 40))
                .rounding(10.0)
                .inner_margin(egui::Margin::same(16.0))
                .show(ui, |ui| {
                    ui.set_min_width((history_width - 32.0).max(0.0));
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("◷")
                                .size(23.0)
                                .color(egui::Color32::from_rgb(145, 110, 230)),
                        );

                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("Seu histórico aparecerá aqui")
                                    .strong()
                                    .size(13.0),
                            );

                            ui.label(
                                egui::RichText::new(
                                    "Quando você começar a assistir, poderá continuar de onde parou.",
                                )
                                .size(11.0)
                                .color(egui::Color32::GRAY),
                            );
                        });
                    });
                });
        } else {
            let entries = self.history.clone();

            egui::ScrollArea::horizontal()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for entry in entries {
                            self.media_card(
                                ui,
                                &entry.title,
                                &entry.subtitle,
                                Some(entry.image_path.as_str()),
                                Some(entry.path.as_str()),
                                entry.is_tv,
                                155.0,
                            );
                            ui.add_space(12.0);
                        }
                    });
                });
        }

        // Conteúdos recentes
        Self::section_title(ui, "Adicionados recentemente");

        let recent = self.recent_items(12);

        if recent.is_empty() {
            ui.label(
                egui::RichText::new(
                    "Nenhum vídeo na biblioteca ainda. Adicione uma fonte em Configurações.",
                )
                .size(12.0)
                .color(egui::Color32::GRAY),
            );

            ui.add_space(10.0);

            ui.label(
                egui::RichText::new("Exemplos de demonstração")
                    .size(12.0)
                    .color(egui::Color32::from_rgb(160, 130, 230)),
            );

            ui.add_space(8.0);

            egui::ScrollArea::horizontal()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (title, subtitle, key) in Self::featured_items() {
                            self.media_card(
                                ui,
                                title,
                                subtitle,
                                Some(key),
                                None,
                                false,
                                155.0,
                            );
                            ui.add_space(12.0);
                        }
                    });
                });
        } else {
            let items: Vec<_> = recent
                .iter()
                .map(|media| {
                    (
                        media.title.clone(),
                        self.media_subtitle(media),
                        media.path.to_string_lossy().to_string(),
                        Self::media_is_tv(media, &self.folder_categories),
                    )
                })
                .collect();

            egui::ScrollArea::horizontal()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (title, subtitle, path, is_tv) in items {
                            self.media_card(
                                ui,
                                &title,
                                &subtitle,
                                None,
                                Some(path.as_str()),
                                is_tv,
                                155.0,
                            );
                            ui.add_space(12.0);
                        }
                    });
                });
        }

        ui.add_space(10.0);
    }

    fn featured_items() -> Vec<(&'static str, &'static str, &'static str)> {
        vec![
            (
                "Interestelar",
                "2014 • Ficção científica",
                "poster_mundos_paralelos",
            ),
            (
                "A Floresta Encantada",
                "2023 • Aventura",
                "poster_floresta_encantada",
            ),
            (
                "O Último Segredo",
                "2024 • Suspense",
                "poster_ultimo_segredo",
            ),
            (
                "Almas Guerreiras",
                "2023 • Animes",
                "poster_almas_guerreiras",
            ),
            ("Robô Amigo", "2024 • Animação", "poster_robo_amigo"),
        ]
    }

    fn scan_library(&mut self) {
        match scanner::refresh_sources(&self.sources) {
            Ok(media) => {
                self.media_files = media;
                self.scan_error = None;
                self.set_status(format!(
                    "Biblioteca atualizada: {} vídeo(s).",
                    self.media_files.len()
                ));
            }
            Err(error) => {
                self.scan_error = Some(error.clone());
                self.set_status(error);
            }
        }
    }

    fn matches_search(&self, media: &scanner::MediaFile) -> bool {
        let query = self.search.trim().to_lowercase();

        query.is_empty() || media.title.to_lowercase().contains(&query)
    }

    fn search_results_page(&mut self, ui: &mut egui::Ui) {
        let query = self.search.trim().to_string();

        ui.label(
            egui::RichText::new(format!("Resultados para “{query}”"))
                .size(16.0)
                .strong(),
        );

        let results: Vec<_> = self
            .media_files
            .iter()
            .filter(|media| self.matches_search(media))
            .cloned()
            .collect();

        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(format!("{} vídeo(s) encontrado(s)", results.len()))
                .size(12.0)
                .color(egui::Color32::GRAY),
        );
        ui.add_space(14.0);

        if results.is_empty() {
            ui.label("Nenhum vídeo corresponde à busca.");
            return;
        }

        let items: Vec<_> = results
            .iter()
            .map(|media| {
                (
                    media.title.clone(),
                    self.media_subtitle(media),
                    media.path.to_string_lossy().to_string(),
                    Self::media_is_tv(media, &self.folder_categories),
                )
            })
            .collect();

        ui.horizontal_wrapped(|ui| {
            for (title, subtitle, path, is_tv) in items {
                self.media_card(ui, &title, &subtitle, None, Some(path.as_str()), is_tv, 155.0);
            }
        });
    }

    fn library_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Seus conteúdos organizados em um só lugar.")
                .color(egui::Color32::GRAY),
        );

        ui.horizontal(|ui| {
            Self::section_title(ui, "Biblioteca");

            if ui.button("↻ Atualizar biblioteca").clicked() {
                self.scan_library();
            }
        });

        let current_page = self.page;

        let filtered: Vec<_> = self
            .media_files
            .iter()
            .filter(|media| {
                self.matches_search(media)
                    && match current_page {
                        Page::Movies => {
                            scanner::effective_type(media, &self.folder_categories)
                                == scanner::DetectedType::Movie
                        }
                        Page::Series => {
                            scanner::effective_type(media, &self.folder_categories)
                                == scanner::DetectedType::Series
                        }
                        Page::Anime => {
                            scanner::effective_type(media, &self.folder_categories)
                                == scanner::DetectedType::Anime
                        }
                        _ => true,
                    }
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            ui.add_space(20.0);
            ui.label("Nenhum vídeo encontrado nesta categoria.");
            ui.label(
                egui::RichText::new("Adicione uma fonte ou atualize a biblioteca.")
                    .color(egui::Color32::GRAY),
            );
        } else {
            ui.label(format!("{} vídeos encontrados", filtered.len()));
            ui.add_space(10.0);

            let items: Vec<_> = filtered
                .iter()
                .map(|media| {
                    (
                        media.title.clone(),
                        self.media_subtitle(media),
                        media.path.to_string_lossy().to_string(),
                        Self::media_is_tv(media, &self.folder_categories),
                    )
                })
                .collect();

            ui.horizontal_wrapped(|ui| {
                for (title, subtitle, path, is_tv) in items {
                    self.media_card(ui, &title, &subtitle, None, Some(path.as_str()), is_tv, 155.0);
                }
            });
        }

        if let Some(error) = self.scan_error.clone() {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
    }

    fn recent_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Os vídeos adicionados ou modificados mais recentemente.")
                .color(egui::Color32::GRAY),
        );

        Self::section_title(ui, "Recentes");

        let items = self.recent_items(40);

        if items.is_empty() {
            ui.label("Nenhum vídeo encontrado na biblioteca.");
            return;
        }

        let cards: Vec<_> = items
            .iter()
            .map(|media| {
                (
                    media.title.clone(),
                    self.media_subtitle(media),
                    media.path.to_string_lossy().to_string(),
                    Self::media_is_tv(media, &self.folder_categories),
                )
            })
            .collect();

        ui.horizontal_wrapped(|ui| {
            for (title, subtitle, path, is_tv) in cards {
                self.media_card(ui, &title, &subtitle, None, Some(path.as_str()), is_tv, 155.0);
            }
        });
    }

    fn favorites_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Seus filmes e conteúdos favoritos.").color(egui::Color32::GRAY),
        );

        Self::section_title(ui, "Minha coleção");

        if self.favorites.is_empty() {
            ui.add_space(20.0);

            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("♡")
                        .size(48.0)
                        .color(egui::Color32::from_rgb(160, 115, 255)),
                );

                ui.label(
                    egui::RichText::new("Sua coleção está vazia")
                        .size(18.0)
                        .strong(),
                );

                ui.label(
                    egui::RichText::new("Adicione filmes aos favoritos pela página de detalhes.")
                        .color(egui::Color32::GRAY),
                );
            });

            return;
        }

        let favorites = self.favorites.clone();

        ui.horizontal_wrapped(|ui| {
            for favorite in &favorites {
                self.media_card(
                    ui,
                    &favorite.title,
                    &favorite.subtitle,
                    Some(favorite.image_path.as_str()),
                    Some(favorite.path.as_str()),
                    favorite.is_tv,
                    155.0,
                );
            }
        });
    }

    fn details_page(&mut self, ui: &mut egui::Ui) {
        if ui.button("← Voltar").clicked() {
            self.page = self.previous_page;
        }

        ui.add_space(20.0);

        let Some(media) = self.selected_media.clone() else {
            ui.label("Nenhuma mídia selecionada.");
            return;
        };

        if self.tmdb_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Buscando informações no TMDB...");
            });
        }

        if let Some(error) = &self.tmdb_error {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                format!("Não foi possível carregar os detalhes: {error}"),
            );
        }

        let movie = self.tmdb_result.clone();

        let (display_title, poster_path) = match &movie {
            Some(movie) => {
                let poster_path = movie
                    .poster_path
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string())
                    .unwrap_or_else(|| media.image_path.clone());

                (movie.details.title.clone(), poster_path)
            }
            None => (media.title.clone(), media.image_path.clone()),
        };

        if let Some(movie) = &movie {
            // Banner cinematográfico do TMDB
            if let Some(backdrop_path) = &movie.backdrop_path {
                let path = backdrop_path.to_string_lossy().to_string();
                let backdrop_texture = self.images.load(ui.ctx(), &path).cloned();

                if let Some(texture) = backdrop_texture {
                    let width = ui.available_width().min(1100.0);
                    let height = width * 9.0 / 16.0;

                    ui.image((texture.id(), egui::vec2(width, height)));
                    ui.add_space(20.0);
                }
            }
        }

        let poster_texture = if poster_path.is_empty() {
            None
        } else {
            if image_loader::embedded_bytes(&poster_path).is_some() {
                self.images.load_embedded(ui.ctx(), &poster_path).cloned()
            } else {
                self.images.load(ui.ctx(), &poster_path).cloned()
            }
        };

        ui.horizontal_top(|ui| {
            if let Some(texture) = poster_texture {
                ui.image((texture.id(), egui::vec2(230.0, 345.0)));
            }

            ui.vertical(|ui| {
                ui.heading(egui::RichText::new(&display_title).size(27.0).strong());

                if let Some(movie) = &movie {
                    let details = &movie.details;

                    if let Some(date) = &details.release_date {
                        let year = date.split('-').next().unwrap_or(date);
                        ui.label(format!("Ano: {year}"));
                    }

                    if let Some(runtime) = details.runtime {
                        if media.is_tv {
                            ui.label(format!("Duração por episódio: {runtime} minutos"));
                        } else {
                            ui.label(format!("Duração: {runtime} minutos"));
                        }
                    }

                    if let Some(rating) = details.vote_average {
                        ui.label(format!("Nota TMDB: {rating:.1}/10"));
                    }

                    if !details.genres.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(details.genres.join(" • "))
                                .color(egui::Color32::from_rgb(170, 145, 230)),
                        );
                    }

                    ui.add_space(18.0);
                    ui.heading("Sinopse");

                    ui.label(
                        details
                            .overview
                            .as_deref()
                            .filter(|text| !text.is_empty())
                            .unwrap_or("Sinopse não disponível."),
                    );

                    ui.add_space(18.0);
                    ui.heading("Elenco");

                    if details.cast.is_empty() {
                        ui.label("Informações de elenco indisponíveis.");
                    } else {
                        ui.label(details.cast.join(" • "));
                    }
                } else {
                    ui.label(&media.subtitle);
                }

                if !media.path.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(&media.path)
                            .size(10.0)
                            .color(egui::Color32::GRAY),
                    );
                }

                ui.add_space(18.0);

                ui.horizontal(|ui| {
                    let play = egui::Button::new(
                        egui::RichText::new("▶  Reproduzir").color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(112, 65, 220))
                    .rounding(8.0);

                    if ui.add(play).clicked() {
                        if media.path.is_empty() {
                            self.set_status(
                                "Item de demonstração: adicione uma fonte para reproduzir.",
                            );
                        } else {
                            match play_media(&media.path) {
                                Ok(()) => {
                                    self.record_history(&MediaDetails {
                                        title: display_title.clone(),
                                        subtitle: media.subtitle.clone(),
                                        image_path: poster_path.clone(),
                                        path: media.path.clone(),
                                        is_tv: media.is_tv,
                                    });
                                    self.set_status(format!("Abrindo {display_title}…"));
                                }
                                Err(error) => self.set_status(error),
                            }
                        }
                    }

                    let is_favorite = self
                        .favorites
                        .iter()
                        .any(|favorite| Self::favorite_matches(favorite, &media.path, &display_title));

                    let button_text = if is_favorite {
                        "♥ Remover dos favoritos"
                    } else {
                        "♡ Adicionar aos favoritos"
                    };

                    if ui.button(button_text).clicked() {
                        if is_favorite {
                            self.favorites.retain(|favorite| {
                                !Self::favorite_matches(favorite, &media.path, &display_title)
                            });
                        } else {
                            let year = movie
                                .as_ref()
                                .and_then(|movie| movie.details.release_date.as_deref())
                                .and_then(|date| date.split('-').next())
                                .unwrap_or("");

                            let subtitle = if year.is_empty() {
                                media.subtitle.clone()
                            } else {
                                year.to_string()
                            };

                            self.favorites.push(MediaDetails {
                                title: display_title.clone(),
                                subtitle,
                                image_path: poster_path.clone(),
                                path: media.path.clone(),
                                is_tv: media.is_tv,
                            });
                        }

                        self.favorite_error = save_favorites(&self.favorites).err();
                    }
                });

                if let Some(error) = &self.favorite_error {
                    ui.colored_label(
                        egui::Color32::LIGHT_RED,
                        format!("Erro ao salvar favoritos: {error}"),
                    );
                }
            });
        });

        ui.add_space(18.0);
    }

    fn start_dlna_discovery(&mut self) {
        if self.dlna_discovering {
            return;
        }

        self.dlna_discovering = true;
        self.dlna_error = None;
        self.dlna_devices.clear();

        let (sender, receiver) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let devices = dlna::discover(std::time::Duration::from_secs(4));
            let _ = sender.send(devices);
        });

        self.dlna_discover_rx = Some(receiver);
    }

    fn start_dlna_browse(&mut self, object_id: String) {
        let Some(server) = self.dlna_server.clone() else {
            return;
        };

        self.dlna_browsing = true;
        self.dlna_error = None;

        let (sender, receiver) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let result = dlna::browse(&server.control_url, &object_id);
            let _ = sender.send(result);
        });

        self.dlna_browse_rx = Some(receiver);
    }

    fn open_dlna_server(&mut self, server: dlna::DlnaDevice) {
        self.dlna_server = Some(server);
        self.dlna_stack.clear();
        self.dlna_items.clear();
        self.start_dlna_browse("0".to_string());
    }

    fn enter_dlna(&mut self, item: dlna::DlnaItem) {
        self.dlna_stack.push((item.id.clone(), item.title.clone()));
        self.dlna_items.clear();
        self.start_dlna_browse(item.id);
    }

    fn dlna_back(&mut self) {
        self.dlna_stack.pop();

        let object_id = self
            .dlna_stack
            .last()
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| "0".to_string());

        self.dlna_items.clear();
        self.start_dlna_browse(object_id);
    }

    fn play_dlna(&mut self, item: dlna::DlnaItem) {
        let Some(url) = item.url.clone() else {
            return;
        };

        match play_media(&url) {
            Ok(()) => {
                self.record_history(&MediaDetails {
                    title: item.title.clone(),
                    subtitle: "DLNA".to_string(),
                    image_path: String::new(),
                    path: url,
                    is_tv: false,
                });
                self.set_status(format!("Abrindo {} (DLNA)…", item.title));
            }
            Err(error) => self.set_status(error),
        }
    }

    fn smb_credentials(&self) -> smb::SmbCredentials {
        smb::SmbCredentials {
            server: self.smb_server.trim().to_string(),
            share: self.smb_share.trim().to_string(),
            user: self.smb_user.trim().to_string(),
            password: self.smb_password.clone(),
            domain: self.smb_domain.trim().to_string(),
        }
    }

    fn smb_current_path(&self) -> String {
        self.smb_stack.join("/")
    }

    fn start_smb_list(&mut self, path: String) {
        let credentials = self.smb_credentials();

        if credentials.server.is_empty() || credentials.share.is_empty() {
            self.smb_error = Some("Informe o servidor e o compartilhamento SMB.".to_string());
            return;
        }

        self.smb_loading = true;
        self.smb_error = None;

        let (sender, receiver) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let result = smb::list(&credentials, &path);
            let _ = sender.send(result);
        });

        self.smb_rx = Some(receiver);
    }

    fn connect_smb(&mut self) {
        self.smb_connected = true;
        self.smb_stack.clear();
        self.smb_entries.clear();
        self.smb_error = None;

        save_smb_config(&SmbConfig {
            server: self.smb_server.trim().to_string(),
            share: self.smb_share.trim().to_string(),
            user: self.smb_user.trim().to_string(),
            domain: self.smb_domain.trim().to_string(),
        });

        self.start_smb_list(String::new());
    }

    fn refresh_smb(&mut self) {
        let path = self.smb_current_path();
        self.start_smb_list(path);
    }

    fn enter_smb(&mut self, name: String) {
        self.smb_stack.push(name);
        let path = self.smb_current_path();
        self.smb_entries.clear();
        self.start_smb_list(path);
    }

    fn smb_back(&mut self) {
        if self.smb_stack.pop().is_none() {
            self.smb_connected = false;
            self.smb_entries.clear();
            return;
        }

        let path = self.smb_current_path();
        self.smb_entries.clear();
        self.start_smb_list(path);
    }

    fn play_smb(&mut self, name: String) {
        let credentials = self.smb_credentials();
        let parent = self.smb_current_path();

        let remote = if parent.is_empty() {
            name.clone()
        } else {
            format!("{parent}/{name}")
        };

        self.smb_downloading = Some(name.clone());
        self.set_status(format!("Baixando {name} do SMB…"));
        self.smb_error = None;

        let (sender, receiver) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let result = smb::download(&credentials, &remote);
            let _ = sender.send(result);
        });

        self.smb_play_rx = Some(receiver);
    }

    fn network_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(
                "Descubra servidores DLNA ou navegue por compartilhamentos SMB sem sair do app.",
            )
            .color(egui::Color32::GRAY),
        );

        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.network_tab == NetworkTab::Dlna, "DLNA / UPnP")
                .clicked()
            {
                self.network_tab = NetworkTab::Dlna;
            }

            if ui
                .selectable_label(self.network_tab == NetworkTab::Smb, "Samba / SMB")
                .clicked()
            {
                self.network_tab = NetworkTab::Smb;
            }
        });

        ui.separator();
        ui.add_space(12.0);

        // Ao abrir a tela de rede pela primeira vez, já procura servidores DLNA.
        if self.network_tab == NetworkTab::Dlna
            && !self.dlna_auto_started
            && self.dlna_devices.is_empty()
            && self.dlna_server.is_none()
            && !self.dlna_discovering
        {
            self.dlna_auto_started = true;
            self.start_dlna_discovery();
        }

        match self.network_tab {
            NetworkTab::Dlna => self.dlna_section(ui),
            NetworkTab::Smb => self.smb_section(ui),
        }
    }

    fn dlna_section(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let button = egui::Button::new("⌕  Procurar servidores DLNA");

            if ui.add_enabled(!self.dlna_discovering, button).clicked() {
                self.start_dlna_discovery();
            }

            if self.dlna_discovering {
                ui.spinner();
                ui.label("Procurando na rede local…");
            }
        });

        if let Some(error) = &self.dlna_error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }

        if self.dlna_server.is_none() {
            Self::section_title(ui, "Servidores encontrados");

            if self.dlna_devices.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "Nenhum servidor ainda. Clique em procurar — o servidor precisa estar na mesma rede.",
                    )
                    .color(egui::Color32::GRAY),
                );
                return;
            }

            let devices = self.dlna_devices.clone();

            for device in devices {
                let response = egui::Frame::none()
                    .fill(egui::Color32::from_rgb(32, 32, 43))
                    .rounding(8.0)
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(&device.friendly_name)
                                    .strong()
                                    .size(15.0),
                            )
                            .on_hover_text(&device.udn);
                            ui.label(
                                egui::RichText::new(&device.location)
                                    .size(10.0)
                                    .color(egui::Color32::GRAY),
                            );
                        });
                    })
                    .response;

                if response.interact(egui::Sense::click()).clicked() {
                    self.open_dlna_server(device.clone());
                }

                ui.add_space(5.0);
            }

            return;
        }

        let server = self.dlna_server.clone().unwrap();
        let current_title = self
            .dlna_stack
            .last()
            .map(|(_, title)| title.clone())
            .unwrap_or_else(|| server.friendly_name.clone());

        ui.horizontal(|ui| {
            if ui.button("← Servidores").clicked() {
                self.dlna_server = None;
                self.dlna_items.clear();
                self.dlna_stack.clear();
            }

            if !self.dlna_stack.is_empty() && ui.button("↑ Voltar").clicked() {
                self.dlna_back();
            }

            ui.label(
                egui::RichText::new(&current_title)
                    .strong()
                    .size(15.0)
                    .color(egui::Color32::from_rgb(190, 170, 240)),
            );

            if self.dlna_browsing {
                ui.spinner();
            }
        });

        ui.add_space(8.0);

        if self.dlna_items.is_empty() && !self.dlna_browsing {
            ui.label(
                egui::RichText::new("Esta pasta está vazia ou não há vídeos nela.")
                    .color(egui::Color32::GRAY),
            );
            return;
        }

        let items = self.dlna_items.clone();
        let mut enter: Option<dlna::DlnaItem> = None;
        let mut play: Option<dlna::DlnaItem> = None;

        for item in &items {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(28, 28, 38))
                .rounding(8.0)
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if item.is_dir {
                            if ui
                                .button(format!("▸  {}", item.title))
                                .clicked()
                            {
                                enter = Some(item.clone());
                            }
                        } else {
                            ui.label(egui::RichText::new(&item.title).strong().size(13.0));

                            if let Some(duration) = &item.duration {
                                let duration = duration
                                    .split('.')
                                    .next()
                                    .unwrap_or(duration)
                                    .to_string();
                                ui.label(
                                    egui::RichText::new(duration)
                                        .size(10.0)
                                        .color(egui::Color32::GRAY),
                                );
                            }

                            if let Some(size) = item.size {
                                ui.label(
                                    egui::RichText::new(format_bytes(size))
                                        .size(10.0)
                                        .color(egui::Color32::GRAY),
                                );
                            }

                            if ui.button("▶  Reproduzir").clicked() {
                                play = Some(item.clone());
                            }
                        }
                    });
                });

            ui.add_space(4.0);
        }

        if let Some(item) = enter {
            self.enter_dlna(item);
        }

        if let Some(item) = play {
            self.play_dlna(item);
        }
    }

    fn smb_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Conexão")
            .default_open(self.smb_entries.is_empty() && !self.smb_connected)
            .show(ui, |ui| {
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label("Servidor");
                ui.add_sized(
                    [200.0, 24.0],
                    egui::TextEdit::singleline(&mut self.smb_server)
                        .hint_text("192.168.0.10 ou nas.local"),
                );

                ui.label("Compartilhamento");
                ui.add_sized(
                    [160.0, 24.0],
                    egui::TextEdit::singleline(&mut self.smb_share).hint_text("midia"),
                );
            });

            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label("Usuário");
                ui.add_sized(
                    [160.0, 24.0],
                    egui::TextEdit::singleline(&mut self.smb_user).hint_text("convidado"),
                );

                ui.label("Senha");
                ui.add_sized(
                    [160.0, 24.0],
                    egui::TextEdit::singleline(&mut self.smb_password).password(true),
                );

                ui.label("Domínio");
                ui.add_sized(
                    [100.0, 24.0],
                    egui::TextEdit::singleline(&mut self.smb_domain).hint_text("WORKGROUP"),
                );
            });

            ui.add_space(4.0);

            ui.label(
                egui::RichText::new(
                    "A senha fica apenas na memória desta sessão e é usada via arquivo temporário 0600.",
                )
                .size(10.0)
                .color(egui::Color32::GRAY),
            );

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                if ui.button("Conectar").clicked() {
                    self.connect_smb();
                }

                if self.smb_connected && ui.button("Desconectar").clicked() {
                    self.smb_connected = false;
                    self.smb_entries.clear();
                    self.smb_stack.clear();
                    self.smb_error = None;
                }

                if self.smb_loading {
                    ui.spinner();
                    ui.label("Listando…");
                }
            });
        });

        if let Some(error) = &self.smb_error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }

        if let Some(name) = &self.smb_downloading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Baixando “{name}” do SMB…"));
            });
        }

        if !self.smb_connected {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Informe servidor, compartilhamento e credenciais (deixe em branco para acesso anônimo).",
                )
                .color(egui::Color32::GRAY),
            );
            return;
        }

        Self::section_title(ui, "Arquivos");

        let current = self.smb_current_path();
        let display = if current.is_empty() {
            format!("//{}/{}", self.smb_server.trim(), self.smb_share.trim())
        } else {
            format!(
                "//{}/{}/{}",
                self.smb_server.trim(),
                self.smb_share.trim(),
                current
            )
        };

        ui.horizontal(|ui| {
            if !self.smb_stack.is_empty() && ui.button("↑ Voltar").clicked() {
                self.smb_back();
            }

            if ui.button("↻ Atualizar").clicked() {
                self.refresh_smb();
            }

            ui.label(
                egui::RichText::new(display)
                    .size(11.0)
                    .color(egui::Color32::from_rgb(190, 170, 240)),
            );
        });

        ui.add_space(8.0);

        if self.smb_entries.is_empty() && !self.smb_loading {
            ui.label(
                egui::RichText::new("Nenhum arquivo nesta pasta.")
                    .color(egui::Color32::GRAY),
            );
            return;
        }

        let entries = self.smb_entries.clone();
        let mut enter: Option<String> = None;
        let mut play: Option<String> = None;

        for entry in &entries {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(28, 28, 38))
                .rounding(8.0)
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if entry.is_dir {
                            if ui.button(format!("▸  {}", entry.name)).clicked() {
                                enter = Some(entry.name.clone());
                            }
                        } else {
                            ui.label(egui::RichText::new(&entry.name).strong().size(13.0));
                            ui.label(
                                egui::RichText::new(format_bytes(entry.size))
                                    .size(10.0)
                                    .color(egui::Color32::GRAY),
                            );

                            if smb::is_video(&entry.name)
                                && ui.button("▶  Reproduzir").clicked()
                            {
                                play = Some(entry.name.clone());
                            }
                        }
                    });
                });

            ui.add_space(4.0);
        }

        if let Some(name) = enter {
            self.enter_smb(name);
        }

        if let Some(name) = play {
            self.play_smb(name);
        }
    }

    fn organize_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Classifique seus vídeos para organizar sua biblioteca.")
                .color(egui::Color32::GRAY),
        );

        Self::section_title(ui, "Organizar biblioteca");

        ui.horizontal(|ui| {
            if ui.button("↻ Atualizar biblioteca").clicked() {
                self.scan_library();
            }

            ui.label(format!("{} vídeos", self.media_files.len()));
        });

        ui.add_space(12.0);

        // Reúne as pastas que contêm vídeos e suas pastas superiores.
        let mut folder_paths = Vec::new();

        for media in &self.media_files {
            let Some(parent) = media.path.parent() else {
                continue;
            };

            let root = self
                .sources
                .iter()
                .filter(|source| source.enabled)
                .map(|source| PathBuf::from(&source.path))
                .find(|root| parent.starts_with(root));

            if let Some(root) = root {
                let mut current = parent.to_path_buf();

                while current != root && current.starts_with(&root) {
                    folder_paths.push(current.clone());

                    let Some(next) = current.parent() else {
                        break;
                    };

                    current = next.to_path_buf();
                }
            } else {
                folder_paths.push(parent.to_path_buf());
            }
        }

        folder_paths.sort();
        folder_paths.dedup();

        Self::section_title(ui, "Classificar por pasta");

        for folder_path in folder_paths {
            let mut selected_type = self
                .folder_categories
                .iter()
                .find(|folder| folder.path == folder_path)
                .map(|folder| folder.media_type.clone())
                .unwrap_or(scanner::DetectedType::Unclassified);

            let label = match &selected_type {
                scanner::DetectedType::Unclassified => "Não classificada",
                scanner::DetectedType::Movie => "Filmes",
                scanner::DetectedType::Series => "Séries",
                scanner::DetectedType::Anime => "Animes",
            };

            let mut changed = false;

            ui.horizontal(|ui| {
                ui.label(
                    folder_path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("Pasta"),
                );

                egui::ComboBox::from_id_source(("folder_category", folder_path.clone()))
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(
                                &mut selected_type,
                                scanner::DetectedType::Unclassified,
                                "Não classificada",
                            )
                            .changed();

                        changed |= ui
                            .selectable_value(
                                &mut selected_type,
                                scanner::DetectedType::Movie,
                                "Filmes",
                            )
                            .changed();

                        changed |= ui
                            .selectable_value(
                                &mut selected_type,
                                scanner::DetectedType::Series,
                                "Séries",
                            )
                            .changed();

                        changed |= ui
                            .selectable_value(
                                &mut selected_type,
                                scanner::DetectedType::Anime,
                                "Animes",
                            )
                            .changed();
                    });
            });

            ui.label(
                egui::RichText::new(folder_path.to_string_lossy())
                    .size(10.0)
                    .color(egui::Color32::GRAY),
            );

            if changed {
                if selected_type == scanner::DetectedType::Unclassified {
                    self.folder_categories
                        .retain(|folder| folder.path != folder_path);
                } else if let Some(folder) = self
                    .folder_categories
                    .iter_mut()
                    .find(|folder| folder.path == folder_path)
                {
                    folder.media_type = selected_type;
                } else {
                    self.folder_categories.push(scanner::FolderCategory {
                        path: folder_path,
                        media_type: selected_type,
                    });
                }

                if let Err(error) = scanner::save_folder_categories(&self.folder_categories) {
                    self.scan_error = Some(error.clone());
                    self.set_status(error);
                } else {
                    self.scan_error = None;
                }
            }

            ui.add_space(5.0);
        }

        ui.add_space(12.0);
        Self::section_title(ui, "Classificação individual");

        if self.media_files.is_empty() {
            ui.label("Nenhum vídeo encontrado.");
            ui.label(
                egui::RichText::new("Adicione uma fonte e atualize sua biblioteca.")
                    .color(egui::Color32::GRAY),
            );
            return;
        }

        let media_files = self.media_files.clone();

        for media in media_files {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(32, 32, 43))
                .rounding(8.0)
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&media.title).strong().size(15.0));

                            ui.label(
                                egui::RichText::new(media.path.to_string_lossy())
                                    .size(11.0)
                                    .color(egui::Color32::GRAY),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut selected_type = media.media_type.clone();

                            let label = match &selected_type {
                                scanner::DetectedType::Unclassified => "Não classificado",
                                scanner::DetectedType::Movie => "Filme",
                                scanner::DetectedType::Series => "Série",
                                scanner::DetectedType::Anime => "Anime",
                            };

                            let mut changed = false;

                            egui::ComboBox::from_id_source(("media_category", media.path.clone()))
                                .selected_text(label)
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(
                                            &mut selected_type,
                                            scanner::DetectedType::Unclassified,
                                            "Não classificado",
                                        )
                                        .changed();

                                    changed |= ui
                                        .selectable_value(
                                            &mut selected_type,
                                            scanner::DetectedType::Movie,
                                            "Filme",
                                        )
                                        .changed();

                                    changed |= ui
                                        .selectable_value(
                                            &mut selected_type,
                                            scanner::DetectedType::Series,
                                            "Série",
                                        )
                                        .changed();

                                    changed |= ui
                                        .selectable_value(
                                            &mut selected_type,
                                            scanner::DetectedType::Anime,
                                            "Anime",
                                        )
                                        .changed();
                                });

                            if changed {
                                if let Some(item) = self
                                    .media_files
                                    .iter_mut()
                                    .find(|item| item.path == media.path)
                                {
                                    item.media_type = selected_type;
                                }

                                if let Err(error) = scanner::save_library(&self.media_files) {
                                    self.scan_error = Some(error.clone());
                                    self.set_status(error);
                                } else {
                                    self.scan_error = None;
                                }
                            }
                        });
                    });
                });

            ui.add_space(5.0);
        }

        if let Some(error) = self.scan_error.clone() {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
    }

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Gerencie o aplicativo e suas fontes de mídia.")
                .color(egui::Color32::GRAY),
        );

        Self::section_title(ui, "Fontes de mídia");

        if self.sources.is_empty() {
            ui.label(egui::RichText::new("Nenhuma fonte adicionada.").color(egui::Color32::GRAY));
        }

        let mut remove_index = None;

        for (index, source) in self.sources.iter().enumerate() {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(32, 32, 43))
                .rounding(10.0)
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&source.name).strong().size(15.0));

                            ui.label(
                                egui::RichText::new(&source.path)
                                    .size(12.0)
                                    .color(egui::Color32::GRAY),
                            );

                            let kind = match source.source_type {
                                sources::SourceType::Local => "Pasta local",
                                sources::SourceType::Network => "Rede (ponto de montagem)",
                            };

                            ui.label(
                                egui::RichText::new(kind)
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(160, 130, 230)),
                            );

                            if !Path::new(&source.path).is_dir() {
                                ui.label(
                                    egui::RichText::new("⚠ indisponível no momento")
                                        .size(10.0)
                                        .color(egui::Color32::from_rgb(230, 180, 90)),
                                );
                            }
                        });

                        if ui.button("Remover").clicked() {
                            remove_index = Some(index);
                        }
                    });
                });

            ui.add_space(6.0);
        }

        if let Some(index) = remove_index {
            self.sources.remove(index);
            self.source_error = sources::save_sources(&self.sources).err();
        }

        ui.add_space(10.0);

        ui.collapsing("＋ Adicionar nova fonte", |ui| {
            ui.add_space(8.0);

            ui.label("Nome da fonte");
            ui.text_edit_singleline(&mut self.new_source_name);

            ui.add_space(8.0);

            ui.label("Caminho da pasta ou ponto de montagem de rede");
            ui.text_edit_singleline(&mut self.new_source_path);

            ui.add_space(4.0);

            ui.label(
                egui::RichText::new(
                    "SMB e DLNA podem ser navegados direto no app pela tela Rede. \
                     Alternativamente, monte o compartilhamento no sistema (ex.: /mnt/nas) \
                     e informe esse caminho para incluir os vídeos na biblioteca.",
                )
                .size(10.0)
                .color(egui::Color32::GRAY),
            );

            ui.add_space(6.0);

            if ui
                .button("☁  Abrir navegador de rede (DLNA/SMB)")
                .clicked()
            {
                self.page = Page::Network;
            }

            ui.add_space(8.0);

            ui.label("Tipo de fonte");

            ui.radio_value(&mut self.new_source_network, false, "Pasta local");

            ui.radio_value(&mut self.new_source_network, true, "Fonte de rede");

            ui.add_space(12.0);

            let button = egui::Button::new("Adicionar fonte")
                .fill(egui::Color32::from_rgb(100, 65, 185))
                .rounding(8.0);

            if ui.add(button).clicked() {
                let name = self.new_source_name.trim().to_string();
                let path = self.new_source_path.trim().to_string();

                if name.is_empty() || path.is_empty() {
                    self.source_error = Some("Preencha o nome e o caminho da fonte.".to_string());
                } else if self.sources.iter().any(|source| source.path == path) {
                    self.source_error = Some("Essa fonte já foi adicionada.".to_string());
                } else {
                    let source = sources::MediaSource {
                        name,
                        path: path.clone(),
                        source_type: if self.new_source_network {
                            sources::SourceType::Network
                        } else {
                            sources::SourceType::Local
                        },
                        enabled: true,
                    };

                    self.sources.push(source);

                    self.source_error = sources::save_sources(&self.sources).err();

                    if !Path::new(&path).is_dir() {
                        self.set_status(format!(
                            "Fonte adicionada, mas o caminho ainda não está acessível: {path}"
                        ));
                    } else {
                        self.set_status("Fonte adicionada. Atualize a biblioteca para escanear.");
                    }

                    self.new_source_name.clear();
                    self.new_source_path.clear();
                }
            }
        });

        if let Some(error) = &self.source_error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }

        Self::section_title(ui, "Aplicativo");

        ui.label("StreamLite");

        ui.label(
            egui::RichText::new("Versão 0.2.0")
                .size(12.0)
                .color(egui::Color32::GRAY),
        );

        ui.add_space(6.0);

        if let Some(data_dir) = dirs::data_local_dir() {
            ui.label(
                egui::RichText::new(format!(
                    "Dados: {}",
                    data_dir.join("streamlite").to_string_lossy()
                ))
                .size(10.0)
                .color(egui::Color32::GRAY),
            );
        }

        ui.add_space(10.0);

        if ui.button("↻ Atualizar biblioteca agora").clicked() {
            self.scan_library();
        }
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let mut finish = false;

        if let Some(job) = self.screenshot.as_mut() {
            job.drawn += 1;

            if job.drawn >= job.frames && !job.requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                job.requested = true;
            }

            if job.requested {
                let shot = ctx.input(|input| {
                    input.events.iter().find_map(|event| match event {
                        egui::Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    })
                });

                if let Some(shot) = shot {
                    match save_screenshot(&job.path, &shot) {
                        Ok(()) => println!("Screenshot salvo em {}", job.path.display()),
                        Err(error) => eprintln!("Falha ao salvar screenshot: {error}"),
                    }

                    finish = true;
                }
            }

            if !finish {
                ctx.request_repaint();
            }
        }

        if finish {
            self.screenshot = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for StreamLiteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let completed = match self.tmdb_receiver.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => Some(Some(result)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
            },
            None => None,
        };

        if let Some(result) = completed {
            self.tmdb_receiver = None;
            self.tmdb_loading = false;

            match result {
                Some(Ok(movie)) => {
                    self.tmdb_result = Some(movie);
                    self.tmdb_error = None;
                }
                Some(Err(error)) => {
                    self.tmdb_error = Some(error);
                }
                None => {
                    self.tmdb_error = Some("A consulta foi interrompida.".to_string());
                }
            }
        }

        if self.tmdb_loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // --- Trabalhos de rede (DLNA/SMB) ---
        if let Some(receiver) = self.dlna_discover_rx.take() {
            match receiver.try_recv() {
                Ok(devices) => {
                    self.dlna_discovering = false;
                    let count = devices.len();
                    self.dlna_devices = devices;

                    self.set_status(if count == 0 {
                        "Nenhum servidor DLNA encontrado na rede.".to_string()
                    } else {
                        format!("{count} servidor(es) DLNA encontrado(s).")
                    });
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.dlna_discover_rx = Some(receiver);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.dlna_discovering = false;
                    self.dlna_error =
                        Some("A descoberta DLNA foi interrompida.".to_string());
                }
            }
        }

        if let Some(receiver) = self.dlna_browse_rx.take() {
            match receiver.try_recv() {
                Ok(result) => {
                    self.dlna_browsing = false;

                    match result {
                        Ok(items) => {
                            self.dlna_items = items;
                            self.dlna_error = None;
                        }
                        Err(error) => self.dlna_error = Some(error),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.dlna_browse_rx = Some(receiver);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.dlna_browsing = false;
                    self.dlna_error =
                        Some("A navegação DLNA foi interrompida.".to_string());
                }
            }
        }

        if let Some(receiver) = self.smb_rx.take() {
            match receiver.try_recv() {
                Ok(result) => {
                    self.smb_loading = false;

                    match result {
                        Ok(entries) => {
                            self.smb_entries = entries;
                            self.smb_error = None;
                        }
                        Err(error) => self.smb_error = Some(error),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.smb_rx = Some(receiver);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.smb_loading = false;
                    self.smb_error = Some("A listagem SMB foi interrompida.".to_string());
                }
            }
        }

        if let Some(receiver) = self.smb_play_rx.take() {
            match receiver.try_recv() {
                Ok(result) => {
                    let name = self
                        .smb_downloading
                        .take()
                        .unwrap_or_else(|| "Vídeo SMB".to_string());

                    match result {
                        Ok(path) => {
                            let path_string = path.to_string_lossy().to_string();

                            match play_media(&path_string) {
                                Ok(()) => {
                                    self.record_history(&MediaDetails {
                                        title: name.clone(),
                                        subtitle: "SMB".to_string(),
                                        image_path: String::new(),
                                        path: path_string,
                                        is_tv: false,
                                    });
                                    self.set_status(format!("Abrindo {name}…"));
                                }
                                Err(error) => self.set_status(error),
                            }
                        }
                        Err(error) => self.smb_error = Some(error),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.smb_play_rx = Some(receiver);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.smb_downloading = None;
                    self.smb_error = Some("O download SMB foi interrompido.".to_string());
                }
            }
        }

        if self.dlna_discovering
            || self.dlna_browsing
            || self.smb_loading
            || self.smb_downloading.is_some()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }

        let mut style = (*ctx.style()).clone();

        style.visuals.dark_mode = true;
        style.visuals.panel_fill = egui::Color32::from_rgb(18, 18, 25);
        style.visuals.window_fill = egui::Color32::from_rgb(24, 24, 33);
        style.visuals.extreme_bg_color = egui::Color32::from_rgb(13, 13, 19);
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(105, 70, 190);
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);

        ctx.set_style(style);

        egui::SidePanel::left("sidebar")
            .exact_width(190.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(15, 15, 22))
                    .inner_margin(egui::Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 22.0,
                        bottom: 14.0,
                    }),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("◈")
                                .size(27.0)
                                .color(egui::Color32::from_rgb(155, 110, 255)),
                        );

                        ui.label(
                            egui::RichText::new("StreamLite")
                                .size(19.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                    });

                    ui.add_space(35.0);

                    ui.label(
                        egui::RichText::new("MENU PRINCIPAL")
                            .size(10.0)
                            .color(egui::Color32::GRAY),
                    );

                    ui.add_space(10.0);

                    Self::navigation_item(ui, "⌂   Início", Page::Home, &mut self.page);
                    Self::navigation_item(ui, "▣   Filmes", Page::Movies, &mut self.page);
                    Self::navigation_item(ui, "▤   Séries", Page::Series, &mut self.page);
                    Self::navigation_item(ui, "◇   Animes", Page::Anime, &mut self.page);

                    ui.add_space(24.0);

                    ui.label(
                        egui::RichText::new("SUA COLEÇÃO")
                            .size(10.0)
                            .color(egui::Color32::GRAY),
                    );

                    ui.add_space(10.0);

                    Self::navigation_item(ui, "♡   Favoritos", Page::Favorites, &mut self.page);
                    Self::navigation_item(ui, "◷   Recentes", Page::Recent, &mut self.page);

                    ui.add_space(24.0);

                    ui.label(
                        egui::RichText::new("SISTEMA")
                            .size(10.0)
                            .color(egui::Color32::GRAY),
                    );

                    ui.add_space(10.0);
                    Self::navigation_item(
                        ui,
                        "☷   Organizar biblioteca",
                        Page::Organize,
                        &mut self.page,
                    );

                    Self::navigation_item(ui, "⚙   Configurações", Page::Settings, &mut self.page);

                    Self::navigation_item(
                        ui,
                        "☁   Rede (DLNA/SMB)",
                        Page::Network,
                        &mut self.page,
                    );

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.separator();
                        ui.label(
                            egui::RichText::new("STREAMLITE  •  v0.2.0")
                                .size(9.0)
                                .color(egui::Color32::GRAY),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(19, 19, 27))
                    .inner_margin(egui::Margin::same(25.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(egui::RichText::new(self.page_title()).size(25.0).strong());

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("●").color(egui::Color32::from_rgb(90, 190, 130)),
                        );

                        ui.label(
                            egui::RichText::new(format!(
                                "{} fonte(s) • {} vídeo(s)",
                                self.sources.iter().filter(|source| source.enabled).count(),
                                self.media_files.len()
                            ))
                            .size(12.0)
                            .color(egui::Color32::GRAY),
                        );

                        ui.add_space(15.0);

                        ui.add_sized(
                            [210.0, 30.0],
                            egui::TextEdit::singleline(&mut self.search)
                                .hint_text("Buscar conteúdo..."),
                        );
                    });
                });

                ui.separator();
                ui.add_space(12.0);

                if let Some(status) = &self.status_message {
                    ui.label(
                        egui::RichText::new(status)
                            .size(11.0)
                            .color(egui::Color32::from_rgb(190, 170, 240)),
                    );
                    ui.add_space(6.0);
                }

                let searching = !self.search.trim().is_empty()
                    && !matches!(
                        self.page,
                        Page::Details | Page::Settings | Page::Organize | Page::Network
                    );

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if searching {
                            self.search_results_page(ui);
                        } else {
                            match self.page {
                                Page::Home => self.home_page(ui),
                                Page::Movies => self.library_page(ui),
                                Page::Series => self.library_page(ui),
                                Page::Anime => self.library_page(ui),
                                Page::Favorites => self.favorites_page(ui),
                                Page::Recent => self.recent_page(ui),
                                Page::Settings => self.settings_page(ui),
                                Page::Network => self.network_page(ui),
                                Page::Details => self.details_page(ui),
                                Page::Organize => self.organize_page(ui),
                            }
                        }
                    });
            });

        self.handle_screenshot(ctx);
    }
}

fn main() -> eframe::Result<()> {
    use clap::Parser;

    let cli = Cli::parse();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("StreamLite")
        .with_inner_size([1200.0, 760.0])
        .with_min_inner_size([850.0, 550.0]);

    if cli.screenshot.is_some() {
        // Modo automação: abre sem roubar o foco e continua desenhando mesmo
        // quando não está em primeiro plano.
        viewport = viewport.with_active(false);

        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::viewport::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let cli = cli.clone();

    eframe::run_native(
        "StreamLite",
        options,
        Box::new(move |cc| Box::new(StreamLiteApp::new(cc, &cli))),
    )
}
