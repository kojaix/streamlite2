use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct ImageCache {
    textures: HashMap<PathBuf, egui::TextureHandle>,
}

/// Imagens embutidas no binário. Isso evita depender do diretório de trabalho
/// (antes, "assets/..." só funcionava se o app fosse iniciado de dentro de app/).
pub fn embedded_bytes(key: &str) -> Option<&'static [u8]> {
    Some(match key {
        "banner" => include_bytes!("../assets/backdrops/horizontes_distantes.jpg"),
        "banner_fantasia" => include_bytes!("../assets/backdrops/banner_fantasia.jpg"),
        "poster_mundos_paralelos" => include_bytes!("../assets/posters/mundos_paralelos.jpg"),
        "poster_floresta_encantada" => include_bytes!("../assets/posters/floresta_encantada.jpg"),
        "poster_ultimo_segredo" => include_bytes!("../assets/posters/ultimo_segredo.jpg"),
        "poster_almas_guerreiras" => include_bytes!("../assets/posters/almas_guerreiras.jpg"),
        "poster_robo_amigo" => include_bytes!("../assets/posters/robo_amigo.jpg"),
        _ => return None,
    })
}

impl ImageCache {
    pub fn load(
        &mut self,
        ctx: &egui::Context,
        path: impl AsRef<Path>,
    ) -> Option<&egui::TextureHandle> {
        let path = path.as_ref().to_path_buf();

        if !self.textures.contains_key(&path) {
            let image = image::open(&path).ok()?;

            self.insert(ctx, path.clone(), image);
        }

        self.textures.get(&path)
    }

    /// Carrega uma das imagens embutidas (ver `embedded_bytes`).
    pub fn load_embedded(&mut self, ctx: &egui::Context, key: &str) -> Option<&egui::TextureHandle> {
        let path = PathBuf::from(format!("embedded://{key}"));

        if !self.textures.contains_key(&path) {
            let bytes = embedded_bytes(key)?;
            let image = image::load_from_memory(bytes).ok()?;

            self.insert(ctx, path.clone(), image);
        }

        self.textures.get(&path)
    }

    fn insert(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        image: image::DynamicImage,
    ) {
        let rgba = image.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());

        let texture = ctx.load_texture(
            path.to_string_lossy(),
            color_image,
            egui::TextureOptions::LINEAR,
        );

        self.textures.insert(path, texture);
    }
}
