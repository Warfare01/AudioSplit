//! Génère l'icône Windows `assets/icon.ico` et un aperçu `assets/icon.png`
//! à partir du dessin défini dans `src/icon.rs`.
//!
//! Lancer avec : `cargo run --example make_icon`

#[path = "../src/icon.rs"]
mod icon;

use std::fs;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let assets = Path::new("assets");
    fs::create_dir_all(assets)?;

    // Aperçu PNG 256 px.
    let big = icon::render_icon(256);
    let preview = image::RgbaImage::from_raw(big.width, big.height, big.pixels.clone())
        .expect("image de prévisualisation");
    preview.save(assets.join("icon.png"))?;

    // Fichier .ico multi-tailles (16, 32, 48, 256 px).
    let mut frames = Vec::new();
    for size in [16u32, 32, 48, 256] {
        let rgba = icon::render_icon(size);
        let image = image::RgbaImage::from_raw(rgba.width, rgba.height, rgba.pixels)
            .expect("image d'icône");
        let frame = if size >= 256 {
            image::codecs::ico::IcoFrame::as_png(
                image.as_raw(),
                size,
                size,
                image::ExtendedColorType::Rgba8,
            )?
        } else {
            image::codecs::ico::IcoFrame::with_encoded(
                image.as_raw().to_vec(),
                size,
                size,
                image::ExtendedColorType::Rgba8,
            )?
        };
        frames.push(frame);
    }
    let file = fs::File::create(assets.join("icon.ico"))?;
    let mut writer = std::io::BufWriter::new(file);
    let encoder = image::codecs::ico::IcoEncoder::new(&mut writer);
    encoder.encode_images(&frames)?;
    println!("Icône écrite dans assets/icon.ico et assets/icon.png");
    Ok(())
}
