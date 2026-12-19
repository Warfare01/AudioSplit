//! Ressources Windows de l'exécutable : icône, informations de version, manifeste.
//! Les ressources sont ajoutées seulement si `assets/icon.ico` existe.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if !Path::new("assets/icon.ico").exists() {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("FileDescription", "AudioSplit — routage audio par application");
    res.set("ProductName", "AudioSplit");
    res.set("FileVersion", "2.2.0.0");
    res.set("ProductVersion", "2.2.0.0");
    res.set("LegalCopyright", "AudioSplit");
    res.set("OriginalFilename", "audiosplit.exe");
    if let Err(error) = res.compile() {
        eprintln!("Avertissement : impossible d'ajouter les ressources Windows : {error}");
    }
}
