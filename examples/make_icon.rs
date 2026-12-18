//! Génère l'icône Windows `assets/icon.ico` et un aperçu `assets/icon.png`
//! à partir du dessin défini dans `src/icon.rs`.
//!
//! Lancer avec : `cargo run --example make_icon`
//!
//! Le fichier `.ico` contient neuf tailles, chacune encodée en image BMP
//! (DIB 32 bits + masque de transparence). C'est le format attendu par
//! Windows et par NSIS pour l'exécutable, les raccourcis, la barre des tâches
//! et l'installateur.

#[path = "../src/icon.rs"]
mod icon;

use std::fs;
use std::path::Path;

/// Tailles présentes dans le fichier `.ico` : barre de titre, barre des
/// tâches (toutes résolutions d'écran), raccourcis du Bureau, grande icône.
const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let assets = Path::new("assets");
    fs::create_dir_all(assets)?;

    // Aperçu PNG 256 px.
    let big = icon::render_icon(256);
    let preview = image::RgbaImage::from_raw(big.width, big.height, big.pixels.clone())
        .expect("image de prévisualisation");
    preview.save(assets.join("icon.png"))?;

    // Fichier .ico multi-tailles.
    let frames: Vec<Vec<u8>> = SIZES.iter().map(|&size| encode_frame(size)).collect();
    let ico = build_ico(&SIZES, &frames);

    // Contrôle : structure de chaque taille, puis lecture par un décodeur ICO.
    check_ico(&ico, &SIZES)?;
    let decoded = image::load_from_memory_with_format(&ico, image::ImageFormat::Ico)?;
    if decoded.width() != 256 || decoded.height() != 256 {
        return Err("le contrôle de l'icône a échoué : taille inattendue".into());
    }

    fs::write(assets.join("icon.ico"), ico)?;
    println!(
        "Icône écrite dans assets/icon.ico ({} tailles) et assets/icon.png",
        SIZES.len()
    );
    Ok(())
}

/// Encode une image au format DIB 32 bits utilisé dans les fichiers `.ico` :
/// en-tête BITMAPINFOHEADER, pixels BGRA de bas en haut, puis masque AND
/// (1 bit par pixel, 1 = transparent).
fn encode_frame(size: u32) -> Vec<u8> {
    let rgba = icon::render_icon(size);
    let n = size as usize;
    let mask_stride = ((size + 31) / 32 * 4) as usize;
    let xor_size = n * n * 4;

    let mut out = Vec::with_capacity(40 + xor_size + mask_stride * n);
    // BITMAPINFOHEADER
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // hauteur doublée : XOR + AND
    out.extend_from_slice(&1u16.to_le_bytes()); // plans
    out.extend_from_slice(&32u16.to_le_bytes()); // bits par pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // compression BI_RGB
    out.extend_from_slice(&(xor_size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]); // résolution et couleurs : sans objet

    // Pixels : lignes de bas en haut, octets B, G, R, A (alpha non prémultiplié).
    for y in (0..n).rev() {
        for x in 0..n {
            let i = (y * n + x) * 4;
            out.push(rgba.pixels[i + 2]);
            out.push(rgba.pixels[i + 1]);
            out.push(rgba.pixels[i]);
            out.push(rgba.pixels[i + 3]);
        }
    }

    // Masque AND : lignes de bas en haut, bits les plus à gauche en premier.
    let mask_start = out.len();
    out.resize(mask_start + mask_stride * n, 0);
    for y in 0..n {
        let row = mask_start + (n - 1 - y) * mask_stride;
        for x in 0..n {
            let alpha = rgba.pixels[(y * n + x) * 4 + 3];
            if alpha < 128 {
                out[row + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    out
}

/// Vérifie la structure du fichier `.ico` produit : en-tête, répertoire et
/// image BMP de chaque taille. Ce contrôle aurait refusé l'ancien fichier, dont
/// les petites tailles contenaient des pixels bruts illisibles par Windows.
fn check_ico(ico: &[u8], sizes: &[u32]) -> Result<(), String> {
    fn u16_at(data: &[u8], o: usize) -> u16 {
        u16::from_le_bytes([data[o], data[o + 1]])
    }
    fn u32_at(data: &[u8], o: usize) -> u32 {
        u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
    }
    fn i32_at(data: &[u8], o: usize) -> i32 {
        i32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
    }

    if ico.len() < 6 || u16_at(ico, 0) != 0 || u16_at(ico, 2) != 1 {
        return Err("en-tête ICO invalide".into());
    }
    if usize::from(u16_at(ico, 4)) != sizes.len() {
        return Err("nombre d'images ICO inattendu".into());
    }
    for (i, &size) in sizes.iter().enumerate() {
        let entry = 6 + 16 * i;
        if entry + 16 > ico.len() {
            return Err(format!("répertoire ICO tronqué ({size} px)"));
        }
        let dim = if size >= 256 { 0 } else { size as u8 }; // 0 signifie 256
        let mask_stride = (size + 31) / 32 * 4;
        let pixels_len = size * size * 4;
        let expected_len = 40 + pixels_len + mask_stride * size;
        let offset = u32_at(ico, entry + 12) as usize;
        let length = u32_at(ico, entry + 8) as usize;
        let entry_ok = ico[entry] == dim
            && ico[entry + 1] == dim
            && u16_at(ico, entry + 4) == 1
            && u16_at(ico, entry + 6) == 32
            && length == expected_len as usize
            && offset + length <= ico.len();
        if !entry_ok {
            return Err(format!("entrée ICO invalide ({size} px)"));
        }
        let header_ok = u32_at(ico, offset) == 40
            && i32_at(ico, offset + 4) == size as i32
            && i32_at(ico, offset + 8) == (size * 2) as i32
            && u16_at(ico, offset + 12) == 1
            && u16_at(ico, offset + 14) == 32
            && u32_at(ico, offset + 16) == 0
            && u32_at(ico, offset + 20) as usize == pixels_len as usize;
        if !header_ok {
            return Err(format!("image BMP invalide ({size} px)"));
        }
    }
    Ok(())
}

/// Assemble un fichier `.ico` : en-tête, répertoire des images, puis images.
fn build_ico(sizes: &[u32], frames: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // réservé
    out.extend_from_slice(&1u16.to_le_bytes()); // type 1 = icône
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());

    let mut offset = 6 + 16 * frames.len() as u32;
    for (&size, frame) in sizes.iter().zip(frames) {
        let dim = if size >= 256 { 0u8 } else { size as u8 }; // 0 signifie 256
        out.push(dim); // largeur
        out.push(dim); // hauteur
        out.push(0); // nombre de couleurs (0 = sans palette)
        out.push(0); // réservé
        out.extend_from_slice(&1u16.to_le_bytes()); // plans
        out.extend_from_slice(&32u16.to_le_bytes()); // bits par pixel
        out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += frame.len() as u32;
    }
    for frame in frames {
        out.extend_from_slice(frame);
    }
    out
}
