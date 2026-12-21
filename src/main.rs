//! AudioSplit — routage du son et du micro de chaque application Windows 11.
//!
//! Point d'entrée : lance l'interface, l'icône de notification et le fil audio.
//! L'option `--diagnostic` affiche l'état audio dans la console sans ouvrir de fenêtre.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod hotkey;
mod icon;
mod instance;
mod system;
mod tray;
mod ui;

use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use eframe::egui;

use audio::{Flow, Snapshot, WorkerMessage, spawn_worker};
use config::Config;

const WINDOW_TITLE: &str = "AudioSplit — Routage audio par application";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--diagnostic" || a == "--diag") {
        attach_parent_console();
        run_diagnostic();
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        attach_parent_console();
        println!("AudioSplit {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if let Err(error) = run_gui() {
        show_error_box(&format!(
            "AudioSplit n'a pas pu démarrer :\n{error}"
        ));
    }
}

/// En version publiée, l'exécutable est une application sans console
/// (`windows_subsystem = "windows"`). Pour `--diagnostic` et `--version`, on se
/// rattache à la console du terminal qui a lancé le programme afin que le
/// texte s'affiche. Sans terminal (double-clic), l'appel échoue sans effet.
fn attach_parent_console() {
    #[cfg(not(debug_assertions))]
    unsafe {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Lance l'application graphique.
fn run_gui() -> Result<(), String> {
    // Une seule copie d'AudioSplit à la fois : un second lancement ramène la
    // fenêtre existante au premier plan (même masquée dans la zone de
    // notification) puis s'arrête, sans créer un second fil audio ni une
    // seconde icône de notification.
    let _instance = match instance::acquire_single_instance() {
        instance::SingleInstanceGuard::Owner(guard) => Some(guard),
        instance::SingleInstanceGuard::AlreadyRunning => {
            instance::focus_existing_window(WINDOW_TITLE);
            return Ok(());
        }
        instance::SingleInstanceGuard::Unavailable => None,
    };

    let (config, warning) = Config::load();

    let window_icon = icon::render_icon(64);
    let icon_data = egui::IconData {
        rgba: window_icon.pixels,
        width: window_icon.width,
        height: window_icon.height,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_app_id("AudioSplit")
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([960.0, 640.0])
            .with_icon(Arc::new(icon_data)),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "AudioSplit",
        options,
        Box::new(move |cc| {
            let mut startup_issues: Vec<String> = Vec::new();
            if let Some(warning) = warning {
                startup_issues.push(warning);
            }

            // Le fil audio parle à Windows ; ses messages réveillent l'interface.
            let worker = spawn_worker(cc.egui_ctx.clone());

            // Icône de la zone de notification. En cas d'échec, la fenêtre reste utilisable.
            let tray_icon = icon::render_icon(32);
            let tray = match tray::setup(cc.egui_ctx.clone(), &tray_icon) {
                Ok(tray) => Some(tray),
                Err(error) => {
                    startup_issues.push(format!(
                        "{error} La fenêtre fonctionne quand même, mais elle ne pourra pas être masquée dans la zone de notification."
                    ));
                    None
                }
            };

            // Raccourci clavier global du panneau rapide (crochet clavier de bas
            // niveau). En cas d'échec, le panneau reste accessible par le bouton
            // « Panneau rapide » de la fenêtre principale. On retire d'abord
            // l'entrée brute clavier de winit pour que le crochet reste actif
            // quand une fenêtre d'AudioSplit a le focus.
            if !hotkey::release_keyboard_raw_input() {
                startup_issues.push(
                    "Le raccourci clavier global peut ne pas répondre quand une fenêtre d'AudioSplit est au premier plan. Cliquez sur une autre fenêtre, puis utilisez le raccourci."
                        .to_string(),
                );
            }
            let hotkeys = match hotkey::install(config.shortcut(), cc.egui_ctx.clone()) {
                Ok(hotkeys) => Some(hotkeys),
                Err(error) => {
                    startup_issues.push(error);
                    None
                }
            };

            Ok(Box::new(ui::App::new(
                cc,
                worker,
                config,
                startup_issues,
                tray,
                hotkeys,
            )))
        }),
    )
    .map_err(|error| error.to_string())
}

/// Affiche l'état audio dans la console (sans fenêtre ni modification des réglages).
fn run_diagnostic() {
    let ctx = egui::Context::default();
    let worker = spawn_worker(ctx);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut snapshot: Option<Snapshot> = None;

    let (config, _) = Config::load();
    println!("AudioSplit {} — diagnostic", env!("CARGO_PKG_VERSION"));
    println!("Build Windows : {}", audio::win::windows_build());
    println!("Fichier de réglages : {}", Config::path().display());
    println!("Raccourci du panneau rapide : {}", config.shortcut().label());
    println!("Thème : {}", config.theme.label());
    println!(
        "Lancement avec Windows : {}",
        if system::startup_enabled() {
            "activé"
        } else {
            "désactivé"
        }
    );

    while Instant::now() < deadline {
        match worker.rx.recv_timeout(Duration::from_millis(250)) {
            Ok(WorkerMessage::Snapshot(next)) => {
                snapshot = Some(next);
                break;
            }
            Ok(WorkerMessage::Notice(notice)) => {
                println!("[message] {}", notice.text);
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    let Some(snapshot) = snapshot else {
        println!("Aucune réponse du service audio.");
        return;
    };

    println!(
        "Routage par application : {}",
        if snapshot.routing_supported {
            "disponible"
        } else {
            "indisponible"
        }
    );
    if let Some(error) = &snapshot.routing_error {
        println!("  → {error}");
    }

    println!("\nSorties ({}) :", snapshot.devices.outputs.len());
    for device in &snapshot.devices.outputs {
        let default_mark = if snapshot.devices.default_output.as_deref() == Some(device.id.as_str()) {
            " [par défaut]"
        } else {
            ""
        };
        let volume = match device.volume {
            Some(percent) if device.muted => format!(" · volume {percent} % (muet)"),
            Some(percent) => format!(" · volume {percent} %"),
            None => String::new(),
        };
        println!("  - {}{default_mark}{volume}  {}", device.name, device.id);
    }
    println!("\nEntrées ({}) :", snapshot.devices.inputs.len());
    for device in &snapshot.devices.inputs {
        let default_mark = if snapshot.devices.default_input.as_deref() == Some(device.id.as_str()) {
            " [par défaut]"
        } else {
            ""
        };
        println!("  - {}{default_mark}  {}", device.name, device.id);
    }

    println!("\nApplications détectées ({}) :", snapshot.apps.len());
    for app in &snapshot.apps {
        let mut flags = Vec::new();
        if app.is_playing() {
            flags.push("son".to_string());
        }
        if app.is_recording() {
            flags.push("micro".to_string());
        }
        let route_label = |flow: Flow, route: Option<&str>| match route {
            None => "par défaut".to_string(),
            Some(id) => match snapshot.devices.find(flow, id) {
                Some(device) => device.name.clone(),
                None => format!("introuvable ({id})"),
            },
        };
        let shown_label = |flow: Flow| {
            let text = route_label(flow, app.shown_route(flow));
            if app.pending_for(flow).is_some() {
                format!("{text} (en attente de lecture)")
            } else {
                text
            }
        };
        let volume = match app.volume {
            Some(percent) if app.muted => format!("volume {percent} % (muet)"),
            Some(percent) => format!("volume {percent} %"),
            None => "volume non réglable".to_string(),
        };
        println!(
            "  - {} ({}) [{}] — sortie : {} · micro : {} · {} · pids sortie {:?} / entrée {:?} / processus {:?}",
            app.info.name,
            app.info.exe,
            flags.join(" + "),
            shown_label(Flow::Output),
            shown_label(Flow::Input),
            volume,
            app.output_pids,
            app.input_pids,
            app.pids
        );
    }
    if snapshot.apps.is_empty() {
        println!("  (aucune application ouverte ni active en ce moment)");
    }
}

/// Boîte de dialogue d'erreur native, utile quand la console est masquée.
fn show_error_box(message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let text = audio::win::to_wide(message);
    let caption = audio::win::to_wide("AudioSplit");
    let style = windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONERROR.0);
    unsafe {
        MessageBoxW(
            None,
            audio::win::pcwstr(&text),
            audio::win::pcwstr(&caption),
            style,
        );
    }
}
