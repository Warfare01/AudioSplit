//! Panneau rapide : fenêtre sans bordure, toujours au premier plan, collée au
//! bord droit de l'écran principal. Elle s'ouvre et se ferme avec le raccourci
//! clavier global (Ctrl + Num 9 + Num 8 par défaut) ou avec le bouton
//! « Panneau rapide » de la fenêtre principale. Les sections suivent cet ordre :
//! volume des sorties, appareils par défaut, applications (sortie, micro et
//! volume), profils, puis raccourci du panneau en bas.

use eframe::egui;
use egui::{
    Align, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, RichText, Sense, Stroke, Ui,
    pos2, vec2,
};

use super::dashboard::{self, VolumeRow};
use super::profiles::profile_name_field;
use super::theme;
use super::{APP_NAME, APP_VERSION, App, ShortcutAction, shorten};
use crate::audio::Flow;
use crate::hotkey::Shortcut;

/// Largeur du panneau, en points egui (430 px à l'échelle 100 %).
pub(crate) const PANEL_WIDTH: f32 = 430.0;

const HEADER_HEIGHT: f32 = 56.0;

/// Rectangle de travail de l'écran principal (pixels physiques) et facteur
/// d'échelle de cet écran.
fn primary_work_area() -> Option<(f32, f32, f32, f32, f32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

    // SAFETY : appels Win32 en lecture seule ; les structures sont initialisées.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if monitor.0.is_null() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let mut scale = 1.0f32;
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok()
            && dpi_x > 0
        {
            scale = dpi_x as f32 / 96.0;
        }
        let work = info.rcWork;
        Some((
            work.left as f32,
            work.top as f32,
            work.right as f32,
            work.bottom as f32,
            scale,
        ))
    }
}

/// Position et taille du panneau (en points egui) : bord droit et hauteur
/// complète de la zone de travail de l'écran principal (barre des tâches
/// exclue).
fn panel_geometry(ctx: &egui::Context) -> ([f32; 2], [f32; 2]) {
    match primary_work_area() {
        Some((left, top, right, bottom, scale)) => {
            let width = PANEL_WIDTH;
            let height = ((bottom - top) / scale).floor().max(240.0);
            // Bord droit aligné sur la zone de travail, sans dépassement d'un
            // pixel à cause des arrondis d'échelle (125 %, 150 %…).
            let x = ((right - width * scale).floor() / scale).max(left / scale);
            let y = top / scale;
            ([x, y], [width, height])
        }
        None => (
            [0.0, 0.0],
            [PANEL_WIDTH, ctx.content_rect().height().max(480.0)],
        ),
    }
}

impl App {
    /// Affiche le panneau rapide dans sa propre fenêtre native (viewport egui
    /// immédiat), rendue pendant la passe de la fenêtre principale. Appelé à
    /// chaque image tant que `panel_visible` est vrai ; quand il n'est plus
    /// appelé, egui ferme la fenêtre du panneau.
    pub(crate) fn quick_panel_viewport(&mut self, ctx: &egui::Context) {
        let (position, size) = panel_geometry(ctx);
        let builder = egui::ViewportBuilder::default()
            .with_title("AudioSplit — Panneau rapide")
            .with_app_id("AudioSplitPanneau")
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top()
            .with_position(position)
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size);
        let id = egui::ViewportId::from_hash_of("audiosplit-quick-panel");
        ctx.show_viewport_immediate(id, builder, |ui, _class| {
            self.quick_panel_ui(ui);
        });
    }

    fn quick_panel_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if ui.input(|input| !input.events.is_empty()) {
            self.idle.touch();
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            // Fermeture demandée par Windows (Alt+F4) : on retire le panneau
            // et on annule la requête pour que la passe se termine proprement.
            self.hide_quick_panel(&ctx);
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }

        let mut close_clicked = false;
        let mut open_main = false;

        // --- En-tête sombre (marque, titre, fermeture)
        let header_frame = Frame::NONE
            .fill(theme::sidebar_bg())
            .inner_margin(Margin {
                left: 14,
                right: 10,
                top: 0,
                bottom: 0,
            });
        let brand = self.brand_texture.clone();
        egui::Panel::top("audiosplit-panel-header")
            .exact_size(HEADER_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(header_frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(texture) = &brand {
                        ui.add(egui::Image::new((texture.id(), vec2(30.0, 30.0))));
                    }
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(APP_NAME)
                                .size(16.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("Panneau rapide")
                                .size(11.0)
                                .color(theme::sidebar_muted()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if panel_close_button(ui) {
                            close_clicked = true;
                        }
                    });
                });
            });

        // --- Pied fixe (ouverture de la fenêtre principale, version)
        let footer_frame = Frame::NONE
            .fill(theme::surface())
            .stroke(Stroke::new(1.0, theme::border()))
            .inner_margin(Margin::symmetric(14, 9));
        egui::Panel::bottom("audiosplit-panel-footer")
            .resizable(false)
            .show_separator_line(false)
            .frame(footer_frame)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if theme::button_sized(ui, theme::soft(), "Ouvrir AudioSplit", vec2(0.0, 32.0))
                        .on_hover_text("Afficher la fenêtre principale d'AudioSplit.")
                        .clicked()
                    {
                        open_main = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{APP_NAME} {APP_VERSION}"))
                                .size(11.0)
                                .color(theme::text_faint()),
                        );
                    });
                });
            });

        // --- Contenu défilant
        let central_frame = Frame::NONE.fill(theme::bg());
        egui::CentralPanel::default()
            .frame(central_frame)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("audiosplit-quick-panel-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        Frame::NONE
                            .inner_margin(Margin {
                                left: 14,
                                right: 14,
                                top: 12,
                                bottom: 14,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                self.panel_content(ui);
                            });
                    });
            });

        if close_clicked {
            self.hide_quick_panel(&ctx);
        }
        if open_main {
            crate::tray::show_window(&ctx);
            self.hide_quick_panel(&ctx);
        }

        self.toasts_overlay(&ctx);
    }

    fn panel_content(&mut self, ui: &mut Ui) {
        let mut volume_change: Option<(String, u8)> = None;
        let mut mute_toggle: Option<(String, bool)> = None;

        self.panel_volumes_card(ui, &mut volume_change, &mut mute_toggle);
        if let Some((id, percent)) = volume_change {
            self.on_device_volume_change(&id, percent);
        }
        if let Some((id, muted)) = mute_toggle {
            self.on_device_mute_toggle(&id, muted);
        }

        ui.add_space(12.0);
        self.panel_default_devices_card(ui);

        ui.add_space(14.0);
        self.panel_apps_section(ui);

        ui.add_space(14.0);
        self.panel_profiles_card(ui);

        ui.add_space(12.0);
        self.panel_shortcut_card(ui);
    }

    // -----------------------------------------------------------------------
    // Volume des sorties
    // -----------------------------------------------------------------------

    fn panel_volumes_card(
        &mut self,
        ui: &mut Ui,
        volume_change: &mut Option<(String, u8)>,
        mute_toggle: &mut Option<(String, bool)>,
    ) {
        let rows = self.volume_rows();
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                theme::section_title(ui, "Volume des sorties");
                if rows.len() > 1 {
                    theme::pill(ui, &rows.len().to_string(), theme::chip_bg(), theme::text_muted());
                }
            });
            if rows.is_empty() {
                theme::muted(ui, "Aucun appareil de sortie détecté.");
                return;
            }
            ui.add_space(2.0);
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    ui.add_space(6.0);
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(rect, 0.0, theme::border());
                    ui.add_space(6.0);
                }
                panel_volume_row(ui, row, volume_change, mute_toggle);
            }
        });
    }

    // -----------------------------------------------------------------------
    // Appareils par défaut de Windows
    // -----------------------------------------------------------------------

    fn panel_default_devices_card(&mut self, ui: &mut Ui) {
        let devices = self.snapshot.devices.clone();
        let mut pending: Option<(Flow, String)> = None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            theme::section_title(ui, "Appareils par défaut de Windows");
            let width = ui.available_width();
            ui.label(
                RichText::new("Sortie par défaut")
                    .size(12.0)
                    .strong()
                    .color(theme::accent()),
            );
            if let Some(id) = dashboard::default_device_combo(
                ui,
                "panel-default-output",
                width,
                &devices,
                Flow::Output,
            ) {
                pending = Some((Flow::Output, id));
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Entrée par défaut (micro)")
                    .size(12.0)
                    .strong()
                    .color(theme::teal()),
            );
            if let Some(id) =
                dashboard::default_device_combo(ui, "panel-default-input", width, &devices, Flow::Input)
            {
                pending = Some((Flow::Input, id));
            }
        });
        if let Some((flow, id)) = pending {
            self.on_default_device_change(flow, id);
        }
    }

    // -----------------------------------------------------------------------
    // Applications
    // -----------------------------------------------------------------------

    fn panel_apps_section(&mut self, ui: &mut Ui) {
        let apps = self.snapshot.apps.clone();
        let devices = self.snapshot.devices.clone();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Applications")
                    .size(16.0)
                    .strong()
                    .color(theme::text()),
            );
            if !apps.is_empty() {
                theme::pill(ui, &apps.len().to_string(), theme::accent_soft(), theme::accent());
            }
        });
        ui.add_space(4.0);

        if apps.is_empty() {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Aucune application détectée")
                        .size(13.5)
                        .strong()
                        .color(theme::text()),
                );
                theme::muted(
                    ui,
                    "Ouvrez une application ou lancez une lecture : elle apparaîtra ici en quelques secondes.",
                );
            });
            return;
        }

        let mut change: Option<(String, Flow, Option<String>)> = None;
        let mut app_volume: Option<(String, u8)> = None;
        let mut app_mute: Option<(String, bool)> = None;
        for app in &apps {
            Frame::NONE
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(12)
                .inner_margin(Margin::same(12))
                .shadow(theme::card_shadow())
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.horizontal(|ui| {
                        if let Some(texture) = self.textures.get(&app.info.key) {
                            ui.add(
                                egui::Image::new((texture.id(), vec2(34.0, 34.0)))
                                    .corner_radius(8),
                            );
                        } else {
                            dashboard::app_avatar(ui, &app.info);
                        }
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.add_space(1.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&app.info.name)
                                        .size(13.5)
                                        .strong()
                                        .color(theme::text()),
                                )
                                .truncate(),
                            );
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&app.info.exe)
                                            .size(11.0)
                                            .color(theme::text_faint()),
                                    )
                                    .truncate(),
                                );
                                if app.is_playing() {
                                    dashboard::status_dot(ui, theme::accent(), "Son");
                                }
                                if app.is_recording() {
                                    dashboard::status_dot(ui, theme::teal(), "Micro");
                                }
                            });
                        });
                    });
                    let width = ui.available_width();
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Sortie (son)")
                            .size(11.5)
                            .strong()
                            .color(theme::accent()),
                    );
                    if let Some(choice) = dashboard::app_route_combo(
                        ui,
                        &format!("panel-route-out-{}", app.info.key),
                        width,
                        &devices,
                        Flow::Output,
                        app.shown_route(Flow::Output),
                    ) {
                        change = Some((app.info.key.clone(), Flow::Output, choice));
                    }
                    ui.label(
                        RichText::new("Entrée (micro)")
                            .size(11.5)
                            .strong()
                            .color(theme::teal()),
                    );
                    if let Some(choice) = dashboard::app_route_combo(
                        ui,
                        &format!("panel-route-in-{}", app.info.key),
                        width,
                        &devices,
                        Flow::Input,
                        app.shown_route(Flow::Input),
                    ) {
                        change = Some((app.info.key.clone(), Flow::Input, choice));
                    }

                    if !app.pending.is_empty() {
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Routage en attente : appliqué dès que l'application joue du son ou utilise le micro.",
                            )
                            .size(11.0)
                            .color(theme::text_faint()),
                        );
                    }

                    // Volume de l'application (curseur 0 à 100 % et muet).
                    let (volume, muted) = self.app_volume_state(app);
                    ui.add_space(2.0);
                    if let Some(percent) = volume {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Volume (son)")
                                    .size(11.5)
                                    .strong()
                                    .color(theme::accent()),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::mute_button(
                                    ui,
                                    &format!("panel-app-mute-{}", app.info.key),
                                    muted,
                                ) {
                                    app_mute = Some((app.info.key.clone(), !muted));
                                }
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(format!("{} %", percent))
                                        .size(12.5)
                                        .strong()
                                        .color(if muted {
                                            theme::text_faint()
                                        } else {
                                            theme::text()
                                        }),
                                );
                            });
                        });
                        if let Some(value) = theme::volume_slider(
                            ui,
                            &format!("panel-app-volume-{}", app.info.key),
                            ui.available_width(),
                            percent,
                            muted,
                        ) {
                            app_volume = Some((app.info.key.clone(), value));
                        }
                    } else {
                        ui.label(
                            RichText::new("Volume (son)")
                                .size(11.5)
                                .strong()
                                .color(theme::accent()),
                        );
                        ui.label(
                            RichText::new("Réglable quand l'application joue du son.")
                                .size(11.5)
                                .color(theme::text_faint()),
                        );
                    }
                });
            ui.add_space(6.0);
        }

        if let Some((key, flow, device)) = change {
            self.on_app_route_change(&key, flow, device);
        }
        if let Some((key, percent)) = app_volume {
            self.on_app_volume_change(&key, percent);
        }
        if let Some((key, muted)) = app_mute {
            self.on_app_mute_toggle(&key, muted);
        }
    }

    // -----------------------------------------------------------------------
    // Profils
    // -----------------------------------------------------------------------

    fn panel_profiles_card(&mut self, ui: &mut Ui) {
        let profiles = self.config.profiles.clone();
        let active = self.config.active_profile.clone();
        let pending_delete = self.confirm_delete.clone();
        let mut apply: Option<String> = None;
        let mut deactivate = false;
        let mut save_profile = false;
        let mut ask_delete: Option<String> = None;
        let mut confirm_delete = false;
        let mut cancel_delete = false;

        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                theme::section_title(ui, "Profils");
                if let Some(name) = &active {
                    theme::pill(
                        ui,
                        &format!("Actif : {}", shorten(name, 18)),
                        theme::accent_soft(),
                        theme::accent(),
                    );
                }
            });

            // Confirmation avant de supprimer un profil.
            if let Some(name) = &pending_delete {
                Frame::NONE
                    .fill(theme::danger_bg())
                    .stroke(Stroke::new(1.0, theme::danger_border()))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(format!("Supprimer le profil « {name} » ?"))
                                .size(12.5)
                                .strong()
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(
                                "Action définitive. Les applications gardent leur routage actuel.",
                            )
                            .size(11.5)
                            .color(theme::text_muted()),
                        );
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            if theme::button_sized(
                                ui,
                                theme::danger_solid(),
                                "Supprimer",
                                vec2(0.0, 30.0),
                            )
                            .clicked()
                            {
                                confirm_delete = true;
                            }
                            if theme::button_sized(ui, theme::secondary(), "Annuler", vec2(0.0, 30.0))
                                .clicked()
                            {
                                cancel_delete = true;
                            }
                        });
                    });
            }

            // Enregistrer les réglages actuels sous un nouveau nom.
            theme::muted(
                ui,
                "Enregistrez les appareils par défaut, la sortie et le micro des applications actuelles sous un nom.",
            );
            ui.horizontal(|ui| {
                let button_w = 104.0;
                let edit_w = (ui.available_width() - button_w - 8.0).max(120.0);
                if profile_name_field(ui, &mut self.profile_name_input, edit_w) {
                    save_profile = true;
                }
                if theme::button_sized(ui, theme::primary(), "Enregistrer", vec2(button_w, 36.0))
                    .clicked()
                {
                    save_profile = true;
                }
            });

            if profiles.is_empty() {
                ui.add_space(2.0);
                theme::muted(ui, "Aucun profil enregistré pour le moment.");
                return;
            }

            ui.add_space(4.0);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(rect, 0.0, theme::border());
            ui.add_space(4.0);

            for profile in &profiles {
                let is_active = active
                    .as_deref()
                    .map(|name| name.eq_ignore_ascii_case(&profile.name))
                    .unwrap_or(false);
                ui.horizontal(|ui| {
                    let apply_w = 100.0;
                    let delete_w = 86.0;
                    let spacing = ui.spacing().item_spacing.x;
                    let left_w =
                        (ui.available_width() - apply_w - delete_w - 2.0 * spacing - 2.0)
                            .max(80.0);
                    ui.allocate_ui_with_layout(
                        vec2(left_w, 32.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&profile.name)
                                        .size(13.0)
                                        .strong()
                                        .color(theme::text()),
                                )
                                .truncate(),
                            );
                            if is_active {
                                theme::pill(ui, "Actif", theme::accent_soft(), theme::accent());
                            }
                        },
                    );
                    let palette = if is_active {
                        theme::secondary()
                    } else {
                        theme::primary()
                    };
                    let label = if is_active { "Réappliquer" } else { "Appliquer" };
                    if theme::button_sized(ui, palette, label, vec2(apply_w, 32.0)).clicked() {
                        apply = Some(profile.name.clone());
                    }
                    if theme::button_sized(
                        ui,
                        theme::danger_soft(),
                        "Supprimer",
                        vec2(delete_w, 32.0),
                    )
                    .clicked()
                    {
                        ask_delete = Some(profile.name.clone());
                    }
                });
            }
            if active.is_some()
                && theme::button(ui, theme::soft(), "Désactiver le profil actif").clicked()
            {
                deactivate = true;
            }
        });

        if let Some(name) = apply {
            self.apply_profile(&name);
        }
        if deactivate {
            self.deactivate_profile();
        }
        if save_profile {
            self.save_current_as_profile();
        }
        if let Some(name) = ask_delete {
            self.confirm_delete = Some(name);
        }
        if confirm_delete {
            self.confirm_delete_profile();
        }
        if cancel_delete {
            self.confirm_delete = None;
        }
    }

    // -----------------------------------------------------------------------
    // Raccourci clavier du panneau
    // -----------------------------------------------------------------------

    /// Carte compacte « Raccourci du panneau », placée en bas du panneau.
    fn panel_shortcut_card(&mut self, ui: &mut Ui) {
        let shortcut = self.current_shortcut();
        let default = Shortcut::default();
        let capturing = self.shortcut_capture;
        let hook_available = self.hotkeys.is_some();
        let mut action = ShortcutAction::None;

        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            theme::section_title(ui, "Raccourci du panneau");

            if capturing {
                Frame::NONE
                    .fill(theme::accent_soft())
                    .stroke(Stroke::new(1.0, theme::accent_light()))
                    .corner_radius(9)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Appuyez sur le nouveau raccourci, puis relâchez les touches.")
                                .size(12.5)
                                .strong()
                                .color(theme::accent()),
                        );
                        ui.label(
                            RichText::new("Par exemple Ctrl + Alt + P. Échap annule.")
                                .size(11.5)
                                .color(theme::text_muted()),
                        );
                    });
                ui.horizontal(|ui| {
                    if theme::button_sized(ui, theme::soft(), "Annuler", vec2(0.0, 30.0)).clicked() {
                        action = ShortcutAction::Cancel;
                    }
                    ui.label(
                        RichText::new("Au moins Ctrl, Alt ou la touche Windows.")
                            .size(11.5)
                            .color(theme::text_faint()),
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    let spacing = ui.spacing().item_spacing.x;
                    let change_w = 84.0;
                    let reset_w = 96.0;
                    let buttons_w = if hook_available {
                        if shortcut != default {
                            change_w + reset_w + 2.0 * spacing
                        } else {
                            change_w + spacing
                        }
                    } else {
                        0.0
                    };
                    let label_w = (ui.available_width() - buttons_w).max(60.0);
                    ui.allocate_ui_with_layout(
                        vec2(label_w, 30.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(shortcut.label())
                                        .size(13.5)
                                        .strong()
                                        .color(theme::text()),
                                )
                                .truncate(),
                            )
                            .on_hover_text(format!(
                                "{} — affiche ou masque ce panneau, même fenêtre principale masquée.",
                                shortcut.label()
                            ));
                        },
                    );
                    if hook_available {
                        if theme::button_sized(ui, theme::secondary(), "Changer", vec2(change_w, 30.0))
                            .on_hover_text(
                                "Choisir un autre raccourci, par exemple Ctrl + Alt + P si vous n'avez pas de pavé numérique.",
                            )
                            .clicked()
                        {
                            action = ShortcutAction::Begin;
                        }
                        if shortcut != default
                            && theme::button_sized(ui, theme::soft(), "Par défaut", vec2(reset_w, 30.0))
                                .on_hover_text("Revenir à Ctrl + Num 9 + Num 8.")
                                .clicked()
                        {
                            action = ShortcutAction::Reset;
                        }
                    }
                });
                if !hook_available {
                    ui.label(
                        RichText::new(
                            "Le raccourci clavier global n'est pas disponible. Utilisez le bouton « Panneau rapide » de la fenêtre principale.",
                        )
                        .size(12.0)
                        .color(theme::warn()),
                    );
                }
            }
        });

        self.run_shortcut_action(action);
    }
}

// ---------------------------------------------------------------------------
// Éléments du panneau
// ---------------------------------------------------------------------------

/// Ligne de volume adaptée à la largeur du panneau : le nom et le bouton muet
/// sur une ligne, le curseur en dessous sur toute la largeur.
fn panel_volume_row(
    ui: &mut Ui,
    row: &VolumeRow,
    volume_change: &mut Option<(String, u8)>,
    mute_toggle: &mut Option<(String, bool)>,
) {
    let (badge_bg, badge_fg, kind) = if row.muted {
        (theme::danger_bg(), theme::danger(), theme::IconKind::SpeakerMuted)
    } else {
        (theme::accent_soft(), theme::accent(), theme::IconKind::Speaker)
    };
    ui.horizontal(|ui| {
        theme::icon_badge(ui, 32.0, badge_bg, badge_fg, kind);
        // Place réservée à droite : pourcentage (46), bouton muet (32) et les
        // espacements automatiques entre les éléments.
        let right_w = 46.0 + 32.0 + 2.0 * ui.spacing().item_spacing.x;
        let name_w = (ui.available_width() - right_w).max(80.0);
        ui.allocate_ui_with_layout(
            vec2(name_w, 36.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(1.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&row.name)
                            .size(13.0)
                            .strong()
                            .color(theme::text()),
                    )
                    .truncate(),
                );
                if row.is_default {
                    ui.label(
                        RichText::new("Sortie par défaut de Windows")
                            .size(10.5)
                            .color(theme::accent()),
                    );
                } else {
                    ui.label(
                        RichText::new("Sortie audio")
                            .size(10.5)
                            .color(theme::text_faint()),
                    );
                }
            },
        );
        ui.allocate_ui_with_layout(
            vec2(46.0, 24.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                if row.adjustable {
                    ui.label(
                        RichText::new(format!("{} %", row.percent))
                            .size(12.5)
                            .strong()
                            .color(if row.muted {
                                theme::text_faint()
                            } else {
                                theme::text()
                            }),
                    );
                } else {
                    ui.label(RichText::new("—").size(12.5).color(theme::text_faint()));
                }
            },
        );
        if row.adjustable {
            if theme::mute_button(ui, &format!("panel-mute-{}", row.id), row.muted) {
                *mute_toggle = Some((row.id.clone(), !row.muted));
            }
        } else {
            let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
            let inner = egui::Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
            theme::paint_icon(
                ui.painter(),
                inner,
                theme::IconKind::SpeakerMuted,
                theme::border_strong(),
            );
        }
    });
    if row.adjustable {
        if let Some(value) = theme::volume_slider(
            ui,
            &format!("panel-volume-{}", row.id),
            ui.available_width(),
            row.percent,
            row.muted,
        ) {
            *volume_change = Some((row.id.clone(), value));
        }
    } else {
        ui.label(
            RichText::new("Volume non réglable sur cet appareil")
                .size(11.5)
                .color(theme::text_faint()),
        );
    }
}

/// Bouton de fermeture du panneau (croix blanche sur l'en-tête sombre).
fn panel_close_button(ui: &mut Ui) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Fermer le panneau");
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), Color32::from_white_alpha(30));
    }
    let center = rect.center();
    let half = 5.5;
    let stroke = Stroke::new(1.8, Color32::from_rgb(0xEA, 0xEC, 0xF7));
    ui.painter().line_segment(
        [
            pos2(center.x - half, center.y - half),
            pos2(center.x + half, center.y + half),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            pos2(center.x + half, center.y - half),
            pos2(center.x - half, center.y + half),
        ],
        stroke,
    );
    response.clicked()
}
