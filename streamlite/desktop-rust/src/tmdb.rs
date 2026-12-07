use reqwest::Client;
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

const API_URL: &str = "https://api.themoviedb.org/3";

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct SearchResult {
    pub id: u64,
    pub title: Option<String>,
    pub name: Option<String>,
    pub original_title: Option<String>,
    pub original_name: Option<String>,
    pub overview: Option<String>,
    pub release_date: Option<String>,
    pub first_air_date: Option<String>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub vote_average: Option<f32>,
}

#[allow(dead_code)]
impl SearchResult {
    pub fn display_title(&self) -> String {
        self.title
            .clone()
            .or_else(|| self.name.clone())
            .or_else(|| self.original_title.clone())
            .or_else(|| self.original_name.clone())
            .unwrap_or_else(|| "Sem título".to_string())
    }
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct SearchResponse {
    results: Vec<SearchResult>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct Genre {
    pub id: u64,
    pub name: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct CastMember {
    pub name: String,
    pub character: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Credits {
    cast: Vec<CastMember>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct MovieDetailsResponse {
    id: u64,
    title: String,
    original_title: Option<String>,
    overview: Option<String>,
    release_date: Option<String>,
    genres: Vec<Genre>,
    runtime: Option<u32>,
    vote_average: Option<f32>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    credits: Option<Credits>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct TvDetailsResponse {
    id: u64,
    name: String,
    original_name: Option<String>,
    overview: Option<String>,
    first_air_date: Option<String>,
    genres: Vec<Genre>,
    #[serde(default)]
    episode_run_time: Vec<u32>,
    vote_average: Option<f32>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    credits: Option<Credits>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct MovieDetails {
    pub id: u64,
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

pub struct TmdbClient {
    client: Client,
    token: String,
}

impl TmdbClient {
    pub fn new() -> Result<Self, String> {
        let home = std::env::var("HOME")
            .map_err(|_| "Não foi possível localizar a pasta pessoal.".to_string())?;

        let token_path = PathBuf::from(home)
            .join(".config")
            .join("streamlite")
            .join("tmdb_token");

        let token = fs::read_to_string(token_path)
            .map_err(|_| "Não foi possível ler o token do TMDB.".to_string())?
            .trim()
            .to_string();

        if token.is_empty() {
            return Err("O token do TMDB está vazio.".to_string());
        }

        let client = Client::builder()
            .user_agent("StreamLite/0.1.0")
            .build()
            .map_err(|e| format!("Erro ao criar cliente HTTP: {e}"))?;

        Ok(Self { client, token })
    }

    async fn get<T: for<'de> Deserialize<'de>>(&self, endpoint: &str) -> Result<T, String> {
        let url = format!("{API_URL}/{endpoint}");

        let response = self
            .client
            .get(url)
            .bearer_auth(&self.token)
            .query(&[("language", "pt-BR")])
            .send()
            .await
            .map_err(|e| format!("Erro de conexão com TMDB: {e}"))?;

        let response = response
            .error_for_status()
            .map_err(|e| format!("Erro na resposta do TMDB: {e}"))?;

        response
            .json::<T>()
            .await
            .map_err(|e| format!("Erro ao interpretar resposta do TMDB: {e}"))
    }

    async fn search(&self, endpoint: &str, query: &str) -> Result<Vec<SearchResult>, String> {
        let url = format!("{API_URL}/{endpoint}");

        let response = self
            .client
            .get(url)
            .bearer_auth(&self.token)
            .query(&[
                ("query", query),
                ("language", "pt-BR"),
                ("include_adult", "false"),
            ])
            .send()
            .await
            .map_err(|e| format!("Erro de conexão com TMDB: {e}"))?;

        let response = response
            .error_for_status()
            .map_err(|e| format!("Erro na resposta do TMDB: {e}"))?;

        let data = response
            .json::<SearchResponse>()
            .await
            .map_err(|e| format!("Erro ao interpretar resposta do TMDB: {e}"))?;

        Ok(data.results)
    }

    pub async fn search_movies(&self, query: &str) -> Result<Vec<SearchResult>, String> {
        self.search("search/movie", query).await
    }

    pub async fn search_tv(&self, query: &str) -> Result<Vec<SearchResult>, String> {
        self.search("search/tv", query).await
    }

    /// Busca no endpoint correto conforme o tipo da mídia.
    pub async fn search_media(
        &self,
        query: &str,
        is_tv: bool,
    ) -> Result<Vec<SearchResult>, String> {
        if is_tv {
            self.search_tv(query).await
        } else {
            self.search_movies(query).await
        }
    }

    pub async fn movie_details(&self, id: u64) -> Result<MovieDetails, String> {
        let endpoint = format!("movie/{id}?append_to_response=credits");

        let data: MovieDetailsResponse = self.get(&endpoint).await?;

        Ok(MovieDetails {
            id: data.id,
            title: data.title,
            original_title: data.original_title,
            overview: data.overview,
            release_date: data.release_date,
            genres: data.genres.into_iter().map(|g| g.name).collect(),
            runtime: data.runtime,
            vote_average: data.vote_average,
            poster_path: data.poster_path,
            backdrop_path: data.backdrop_path,
            cast: cast_names(data.credits),
        })
    }

    pub async fn tv_details(&self, id: u64) -> Result<MovieDetails, String> {
        let endpoint = format!("tv/{id}?append_to_response=credits");

        let data: TvDetailsResponse = self.get(&endpoint).await?;

        Ok(MovieDetails {
            id: data.id,
            title: data.name,
            original_title: data.original_name,
            overview: data.overview,
            release_date: data.first_air_date,
            genres: data.genres.into_iter().map(|g| g.name).collect(),
            runtime: data.episode_run_time.first().copied(),
            vote_average: data.vote_average,
            poster_path: data.poster_path,
            backdrop_path: data.backdrop_path,
            cast: cast_names(data.credits),
        })
    }

    /// Busca detalhes usando o endpoint correto conforme o tipo.
    pub async fn details(
        &self,
        id: u64,
        is_tv: bool,
    ) -> Result<MovieDetails, String> {
        if is_tv {
            self.tv_details(id).await
        } else {
            self.movie_details(id).await
        }
    }
}

fn cast_names(credits: Option<Credits>) -> Vec<String> {
    credits
        .map(|credits| {
            credits
                .cast
                .into_iter()
                .take(10)
                .map(|member| member.name)
                .collect()
        })
        .unwrap_or_default()
}
