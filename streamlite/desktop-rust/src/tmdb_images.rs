use std::fs;
use std::path::PathBuf;

pub enum ImageKind {
    Poster,
    Backdrop,
}

impl ImageKind {
    fn folder(&self) -> &'static str {
        match self {
            Self::Poster => "posters",
            Self::Backdrop => "backdrops",
        }
    }

    fn size(&self) -> &'static str {
        match self {
            Self::Poster => "w500",
            Self::Backdrop => "w1280",
        }
    }
}

pub async fn download_image(
    image_path: &str,
    media_id: u64,
    kind: ImageKind,
) -> Result<PathBuf, String> {
    if !image_path.starts_with('/') || image_path.contains("..") {
        return Err("Caminho de imagem inválido.".to_string());
    }

    let home = std::env::var("HOME")
        .map_err(|_| "Não foi possível localizar a pasta pessoal.".to_string())?;

    let folder = PathBuf::from(home)
        .join(".cache")
        .join("streamlite")
        .join(kind.folder());

    fs::create_dir_all(&folder).map_err(|e| format!("Erro ao criar cache: {e}"))?;

    let extension = image_path
        .rsplit('.')
        .next()
        .filter(|ext| ext.len() <= 5)
        .unwrap_or("jpg");

    let destination = folder.join(format!("{media_id}.{extension}"));

    if destination.exists() {
        return Ok(destination);
    }

    let url = format!("https://image.tmdb.org/t/p/{}{}", kind.size(), image_path);

    let response = reqwest::get(&url)
        .await
        .map_err(|e| format!("Erro ao baixar imagem: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Erro na resposta da imagem: {e}"))?;

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Erro ao receber imagem: {e}"))?;

    if bytes.is_empty() {
        return Err("O TMDB retornou uma imagem vazia.".to_string());
    }

    fs::write(&destination, &bytes).map_err(|e| format!("Erro ao salvar imagem: {e}"))?;

    Ok(destination)
}
