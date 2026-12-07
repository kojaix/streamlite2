use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MediaType {
    Movie,
    Tv,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaMetadata {
    pub tmdb_id: u64,
    pub media_type: MediaType,

    pub title: String,
    pub original_title: Option<String>,
    pub overview: Option<String>,

    pub release_date: Option<String>,
    pub genres: Vec<String>,

    pub runtime: Option<u32>,
    pub vote_average: Option<f32>,

    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,

    pub cast: Vec<String>,
}

impl MediaMetadata {
    pub fn new(tmdb_id: u64, media_type: MediaType, title: String) -> Self {
        Self {
            tmdb_id,
            media_type,
            title,
            original_title: None,
            overview: None,
            release_date: None,
            genres: Vec::new(),
            runtime: None,
            vote_average: None,
            poster_path: None,
            backdrop_path: None,
            cast: Vec::new(),
        }
    }
}
