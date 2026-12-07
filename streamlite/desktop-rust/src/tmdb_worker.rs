use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone)]
pub struct LoadedMovie {
    pub details: crate::tmdb::MovieDetails,
    pub poster_path: Option<PathBuf>,
    pub backdrop_path: Option<PathBuf>,
}

/// Limpa o nome do arquivo para melhorar a taxa de acerto da busca:
/// remove extensão, ano entre parênteses/colchetes, tags comuns e troca
/// pontos/underscores por espaço.
pub fn clean_query(raw: &str) -> String {
    let mut title = raw.replace(['.', '_'], " ");

    // Remove "(2014)", "[2014]", "2014" isolado no final.
    let mut cleaned = String::with_capacity(title.len());
    let mut depth = 0i32;
    for ch in title.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth > 0 => {}
            _ => cleaned.push(ch),
        }
    }
    title = cleaned;

    let tags = [
        "1080p", "720p", "2160p", "480p", "4k", "bluray", "blu-ray", "web-dl", "webdl", "webrip",
        "hdrip", "brrip", "dvdrip", "x264", "x265", "h264", "h265", "hevc", "aac", "ac3", "dts",
        "dual", "dublado", "legendado", "hdr", "remux",
    ];

    let mut words: Vec<&str> = title
        .split_whitespace()
        .filter(|word| {
            let lower = word.to_lowercase();
            !tags.contains(&lower.as_str()) && !(lower.len() == 4 && lower.chars().all(|c| c.is_ascii_digit()))
        })
        .collect();

    if words.is_empty() {
        words = title.split_whitespace().collect();
    }

    words.join(" ").trim().to_string()
}

pub fn search_movie(query: String, is_tv: bool) -> Receiver<Result<LoadedMovie, String>> {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let result = (|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("Erro ao iniciar a consulta: {e}"))?;

            runtime.block_on(async {
                let client = crate::tmdb::TmdbClient::new()?;

                let query = clean_query(&query);

                let results = client.search_media(&query, is_tv).await?;

                let first = results
                    .into_iter()
                    .next()
                    .ok_or_else(|| format!("Nenhum resultado encontrado para: {query}"))?;

                let details = client.details(first.id, is_tv).await?;

                let poster_path = match &details.poster_path {
                    Some(path) => Some(
                        crate::tmdb_images::download_image(
                            path,
                            details.id,
                            crate::tmdb_images::ImageKind::Poster,
                        )
                        .await?,
                    ),
                    None => None,
                };

                let backdrop_path = match &details.backdrop_path {
                    Some(path) => Some(
                        crate::tmdb_images::download_image(
                            path,
                            details.id,
                            crate::tmdb_images::ImageKind::Backdrop,
                        )
                        .await?,
                    ),
                    None => None,
                };

                Ok(LoadedMovie {
                    details,
                    poster_path,
                    backdrop_path,
                })
            })
        })();

        let _ = sender.send(result);
    });

    receiver
}
