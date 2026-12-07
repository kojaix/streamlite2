use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum SourceType {
    Local,
    Network,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaSource {
    pub name: String,
    pub path: String,
    pub source_type: SourceType,
    pub enabled: bool,
}

fn sources_file() -> Option<PathBuf> {
    let mut path = dirs::data_local_dir()?;

    path.push("streamlite");

    std::fs::create_dir_all(&path).ok()?;

    path.push("sources.json");

    Some(path)
}

pub fn load_sources() -> Vec<MediaSource> {
    let Some(path) = sources_file() else {
        return Vec::new();
    };

    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };

    serde_json::from_str(&content).unwrap_or_default()
}

pub fn save_sources(sources: &[MediaSource]) -> Result<(), String> {
    let path = sources_file().ok_or("Não foi possível acessar a pasta de dados do StreamLite")?;

    let content = serde_json::to_string_pretty(sources).map_err(|e| e.to_string())?;

    std::fs::write(path, content).map_err(|e| e.to_string())
}
