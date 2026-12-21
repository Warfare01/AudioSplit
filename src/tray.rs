//! Icône de la zone de notification (zone système) et menu contextuel.
//!
//! L'icône reste visible quand la fenêtre est fermée : l'application continue
//! de router les applications et d'appliquer le profil actif. Un clic gauche
//! rouvre la fenêtre ; le menu propose « Ouvrir AudioSplit » et « Quitter ».

use std::thread;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::audio::IconRgba;

const MENU_SHOW: &str = "audiosplit.show";
const MENU_QUIT: &str = "audiosplit.quit";

/// Icône de notification vivante. Doit être conservée tant que l'application tourne.
pub struct Tray {
    _icon: TrayIcon,
}

/// Crée l'icône de notification et démarre les fils qui écoutent ses événements.
///
/// À appeler sur le fil principal, une fois la boucle d'événements démarrée
/// (dans le créateur de l'application eframe).
pub fn setup(ctx: egui::Context, icon: &IconRgba) -> Result<Tray, String> {
    let tray_icon = tray_icon::Icon::from_rgba(icon.pixels.clone(), icon.width, icon.height)
        .map_err(|error| format!("Impossible de préparer l'icône de la zone de notification : {error}"))?;

    let show = MenuItem::with_id(MENU_SHOW, "Ouvrir AudioSplit", true, None);
    let quit = MenuItem::with_id(MENU_QUIT, "Quitter AudioSplit", true, None);
    let separator = PredefinedMenuItem::separator();
    let menu = Menu::with_items(&[&show, &separator, &quit])
        .map_err(|error| format!("Impossible de créer le menu de la zone de notification : {error}"))?;

    let tray = TrayIconBuilder::new()
        .with_id("audiosplit")
        .with_tooltip("AudioSplit — routage audio par application")
        .with_icon(tray_icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|error| format!("Impossible d'afficher l'icône dans la zone de notification : {error}"))?;

    // Menu contextuel : « Ouvrir » ramène la fenêtre, « Quitter » ferme tout.
    // Le menu est créé sur ce fil système : les événements arrivent dans un canal.
    let ctx_menu = ctx.clone();
    let _ = thread::Builder::new()
        .name("tray-menu".to_string())
        .spawn(move || {
            while let Ok(event) = MenuEvent::receiver().recv() {
                if event.id.0 == MENU_SHOW {
                    show_window(&ctx_menu);
                } else if event.id.0 == MENU_QUIT {
                    // Remet le routage audio de Windows dans son état d'origine
                    // (applications et appareils par défaut) avant de quitter,
                    // même si la fenêtre est masquée. Les profils et les autres
                    // réglages sont déjà enregistrés dans config.toml.
                    crate::audio::restore::restore_on_exit();
                    std::process::exit(0);
                }
            }
        });

    // Clic gauche ou double-clic sur l'icône : rouvrir la fenêtre.
    let ctx_click = ctx;
    let _ = thread::Builder::new()
        .name("tray-click".to_string())
        .spawn(move || {
            while let Ok(event) = TrayIconEvent::receiver().recv() {
                let open = match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => true,
                    TrayIconEvent::DoubleClick { .. } => true,
                    _ => false,
                };
                if open {
                    show_window(&ctx_click);
                }
            }
        });

    Ok(Tray { _icon: tray })
}

/// Demande à eframe de réafficher, restaurer et mettre au premier plan la fenêtre
/// principale (même si le panneau rapide a le focus).
pub fn show_window(ctx: &egui::Context) {
    use egui::ViewportId;
    ctx.send_viewport_cmd_to(ViewportId::ROOT, egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd_to(ViewportId::ROOT, egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(ViewportId::ROOT, egui::ViewportCommand::Focus);
}
