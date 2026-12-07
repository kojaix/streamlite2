use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DetectedType {
    Unclassified,
    Movie,
    Series,
    Anime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFile {
    pub title: String,
    pub path: PathBuf,
    pub media_type: DetectedType,
}

fn library_file() -> Option<PathBuf> {
    let mut path = dirs::data_local_dir()?;

    path.push("streamlite");
    fs::create_dir_all(&path).ok()?;

    path.push("library.json");

    Some(path)
}

pub fn load_library() -> Vec<MediaFile> {
    let Some(path) = library_file() else {
        return Vec::new();
    };

    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };

    serde_json::from_str(&content).unwrap_or_default()
}

pub fn save_library(media: &[MediaFile]) -> Result<(), String> {
    let path = library_file().ok_or("Não foi possível acessar a pasta de dados do StreamLite")?;

    let content = serde_json::to_string_pretty(media).map_err(|e| e.to_string())?;

    fs::write(path, content).map_err(|e| e.to_string())
}

fn is_video(path: &Path) -> bool {
    let extensions = [
        "mkv", "mp4", "avi", "mov", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "wmv", "flv",
        "3gp", "ogv",
    ];

    // Arquivos que claramente não são o filme/episódio em si.
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_lowercase();

    if name.starts_with('.') || name.contains("sample") || name.contains("trailer") {
        return false;
    }

    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| extensions.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn scan_directory(directory: &Path, results: &mut Vec<MediaFile>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            scan_directory(&path, results);
        } else if is_video(&path) {
            let title = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("Vídeo desconhecido")
                .to_string();

            results.push(MediaFile {
                title,
                path,
                media_type: DetectedType::Unclassified,
            });
        }
    }
}

pub fn scan_sources(sources: &[crate::sources::MediaSource]) -> Vec<MediaFile> {
    let mut results = Vec::new();

    for source in sources {
        if !source.enabled {
            continue;
        }

        let path = PathBuf::from(&source.path);

        if path.exists() && path.is_dir() {
            scan_directory(&path, &mut results);
        }
    }

    results
}

pub fn refresh_sources(sources: &[crate::sources::MediaSource]) -> Result<Vec<MediaFile>, String> {
    let library = load_library();
    let discovered = scan_sources(sources);

    // Fontes indisponíveis no momento (ex.: HD externo desconectado) não
    // devem apagar seus itens da biblioteca.
    let offline_roots: Vec<PathBuf> = sources
        .iter()
        .filter(|source| source.enabled)
        .map(|source| PathBuf::from(&source.path))
        .filter(|root| !root.is_dir())
        .collect();

    // Reconstrói a biblioteca a partir do que existe de fato nas fontes,
    // preservando a classificação (Filme/Série/Anime) já definida por caminho.
    let mut refreshed: Vec<MediaFile> = Vec::with_capacity(discovered.len());

    for mut media in discovered {
        if let Some(existing) = library.iter().find(|item| item.path == media.path) {
            media.media_type = existing.media_type.clone();
        }

        if !refreshed.iter().any(|item| item.path == media.path) {
            refreshed.push(media);
        }
    }

    for old in library {
        let belongs_to_offline_source = offline_roots
            .iter()
            .any(|root| old.path.starts_with(root));

        if belongs_to_offline_source && !refreshed.iter().any(|item| item.path == old.path) {
            refreshed.push(old);
        }
    }

    refreshed.sort_by_cached_key(|item| item.title.to_lowercase());

    save_library(&refreshed)?;

    Ok(refreshed)
}

// Classificação aplicada a uma pasta inteira.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderCategory {
    pub path: PathBuf,
    pub media_type: DetectedType,
}

fn folders_file() -> Option<PathBuf> {
    let mut path = dirs::data_local_dir()?;

    path.push("streamlite");
    fs::create_dir_all(&path).ok()?;

    path.push("folders.json");

    Some(path)
}

pub fn load_folder_categories() -> Vec<FolderCategory> {
    let Some(path) = folders_file() else {
        return Vec::new();
    };

    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };

    serde_json::from_str(&content).unwrap_or_default()
}

pub fn save_folder_categories(folders: &[FolderCategory]) -> Result<(), String> {
    let path = folders_file().ok_or("Não foi possível acessar a pasta de dados do StreamLite")?;

    let content = serde_json::to_string_pretty(folders).map_err(|e| e.to_string())?;

    fs::write(path, content).map_err(|e| e.to_string())
}

// A classificação individual tem prioridade.
// Se o vídeo estiver sem classificação, procura a pasta correspondente.
pub fn effective_type(media: &MediaFile, folders: &[FolderCategory]) -> DetectedType {
    if media.media_type != DetectedType::Unclassified {
        return media.media_type.clone();
    }

    folders
        .iter()
        .filter(|folder| media.path.starts_with(&folder.path))
        .max_by_key(|folder| folder.path.components().count())
        .map(|folder| folder.media_type.clone())
        .unwrap_or(DetectedType::Unclassified)
}
