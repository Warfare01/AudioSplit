//! Interface graphique : fenêtre unique avec barre latérale, tableau de bord,
//! profils et aide.

pub mod dashboard;
pub mod help;
pub mod panel;
pub mod profiles;
pub mod settings;
pub mod theme;
pub(crate) mod theme_watch;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{
    Align, Color32, Frame, Layout, Margin, RichText, Sense, Stroke, TextureHandle, Ui, vec2,
};

use crate::audio::{
    AppAudio, Command, Flow, Notice, NoticeLevel, RouteWant, Snapshot, Worker, WorkerMessage,
};
use crate::config::{Config, Profile, ProfileApp, ThemeChoice};
use crate::hotkey::{HotkeyEvent, Hotkeys, Shortcut};
use crate::icon;
use crate::tray::Tray;

pub const APP_NAME: &str = "AudioSplit";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Pages de la fenêtre principale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Profiles,
    Help,
    Settings,
}

/// Action demandée dans le contrôle du raccourci du panneau (bloc du menu ou
/// carte du panneau rapide).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShortcutAction {
    None,
    Begin,
    Cancel,
    Reset,
}

/// Message éphémère affiché en bas à droite de la fenêtre.
pub struct Toast {
    pub level: NoticeLevel,
    pub text: String,
    pub created: Instant,
}

impl Toast {
    fn ttl(&self) -> Duration {
        match self.level {
            NoticeLevel::Error => Duration::from_secs(11),
            _ => Duration::from_secs(6),
        }
    }
}

/// Volume ou état muet choisi à la main, affiché en attendant que le fil audio
/// confirme le réglage (évite un retour en arrière pendant un glissement).
#[derive(Clone, Copy)]
pub(crate) struct DeviceDraft {
    pub volume: Option<u8>,
    pub muted: Option<bool>,
    pub at: Instant,
}

/// Volume ou état muet d'une application choisi à la main, affiché en
/// attendant que le fil audio confirme le réglage.
#[derive(Clone, Copy)]
pub(crate) struct AppVolumeDraft {
    pub volume: Option<u8>,
    pub muted: Option<bool>,
    pub at: Instant,
}

/// État complet de l'interface.
pub struct App {
    pub(crate) worker_tx: Sender<Command>,
    pub(crate) worker_rx: Receiver<WorkerMessage>,
    pub(crate) snapshot: Snapshot,
    pub(crate) config: Config,
    pub(crate) page: Page,
    pub(crate) textures: HashMap<String, TextureHandle>,
    pub(crate) brand_texture: Option<TextureHandle>,
    pub(crate) toasts: Vec<Toast>,
    pub(crate) profile_name_input: String,
    pub(crate) confirm_delete: Option<String>,
    pub(crate) config_path: String,
    pub(crate) device_drafts: HashMap<String, DeviceDraft>,
    pub(crate) app_drafts: HashMap<String, AppVolumeDraft>,
    /// Raccourci clavier global (absent si Windows a refusé le crochet clavier).
    pub(crate) hotkeys: Option<Hotkeys>,
    /// Vrai quand le panneau rapide de droite doit être affiché.
    pub(crate) panel_visible: bool,
    /// Vrai pendant l'attente d'un nouveau raccourci clavier.
    pub(crate) shortcut_capture: bool,
    /// Vrai si Windows lance AudioSplit à l'ouverture de la session.
    pub(crate) startup_enabled: bool,
    /// Vrai si la valeur de démarrage pointe vers l'exécutable courant.
    pub(crate) startup_matches_exe: bool,
    /// Surveillance du thème clair/sombre de Windows (mode Système), en fil de fond.
    pub(crate) theme_watch: theme_watch::ThemeWatch,
    /// Horloge d'activité : sert à libérer la mémoire résidente au repos.
    pub(crate) idle: Arc<crate::system::IdleClock>,
    pub(crate) _tray: Option<Tray>,
}

impl App {
    /// Construit l'application. Le fil audio tourne déjà et enverra sa première photo.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        worker: Worker,
        config: Config,
        startup_issues: Vec<String>,
        tray: Option<Tray>,
        hotkeys: Option<Hotkeys>,
    ) -> Self {
        let dark = config.theme.resolve_dark();
        theme::set_dark(dark);
        theme::install(&cc.egui_ctx);

        let brand = icon::render_icon(96);
        let brand_texture = Some(cc.egui_ctx.load_texture(
            "audiosplit-brand",
            egui::ColorImage::from_rgba_unmultiplied(
                [brand.width as usize, brand.height as usize],
                &brand.pixels,
            ),
            egui::TextureOptions::LINEAR,
        ));

        let startup_enabled = crate::system::startup_enabled();
        let startup_matches_exe =
            startup_enabled && crate::system::startup_points_to_current_exe();
        let idle = Arc::new(crate::system::IdleClock::new());
        crate::system::spawn_idle_trimmer(idle.clone());
        let theme_watch = theme_watch::ThemeWatch::start(
            cc.egui_ctx.clone(),
            config.theme == ThemeChoice::System,
        );
        let mut app = Self {
            worker_tx: worker.tx,
            worker_rx: worker.rx,
            snapshot: Snapshot::default(),
            config,
            page: Page::Dashboard,
            textures: HashMap::new(),
            brand_texture,
            toasts: Vec::new(),
            profile_name_input: String::new(),
            confirm_delete: None,
            config_path: Config::path().display().to_string(),
            device_drafts: HashMap::new(),
            app_drafts: HashMap::new(),
            hotkeys,
            panel_visible: false,
            shortcut_capture: false,
            startup_enabled,
            startup_matches_exe,
            theme_watch,
            idle,
            _tray: tray,
        };

        for issue in startup_issues {
            app.push_toast(Notice::error(issue));
        }

        // Si un profil était actif à la dernière fermeture, il reprend son rôle :
        // les appareils par défaut mémorisés sont rétablis (ils ont été remis
        // dans leur état d'origine à la fermeture précédente) et les
        // applications listées sont routées dès qu'elles démarrent.
        if let Some(name) = app.config.active_profile.clone() {
            match app.config.profile(&name) {
                Some(profile) => {
                    for (flow, saved) in [
                        (Flow::Output, profile.default_output.clone()),
                        (Flow::Input, profile.default_input.clone()),
                    ] {
                        if let Some(device_id) = saved {
                            app.send(Command::SetDefaultDevice { flow, device_id });
                        }
                    }
                    let wants = profile_wants(profile);
                    app.send(Command::SetProfileWants {
                        profile: Some(profile.name.clone()),
                        wants: Some(wants),
                    });
                }
                None => {
                    app.config.active_profile = None;
                    let _ = app.config.save();
                }
            }
        }

        app
    }

    // -----------------------------------------------------------------------
    // Actions
    // -----------------------------------------------------------------------

    pub(crate) fn send(&self, command: Command) {
        let _ = self.worker_tx.send(command);
    }

    pub(crate) fn refresh(&self) {
        self.send(Command::Refresh);
    }

    pub(crate) fn push_toast(&mut self, notice: Notice) {
        // Un message identique déjà affiché est prolongé au lieu d'être
        // empilé (par exemple la même erreur pendant un glissement de curseur).
        if let Some(existing) = self
            .toasts
            .iter_mut()
            .find(|toast| toast.level == notice.level && toast.text == notice.text)
        {
            existing.created = Instant::now();
            return;
        }
        self.toasts.push(Toast {
            level: notice.level,
            text: notice.text,
            created: Instant::now(),
        });
        // On garde les quatre messages les plus récents.
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub(crate) fn save_config(&mut self) -> bool {
        match self.config.save() {
            Ok(()) => true,
            Err(error) => {
                self.push_toast(Notice::error(error));
                false
            }
        }
    }

    fn handle_worker_messages(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.worker_rx.try_recv() {
            match message {
                WorkerMessage::Snapshot(snapshot) => {
                    self.snapshot = snapshot;
                    self.prune_device_drafts();
                    self.prune_app_drafts();
                    self.ensure_app_textures(ctx);
                }
                WorkerMessage::Notice(notice) => self.push_toast(notice),
            }
        }
    }

    fn ensure_app_textures(&mut self, ctx: &egui::Context) {
        // Libère les icônes des applications qui ne sont plus listées.
        let apps = &self.snapshot.apps;
        self.textures
            .retain(|key, _| apps.iter().any(|app| app.info.key == *key));
        for app in apps {
            let key = &app.info.key;
            if self.textures.contains_key(key) {
                continue;
            }
            if let Some(icon) = &app.info.icon {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.pixels,
                );
                let texture = ctx.load_texture(
                    format!("app-icon:{key}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.textures.insert(key.clone(), texture);
            }
        }
    }

    /// Changement manuel de la sortie ou du micro d'une application.
    pub(crate) fn on_app_route_change(
        &mut self,
        key: &str,
        flow: Flow,
        device: Option<String>,
    ) {
        self.send(Command::SetAppRoute {
            key: key.to_string(),
            flow,
            device,
        });
        // Un réglage manuel désactive le profil actif pour que le veilleur ne
        // réapplique pas l'ancien choix à la prochaine lecture.
        if let Some(active) = self.config.active_profile.take() {
            self.send(Command::SetProfileWants {
                profile: None,
                wants: None,
            });
            self.save_config();
            self.push_toast(Notice::info(format!(
                "Profil « {active} » désactivé : vous avez modifié un réglage à la main."
            )));
        }
    }

    pub(crate) fn on_default_device_change(&mut self, flow: Flow, device_id: String) {
        self.send(Command::SetDefaultDevice { flow, device_id });
    }

    /// Retire les valeurs en attente quand le fil audio a traité la commande
    /// (réglage appliqué ou refusé), quand la photo les confirme déjà, ou
    /// après un délai de sécurité.
    fn prune_device_drafts(&mut self) {
        let now = Instant::now();
        let updated_at = self.snapshot.updated_at;
        let outputs = &self.snapshot.devices.outputs;
        self.device_drafts.retain(|id, draft| {
            if now.duration_since(draft.at) > Duration::from_millis(1500) {
                return false;
            }
            let Some(device) = outputs.iter().find(|d| d.id.eq_ignore_ascii_case(id)) else {
                return false;
            };
            // Une photo postérieure à la demande signifie que le fil audio a
            // traité la commande : la valeur de la photo fait foi.
            if updated_at.map(|at| at > draft.at).unwrap_or(false) {
                return false;
            }
            // Sécurité : une photo qui porte déjà la valeur demandée confirme
            // aussi le réglage.
            let volume_ok = draft
                .volume
                .is_none_or(|value| device.volume == Some(value));
            let muted_ok = draft.muted.is_none_or(|muted| device.muted == muted);
            !(volume_ok && muted_ok)
        });
    }

    /// Prépare la valeur en attente d'un appareil et horodate la demande.
    fn pending_device(&mut self, device_id: &str) -> &mut DeviceDraft {
        let now = Instant::now();
        let draft = self
            .device_drafts
            .entry(device_id.to_string())
            .or_insert(DeviceDraft {
                volume: None,
                muted: None,
                at: now,
            });
        draft.at = now;
        draft
    }

    /// Changement manuel du volume d'une sortie (curseur du tableau de bord).
    /// Un réglage de volume ne désactive pas le profil actif : il ne fait pas
    /// partie des profils.
    pub(crate) fn on_device_volume_change(&mut self, device_id: &str, percent: u8) {
        let percent = percent.min(100);
        self.pending_device(device_id).volume = Some(percent);
        self.send(Command::SetDeviceVolume {
            device_id: device_id.to_string(),
            percent,
        });
    }

    /// Coupure ou réactivation du son d'une sortie.
    pub(crate) fn on_device_mute_toggle(&mut self, device_id: &str, muted: bool) {
        self.pending_device(device_id).muted = Some(muted);
        self.send(Command::SetDeviceMuted {
            device_id: device_id.to_string(),
            muted,
        });
    }

    /// Retire les valeurs en attente d'une application quand le fil audio a
    /// traité la commande, quand la photo les confirme déjà, ou après un délai
    /// de sécurité.
    fn prune_app_drafts(&mut self) {
        let now = Instant::now();
        let updated_at = self.snapshot.updated_at;
        let apps = &self.snapshot.apps;
        self.app_drafts.retain(|key, draft| {
            if now.duration_since(draft.at) > Duration::from_millis(1500) {
                return false;
            }
            let Some(app) = apps
                .iter()
                .find(|app| app.info.key.eq_ignore_ascii_case(key))
            else {
                return false;
            };
            if updated_at.map(|at| at > draft.at).unwrap_or(false) {
                return false;
            }
            let volume_ok = draft
                .volume
                .is_none_or(|value| app.volume == Some(value));
            let muted_ok = draft.muted.is_none_or(|muted| app.muted == muted);
            !(volume_ok && muted_ok)
        });
    }

    /// Prépare la valeur en attente d'une application et horodate la demande.
    fn pending_app(&mut self, key: &str) -> &mut AppVolumeDraft {
        let now = Instant::now();
        let draft = self
            .app_drafts
            .entry(key.to_string())
            .or_insert(AppVolumeDraft {
                volume: None,
                muted: None,
                at: now,
            });
        draft.at = now;
        draft
    }

    /// Volume et état muet affichés pour une application : la valeur en attente
    /// (choisie à la main) est prioritaire sur la photo du fil audio.
    pub(crate) fn app_volume_state(&self, app: &AppAudio) -> (Option<u8>, bool) {
        let draft = self.app_drafts.get(&app.info.key);
        let volume = draft.and_then(|d| d.volume).or(app.volume);
        let muted = draft.and_then(|d| d.muted).unwrap_or(app.muted);
        (volume, muted)
    }

    /// Changement manuel du volume d'une application (curseur du tableau de
    /// bord ou du panneau rapide). Comme le volume des sorties, il ne fait pas
    /// partie des profils et ne désactive pas le profil actif.
    pub(crate) fn on_app_volume_change(&mut self, key: &str, percent: u8) {
        let percent = percent.min(100);
        self.pending_app(key).volume = Some(percent);
        self.send(Command::SetAppVolume {
            key: key.to_string(),
            percent,
        });
    }

    /// Coupure ou réactivation du son d'une application.
    pub(crate) fn on_app_mute_toggle(&mut self, key: &str, muted: bool) {
        self.pending_app(key).muted = Some(muted);
        self.send(Command::SetAppMuted {
            key: key.to_string(),
            muted,
        });
    }

    // -----------------------------------------------------------------------
    // Panneau rapide et raccourci clavier global
    // -----------------------------------------------------------------------

    /// Raccourci actuellement enregistré dans les réglages.
    pub(crate) fn current_shortcut(&self) -> Shortcut {
        self.config.shortcut()
    }

    /// Traite les événements du crochet clavier : bascule du panneau, capture
    /// d'un nouveau raccourci.
    fn handle_hotkey_events(&mut self, ctx: &egui::Context) {
        let Some(hotkeys) = &self.hotkeys else {
            return;
        };
        let events = hotkeys.drain();
        for event in events {
            match event {
                HotkeyEvent::Toggle => self.toggle_quick_panel(ctx),
                HotkeyEvent::Captured(shortcut) => self.apply_shortcut_change(shortcut),
                HotkeyEvent::CaptureInvalid(message) => {
                    self.push_toast(Notice::error(message));
                }
                HotkeyEvent::CaptureCancelled => {
                    self.shortcut_capture = false;
                    self.push_toast(Notice::info("Modification du raccourci annulée."));
                }
            }
        }
    }

    pub(crate) fn toggle_quick_panel(&mut self, ctx: &egui::Context) {
        if self.panel_visible {
            self.hide_quick_panel(ctx);
        } else {
            self.show_quick_panel(ctx);
        }
    }

    pub(crate) fn show_quick_panel(&mut self, ctx: &egui::Context) {
        // Le panneau ne prend pas le focus clavier à l'ouverture : la frappe
        // en cours dans une autre application continue normalement. Un clic
        // dans le panneau l'active.
        self.panel_visible = true;
        self.idle.touch();
        // Si la fenêtre principale est masquée (zone de notification), une
        // image complète est nécessaire pour créer la fenêtre du panneau.
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
    }

    pub(crate) fn hide_quick_panel(&mut self, ctx: &egui::Context) {
        self.cancel_shortcut_capture();
        self.panel_visible = false;
        ctx.request_repaint_of(egui::ViewportId::ROOT);
        ctx.request_repaint();
    }

    /// Passe le crochet clavier en mode capture : le prochain raccourci
    /// composé par l'utilisateur devient le raccourci du panneau.
    pub(crate) fn begin_shortcut_capture(&mut self) {
        let Some(hotkeys) = &self.hotkeys else {
            self.push_toast(Notice::error(
                "Le raccourci clavier global n'est pas disponible sur ce système.",
            ));
            return;
        };
        hotkeys.start_capture();
        self.shortcut_capture = true;
    }

    /// Annule la capture en cours (bouton Annuler, fermeture du panneau).
    pub(crate) fn cancel_shortcut_capture(&mut self) {
        if !self.shortcut_capture {
            return;
        }
        if let Some(hotkeys) = &self.hotkeys {
            hotkeys.cancel_capture();
        }
        self.shortcut_capture = false;
    }

    /// Enregistre et applique un nouveau raccourci du panneau rapide.
    pub(crate) fn apply_shortcut_change(&mut self, shortcut: Shortcut) {
        if let Err(message) = shortcut.validate() {
            self.push_toast(Notice::error(message));
            return;
        }
        let previous = self.current_shortcut();
        self.config.set_shortcut(&shortcut);
        if let Some(hotkeys) = &self.hotkeys {
            hotkeys.set_shortcut(&shortcut);
        }
        self.shortcut_capture = false;
        if self.save_config() {
            let label = shortcut.label();
            if shortcut != previous {
                self.push_toast(Notice::success(format!(
                    "Raccourci du panneau : {label}."
                )));
            } else {
                self.push_toast(Notice::info(format!("Le raccourci reste {label}.")));
            }
        }
    }

    /// Exécute l'action choisie dans le contrôle du raccourci (menu ou panneau).
    pub(crate) fn run_shortcut_action(&mut self, action: ShortcutAction) {
        match action {
            ShortcutAction::None => {}
            ShortcutAction::Begin => self.begin_shortcut_capture(),
            ShortcutAction::Cancel => self.cancel_shortcut_capture(),
            ShortcutAction::Reset => self.apply_shortcut_change(Shortcut::default()),
        }
    }

    /// Enregistre les réglages actuels sous un nouveau nom de profil.
    pub(crate) fn save_current_as_profile(&mut self) {
        let name = self.profile_name_input.trim().to_string();
        if let Some(error) = self.config.validate_new_profile_name(&name) {
            self.push_toast(Notice::error(error));
            return;
        }
        if self.snapshot.apps.is_empty() {
            self.push_toast(Notice::error(
                "Aucune application détectée. Ouvrez vos applications, réglez leur sortie ou leur micro, puis enregistrez le profil.",
            ));
            return;
        }
        let apps: Vec<ProfileApp> = self
            .snapshot
            .apps
            .iter()
            .map(|app| ProfileApp {
                exe: app.info.key.clone(),
                display_name: app.info.name.clone(),
                output: app.shown_route(Flow::Output).map(str::to_string),
                input: app.shown_route(Flow::Input).map(str::to_string),
            })
            .collect();
        let count = apps.len();
        let profile = Profile {
            name: name.clone(),
            default_output: self.snapshot.devices.default_output.clone(),
            default_input: self.snapshot.devices.default_input.clone(),
            apps,
        };
        self.config.profiles.push(profile);
        if self.save_config() {
            self.profile_name_input.clear();
            self.push_toast(Notice::success(format!(
                "Profil « {name} » enregistré ({count} application(s)). Cliquez sur « Appliquer » pour l'activer."
            )));
        }
    }

    /// Applique un profil : appareils par défaut mémorisés, puis routage de
    /// chaque application (immédiatement si elle tourne, à son démarrage sinon).
    pub(crate) fn apply_profile(&mut self, name: &str) {
        let Some(profile) = self.config.profile(name).cloned() else {
            return;
        };
        for (flow, saved) in [
            (Flow::Output, profile.default_output.clone()),
            (Flow::Input, profile.default_input.clone()),
        ] {
            let Some(device_id) = saved else {
                continue;
            };
            if self.snapshot.devices.find(flow, &device_id).is_none() {
                let label = match flow {
                    Flow::Output => "la sortie par défaut enregistrée est introuvable (appareil débranché ?).",
                    Flow::Input => "le micro par défaut enregistré est introuvable (appareil débranché ?).",
                };
                self.push_toast(Notice::error(format!(
                    "Profil « {} » : {label} Rebranchez l'appareil, puis réappliquez le profil.",
                    profile.name
                )));
                continue;
            }
            let already_default = self
                .snapshot
                .devices
                .default_id(flow)
                .map(|current| current.eq_ignore_ascii_case(&device_id))
                .unwrap_or(false);
            if !already_default {
                self.send(Command::SetDefaultDevice { flow, device_id });
            }
        }

        self.config.active_profile = Some(profile.name.clone());
        self.save_config();
        let wants = profile_wants(&profile);
        self.send(Command::SetProfileWants {
            profile: Some(profile.name.clone()),
            wants: Some(wants),
        });
    }

    pub(crate) fn deactivate_profile(&mut self) {
        if let Some(active) = self.config.active_profile.take() {
            self.save_config();
            self.send(Command::SetProfileWants {
                profile: None,
                wants: None,
            });
            self.push_toast(Notice::info(format!(
                "Profil « {active} » désactivé. Chaque application garde son réglage actuel."
            )));
        }
    }

    /// Supprime le profil en attente de confirmation.
    pub(crate) fn confirm_delete_profile(&mut self) {
        let Some(name) = self.confirm_delete.take() else {
            return;
        };
        let was_active = self
            .config
            .active_profile
            .as_deref()
            .map(|active| active.eq_ignore_ascii_case(&name))
            .unwrap_or(false);
        self.config
            .profiles
            .retain(|profile| !profile.name.eq_ignore_ascii_case(&name));
        if was_active {
            self.config.active_profile = None;
            self.send(Command::SetProfileWants {
                profile: None,
                wants: None,
            });
        }
        if self.save_config() {
            self.push_toast(Notice::success(format!("Profil « {name} » supprimé.")));
        }
    }

    // -----------------------------------------------------------------------
    // Structure de la fenêtre
    // -----------------------------------------------------------------------

    /// Bloc « Raccourci du panneau » du menu : montre le raccourci actuel et
    /// permet d'en choisir un autre sans ouvrir le panneau rapide.
    fn sidebar_shortcut_card(&mut self, ui: &mut Ui) {
        let shortcut = self.current_shortcut();
        let default = Shortcut::default();
        let capturing = self.shortcut_capture;
        let hook_available = self.hotkeys.is_some();
        let mut action = ShortcutAction::None;

        Frame::NONE
            .fill(theme::sidebar_card())
            .corner_radius(12)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;

                if capturing {
                    ui.label(
                        RichText::new("Appuyez sur le nouveau raccourci, puis relâchez les touches.")
                            .size(11.5)
                            .strong()
                            .color(theme::sidebar_accent()),
                    );
                    ui.label(
                        RichText::new("Par exemple Ctrl + Alt + P. Échap annule.")
                            .size(11.0)
                            .color(theme::sidebar_muted()),
                    );
                    if theme::sidebar_button(ui, "Annuler").clicked() {
                        action = ShortcutAction::Cancel;
                    }
                    return;
                }

                ui.add(
                    egui::Label::new(
                        RichText::new(shortcut.label())
                            .size(13.5)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .truncate(),
                )
                .on_hover_text(format!(
                    "{} — affiche ou masque le panneau rapide, même fenêtre principale masquée.",
                    shortcut.label()
                ));

                if !hook_available {
                    ui.label(
                        RichText::new(
                            "Raccourci global indisponible. Utilisez le bouton « Panneau rapide ».",
                        )
                        .size(11.0)
                        .color(theme::sidebar_muted()),
                    );
                    return;
                }

                ui.label(
                    RichText::new("Affiche le panneau rapide.")
                        .size(11.0)
                        .color(theme::sidebar_muted()),
                );
                ui.horizontal(|ui| {
                    if theme::sidebar_button(ui, "Changer")
                        .on_hover_text(
                            "Choisir un autre raccourci, par exemple Ctrl + Alt + P si vous n'avez pas de pavé numérique.",
                        )
                        .clicked()
                    {
                        action = ShortcutAction::Begin;
                    }
                    if shortcut != default
                        && theme::sidebar_button(ui, "Par défaut")
                            .on_hover_text("Revenir à Ctrl + Num 9 + Num 8.")
                            .clicked()
                    {
                        action = ShortcutAction::Reset;
                    }
                });
            });

        self.run_shortcut_action(action);
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let close_hint = if self._tray.is_some() && self.config.close_to_tray {
            "Fermer la fenêtre laisse AudioSplit actif dans la zone de notification."
        } else {
            "Fermer la fenêtre quitte AudioSplit."
        };
        let sidebar_frame = Frame::NONE
            .fill(theme::sidebar_bg())
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top: 20,
                bottom: 16,
            });
        egui::Panel::left("audiosplit-sidebar")
            .exact_size(236.0)
            .resizable(false)
            .frame(sidebar_frame)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Marque
                ui.horizontal(|ui| {
                    if let Some(texture) = &self.brand_texture {
                        ui.add(egui::Image::new((texture.id(), vec2(40.0, 40.0))));
                    }
                    ui.vertical(|ui| {
                        ui.add_space(1.0);
                        ui.label(
                            RichText::new(APP_NAME)
                                .size(19.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("Routage audio par application")
                                .size(11.0)
                                .color(theme::sidebar_muted()),
                        );
                    });
                });

                ui.add_space(28.0);
                ui.label(
                    RichText::new("MENU")
                        .size(10.5)
                        .strong()
                        .color(theme::sidebar_muted()),
                );
                ui.add_space(6.0);

                let profile_count = self.config.profiles.len();
                if theme::nav_item(
                    ui,
                    self.page == Page::Dashboard,
                    theme::NavIcon::Dashboard,
                    "Tableau de bord",
                    None,
                ) {
                    self.page = Page::Dashboard;
                }
                ui.add_space(2.0);
                if theme::nav_item(
                    ui,
                    self.page == Page::Profiles,
                    theme::NavIcon::Profiles,
                    "Profils",
                    (profile_count > 0).then(|| profile_count.to_string()),
                ) {
                    self.page = Page::Profiles;
                }
                ui.add_space(2.0);
                if theme::nav_item(
                    ui,
                    self.page == Page::Help,
                    theme::NavIcon::Help,
                    "Aide",
                    None,
                ) {
                    self.page = Page::Help;
                }
                ui.add_space(2.0);
                if theme::nav_item(
                    ui,
                    self.page == Page::Settings,
                    theme::NavIcon::Settings,
                    "Paramètres",
                    None,
                ) {
                    self.page = Page::Settings;
                }

                // Raccourci du panneau rapide : rappelé dans le menu pour que
                // chacun sache qu'il existe et puisse le changer (par exemple
                // sans pavé numérique).
                ui.add_space(22.0);
                ui.label(
                    RichText::new("RACCOURCI DU PANNEAU")
                        .size(10.5)
                        .strong()
                        .color(theme::sidebar_muted()),
                );
                ui.add_space(6.0);
                self.sidebar_shortcut_card(ui);

                // Bas de la barre : état du service et rappel.
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.label(
                        RichText::new(format!("{APP_NAME} {APP_VERSION}"))
                            .size(11.0)
                            .color(theme::sidebar_muted()),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(close_hint)
                            .size(11.0)
                            .color(theme::sidebar_muted()),
                    );
                    ui.add_space(12.0);

                    let (dot_color, status) = if self.snapshot.updated_at.is_none() {
                        (theme::sidebar_muted(), "Connexion au service audio…")
                    } else if self.snapshot.routing_supported {
                        (theme::service_green(), "Service de routage actif")
                    } else {
                        (
                            Color32::from_rgb(0xFB, 0xBF, 0x24),
                            "Routage par application indisponible",
                        )
                    };

                    Frame::NONE
                        .fill(theme::sidebar_card())
                        .corner_radius(12)
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (rect, _) =
                                    ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                                ui.painter().circle_filled(rect.center(), 4.0, dot_color);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(status)
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::from_rgb(0xEA, 0xEC, 0xF7)),
                                    );
                                    match &self.config.active_profile {
                                        Some(name) => {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!("Profil actif : {name}"))
                                                        .size(11.5)
                                                        .color(theme::sidebar_accent()),
                                                )
                                                .truncate(),
                                            );
                                        }
                                        None => {
                                            ui.label(
                                                RichText::new("Aucun profil actif")
                                                    .size(11.5)
                                                    .color(theme::sidebar_muted()),
                                            );
                                        }
                                    }
                                });
                            });
                        });
                });
            });
    }

    fn topbar(&mut self, ui: &mut Ui) {
        let (heading, subtitle) = match self.page {
            Page::Dashboard => (
                "Tableau de bord",
                "Routage par application et volume de chaque sortie.",
            ),
            Page::Profiles => (
                "Profils",
                "Enregistrez vos combinaisons et basculez d'un clic.",
            ),
            Page::Help => (
                "Aide",
                "La limite des onglets, l'astuce des deux navigateurs et le fonctionnement.",
            ),
            Page::Settings => (
                "Paramètres",
                "Thème, lancement avec Windows et fermeture de la fenêtre.",
            ),
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(heading).size(25.0).strong().color(theme::text()));
                ui.label(RichText::new(subtitle).size(13.5).color(theme::text_muted()));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::button_sized(ui, theme::secondary(), "Actualiser", vec2(0.0, 32.0))
                    .clicked()
                {
                    self.refresh();
                }
                ui.add_space(6.0);
                let panel_hint = if self.hotkeys.is_some() {
                    format!(
                        "Afficher ou masquer le panneau de droite ({}).",
                        self.current_shortcut().label()
                    )
                } else {
                    "Afficher ou masquer le panneau de droite.".to_string()
                };
                if theme::button_sized(ui, theme::soft(), "Panneau rapide", vec2(0.0, 32.0))
                    .on_hover_text(panel_hint)
                    .clicked()
                {
                    self.toggle_quick_panel(ui.ctx());
                }
                ui.add_space(6.0);
                let active = self.config.active_profile.clone();
                if let Some(name) = active {
                    if theme::button_sized(ui, theme::soft(), "Désactiver", vec2(0.0, 32.0))
                        .on_hover_text(
                            "Le profil reste enregistré, mais ne s'applique plus aux nouvelles applications.",
                        )
                        .clicked()
                    {
                        self.deactivate_profile();
                    }
                    ui.add_space(2.0);
                    Frame::NONE
                        .fill(theme::accent_soft())
                        .corner_radius(99)
                        .inner_margin(Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("Profil actif : {name}"))
                                    .size(12.0)
                                    .strong()
                                    .color(theme::accent()),
                            );
                        });
                } else {
                    ui.label(
                        RichText::new("Aucun profil actif")
                            .size(12.0)
                            .color(theme::text_faint()),
                    );
                }
            });
        });
    }

    fn toasts_overlay(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let mut dismiss: Option<usize> = None;
        // Largeur adaptée à la fenêtre (le panneau rapide est plus étroit).
        let overlay_w = (ctx.content_rect().width() - 44.0).clamp(260.0, 470.0);
        let frame_w = overlay_w - 24.0;
        let text_w = (frame_w - 22.0 - 20.0 - 3.0 * 8.0).clamp(160.0, 360.0);
        // Largeur fixe et pile verticale simple : la zone ne couvre que les
        // messages affichés et ne bloque pas les clics derrière elle.
        egui::Area::new(egui::Id::unique("audiosplit-toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, vec2(-22.0, -18.0))
            .order(egui::Order::Foreground)
            .interactable(true)
            .show(ctx, |ui| {
                ui.set_width(overlay_w);
                for (index, toast) in self.toasts.iter().enumerate().rev() {
                    let (kind, accent, bg, border) = match toast.level {
                        NoticeLevel::Success => (
                            theme::IconKind::Check,
                            theme::success(),
                            theme::success_bg(),
                            theme::success_border(),
                        ),
                        NoticeLevel::Error => (
                            theme::IconKind::Error,
                            theme::danger(),
                            theme::danger_bg(),
                            theme::danger_border(),
                        ),
                        NoticeLevel::Info => (
                            theme::IconKind::Info,
                            theme::accent(),
                            theme::accent_soft(),
                            theme::info_border(),
                        ),
                    };
                    let mut close_clicked = false;
                    Frame::NONE
                        .fill(bg)
                        .stroke(Stroke::new(1.0, border))
                        .corner_radius(12)
                        .inner_margin(Margin::symmetric(12, 10))
                        .shadow(egui::Shadow {
                            offset: [0, 3],
                            blur: 12,
                            spread: 0,
                            color: Color32::from_black_alpha(26),
                        })
                        .show(ui, |ui| {
                            ui.set_width(frame_w);
                            ui.horizontal(|ui| {
                                theme::icon_badge(
                                    ui,
                                    22.0,
                                    accent,
                                    theme::on_color(accent),
                                    kind,
                                );
                                ui.allocate_ui_with_layout(
                                    vec2(text_w, 0.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&toast.text)
                                                    .size(13.0)
                                                    .color(theme::text()),
                                            )
                                            .wrap(),
                                        );
                                    },
                                );
                                // Le bouton de fermeture occupe le bord droit.
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let close = ui.add(
                                        egui::Button::new(
                                            RichText::new("×")
                                                .size(17.0)
                                                .color(theme::text_muted()),
                                        )
                                        .frame(false)
                                        .min_size(vec2(20.0, 20.0)),
                                    );
                                    if close.clicked() {
                                        close_clicked = true;
                                    }
                                });
                            });
                        });
                    if close_clicked {
                        dismiss = Some(index);
                    }
                }
            });
        if let Some(index) = dismiss {
            if index < self.toasts.len() {
                self.toasts.remove(index);
            }
        }
    }
}

impl eframe::App for App {
    /// Appelé même quand la fenêtre est masquée : traite les messages du fil
    /// audio, les raccourcis et l'expiration des messages affichés.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_worker_messages(ctx);
        self.handle_hotkey_events(ctx);

        // Le bouton Fermer de Windows masque la fenêtre : l'application reste
        // dans la zone de notification et continue de router le son. Ce
        // contrôle est fait ici (et non dans `ui`) pour intercepter aussi une
        // demande de fermeture reçue fenêtre réduite ou masquée : eframe
        // n'exécute alors que `logic`. Sans icône de notification, on laisse
        // la fermeture aboutir pour ne pas laisser un processus invisible.
        // Si l'option « Fermer la fenêtre laisse AudioSplit actif » est désactivée,
        // la fermeture suit son cours et l'application quitte.
        if self._tray.is_some()
            && self.config.close_to_tray
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // En mode Système, le fil « theme-watch » ne réveille l'application que
        // lorsque le thème de Windows change ; on l'applique ici, sur le fil
        // d'interface. Aucun redessin périodique : la mémoire reste au repos.
        if self.config.theme == ThemeChoice::System {
            self.sync_system_theme(ctx);
        }

        if ctx.input(|i| i.key_pressed(egui::Key::R) && i.modifiers.command) {
            self.refresh();
        }

        let now = Instant::now();
        self.toasts.retain(|toast| now.duration_since(toast.created) < toast.ttl());
        // Un seul réveil, à l'expiration du prochain message : pas de
        // rafraîchissement inutile toutes les 250 ms pendant l'attente.
        if let Some(remaining) = self
            .toasts
            .iter()
            .map(|toast| toast.ttl().saturating_sub(now.duration_since(toast.created)))
            .min()
        {
            ctx.request_repaint_after(remaining.max(Duration::from_millis(50)));
        }
    }

    /// Fermeture normale (bouton Fermer quand la zone de notification ne garde
    /// pas l'application, menu Quitter du système…) : Windows retrouve son
    /// routage audio d'origine. Le menu « Quitter » de la zone de notification
    /// fait de même avant de terminer le processus.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        crate::audio::restore::restore_on_exit();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Seule une action de l'utilisateur (souris, clavier, fenêtre)
        // compte comme activité : une image redessinée parce que l'état audio
        // a changé n'empêche pas la libération de la mémoire résidente.
        if ui.input(|input| !input.events.is_empty()) {
            self.idle.touch();
        }
        let ctx = ui.ctx().clone();

        self.sidebar(ui);

        let central_frame = Frame::NONE.fill(theme::bg()).inner_margin(Margin {
            left: 28,
            right: 28,
            top: 22,
            bottom: 14,
        });
        egui::CentralPanel::default()
            .frame(central_frame)
            .show(ui, |ui| {
                self.topbar(ui);
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .id_salt("audiosplit-page")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(2.0);
                        match self.page {
                            Page::Dashboard => self.dashboard_page(ui),
                            Page::Profiles => self.profiles_page(ui),
                            Page::Help => self.help_page(ui),
                            Page::Settings => self.settings_page(ui),
                        }
                        ui.add_space(14.0);
                    });
            });

        if self.panel_visible {
            self.quick_panel_viewport(&ctx);
        } else {
            self.toasts_overlay(&ctx);
        }
    }
}

/// Raccourcit un texte trop long en ajoutant une ellipse (« … »).
pub(crate) fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Convertit les applications d'un profil en routages attendus par le fil audio.
fn profile_wants(profile: &Profile) -> Vec<RouteWant> {
    profile
        .apps
        .iter()
        .map(|app| RouteWant {
            key: app.exe.clone(),
            output: app.output.clone(),
            input: app.input.clone(),
        })
        .collect()
}
