#![allow(dead_code)]

#[path = "../tmdb.rs"]
mod tmdb;

#[path = "../tmdb_images.rs"]
mod tmdb_images;

#[tokio::main]
async fn main() {
    let client = match tmdb::TmdbClient::new() {
        Ok(client) => client,
        Err(error) => {
            eprintln!("Erro ao carregar cliente: {error}");
            return;
        }
    };

    println!("Buscando Interestelar...\n");

    match client.movie_details(157336).await {
        Ok(movie) => {
            println!("Filme: {}", movie.title);

            if let Some(path) = &movie.poster_path {
                match tmdb_images::download_image(path, movie.id, tmdb_images::ImageKind::Poster)
                    .await
                {
                    Ok(file) => println!("Pôster salvo em: {}", file.display()),
                    Err(error) => eprintln!("Erro no pôster: {error}"),
                }
            }

            if let Some(path) = &movie.backdrop_path {
                match tmdb_images::download_image(path, movie.id, tmdb_images::ImageKind::Backdrop)
                    .await
                {
                    Ok(file) => println!("Banner salvo em: {}", file.display()),
                    Err(error) => eprintln!("Erro no banner: {error}"),
                }
            }
        }
        Err(error) => eprintln!("Erro ao buscar filme: {error}"),
    }
}
