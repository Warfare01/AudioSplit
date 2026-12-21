//! Page « Tableau de bord » : appareils par défaut de Windows et applications
//! actives avec leurs deux listes déroulantes (sortie et micro).

use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, RichText,
    Sense, Stroke, Ui, vec2,
};

use super::theme;
use super::{shorten, App, Page};
use crate::audio::{AppInfo, Devices, Flow};

impl App {
    pub(crate) fn dashboard_page(&mut self, ui: &mut Ui) {
        if let Some(error) = self.snapshot.routing_error.clone() {
            warning_banner(ui, &error);
            ui.add_space(12.0);
        }
        self.default_devices_card(ui);
        if !self.snapshot.devices.outputs.is_empty() {
            ui.add_space(14.0);
            self.output_volumes_card(ui);
        }
        ui.add_space(18.0);
        self.apps_section(ui);
        ui.add_space(16.0);
        self.browser_tip_banner(ui);
    }

    // -----------------------------------------------------------------------
    // Appareils par défaut de Windows
    // -----------------------------------------------------------------------

    fn default_devices_card(&mut self, ui: &mut Ui) {
        let devices = self.snapshot.devices.clone();
        let mut pending: Option<(Flow, String)> = None;

        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Appareils par défaut de Windows");
            theme::muted(
                ui,
                "Les applications sans réglage dédié utilisent ces appareils.",
            );
            ui.add_space(12.0);

            // Largeur des deux colonnes : on retire les deux espaces de 14 px,
            // la largeur du séparateur (14 px) et les deux espacements
            // automatiques (item_spacing) ajoutés entre les éléments de la ligne.
            let total = ui.available_width();
            let gap = 14.0;
            let spacing = ui.spacing().item_spacing.x;
            let reserved = 2.0 * gap + 14.0 + 2.0 * spacing;
            let col_w = ((total - reserved) / 2.0).floor().max(200.0);

            ui.horizontal_top(|ui| {
                // --- Sortie ---
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.horizontal(|ui| {
                        theme::icon_badge(
                            ui,
                            38.0,
                            theme::accent_soft(),
                            theme::accent(),
                            theme::IconKind::Speaker,
                        );
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Sortie par défaut")
                                    .size(13.5)
                                    .strong()
                                    .color(theme::text()),
                            );
                            ui.label(
                                RichText::new("Son système, jeux, musique")
                                    .size(11.5)
                                    .color(theme::text_muted()),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    if let Some(id) =
                        default_device_combo(ui, "default-output", col_w, &devices, Flow::Output)
                    {
                        pending = Some((Flow::Output, id));
                    }
                });

                ui.add_space(gap);
                // --- Séparateur vertical ---
                let (rect, _) = ui.allocate_exact_size(vec2(14.0, 88.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.center().x, rect.top() + 6.0),
                        egui::pos2(rect.center().x, rect.bottom() - 6.0),
                    ],
                    Stroke::new(1.0, theme::border()),
                );
                ui.add_space(gap);

                // --- Entrée ---
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.horizontal(|ui| {
                        theme::icon_badge(
                            ui,
                            38.0,
                            theme::teal_soft(),
                            theme::teal(),
                            theme::IconKind::Mic,
                        );
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Entrée par défaut")
                                    .size(13.5)
                                    .strong()
                                    .color(theme::text()),
                            );
                            ui.label(
                                RichText::new("Micro des appels et enregistrements")
                                    .size(11.5)
                                    .color(theme::text_muted()),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    if let Some(id) =
                        default_device_combo(ui, "default-input", col_w, &devices, Flow::Input)
                    {
                        pending = Some((Flow::Input, id));
                    }
                });
            });
        });

        if let Some((flow, id)) = pending {
            self.on_default_device_change(flow, id);
        }
    }

    // -----------------------------------------------------------------------
    // Volume des sorties (casque, écouteurs, haut-parleurs…)
    // -----------------------------------------------------------------------

    /// Lignes de la carte « Volume des sorties » (partagées avec le panneau
    /// rapide) : pour chaque sortie, le volume et l'état muet en attente de
    /// confirmation s'il y en a un.
    pub(crate) fn volume_rows(&self) -> Vec<VolumeRow> {
        let default_output = self.snapshot.devices.default_output.clone();
        self.snapshot
            .devices
            .outputs
            .iter()
            .map(|device| {
                let draft = self.device_drafts.get(&device.id);
                VolumeRow {
                    id: device.id.clone(),
                    name: device.name.clone(),
                    percent: draft
                        .and_then(|d| d.volume)
                        .or(device.volume)
                        .unwrap_or(0),
                    muted: draft.and_then(|d| d.muted).unwrap_or(device.muted),
                    adjustable: device.volume.is_some(),
                    is_default: default_output
                        .as_deref()
                        .map(|id| id.eq_ignore_ascii_case(&device.id))
                        .unwrap_or(false),
                }
            })
            .collect()
    }

    fn output_volumes_card(&mut self, ui: &mut Ui) {
        let rows = self.volume_rows();

        let mut volume_change: Option<(String, u8)> = None;
        let mut mute_toggle: Option<(String, bool)> = None;

        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::section_title(ui, "Volume des sorties");
                if rows.len() > 1 {
                    theme::pill(ui, &rows.len().to_string(), theme::chip_bg(), theme::text_muted());
                }
            });
            theme::muted(
                ui,
                "Réglez le volume de chaque appareil de sortie (écouteurs, casque, haut-parleurs). C'est le même réglage que dans Windows.",
            );
            ui.add_space(10.0);

            let row_w = ui.available_width();
            let slider_w = (row_w * 0.28).clamp(120.0, 230.0);
            // Place réservée : icône (34), bouton muet (32), curseur et
            // pourcentage (46), plus les espacements automatiques et une marge.
            let name_w = (row_w - 34.0 - 32.0 - slider_w - 46.0 - 5.0 * 8.0 - 14.0).max(110.0);

            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    ui.add_space(7.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(row_w, 1.0), Sense::hover());
                    ui.painter().rect_filled(rect, 0.0, theme::border());
                    ui.add_space(7.0);
                }
                let (volume, muted) = output_volume_row(ui, row, name_w, slider_w);
                if let Some(percent) = volume {
                    volume_change = Some((row.id.clone(), percent));
                }
                if let Some(muted) = muted {
                    mute_toggle = Some((row.id.clone(), muted));
                }
            }
        });

        if let Some((id, percent)) = volume_change {
            self.on_device_volume_change(&id, percent);
        }
        if let Some((id, muted)) = mute_toggle {
            self.on_device_mute_toggle(&id, muted);
        }
    }

    // -----------------------------------------------------------------------
    // Applications
    // -----------------------------------------------------------------------

    fn apps_section(&mut self, ui: &mut Ui) {
        let apps = self.snapshot.apps.clone();
        let devices = self.snapshot.devices.clone();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Applications")
                    .size(17.0)
                    .strong()
                    .color(theme::text()),
            );
            if !apps.is_empty() {
                theme::pill(ui, &apps.len().to_string(), theme::accent_soft(), theme::accent());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("Les changements s'appliquent immédiatement")
                        .size(12.0)
                        .color(theme::text_faint()),
                );
            });
        });
        ui.add_space(4.0);

        if apps.is_empty() {
            self.empty_apps_card(ui);
            return;
        }

        let avail = ui.available_width();
        let (out_w, in_w) = if avail >= 800.0 {
            (270.0, 230.0)
        } else if avail >= 700.0 {
            (230.0, 195.0)
        } else {
            (200.0, 170.0)
        };

        // En-têtes de colonnes alignés sur les listes déroulantes (marge de 15 px
        // = 14 px de marge interne + 1 px de bordure, comme les cartes ci-dessous).
        Frame::NONE
            .inner_margin(Margin {
                left: 15,
                right: 15,
                top: 0,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Application")
                            .size(11.5)
                            .strong()
                            .color(theme::text_faint()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Les deux blocs sont espacés de 8 px par l'espacement
                        // automatique de la ligne (pas de add_space en plus).
                        ui.allocate_ui_with_layout(
                            vec2(in_w, 16.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new("Entrée (micro)")
                                        .size(11.5)
                                        .strong()
                                        .color(theme::teal()),
                                );
                            },
                        );
                        ui.allocate_ui_with_layout(
                            vec2(out_w, 16.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new("Sortie (son)")
                                        .size(11.5)
                                        .strong()
                                        .color(theme::accent()),
                                );
                            },
                        );
                    });
                });
            });
        ui.add_space(4.0);

        let mut change: Option<(String, Flow, Option<String>)> = None;
        let mut app_volume: Option<(String, u8)> = None;
        let mut app_mute: Option<(String, bool)> = None;
        for app in &apps {
            Frame::NONE
                .fill(theme::surface())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(12)
                .inner_margin(Margin {
                    left: 14,
                    right: 14,
                    top: 10,
                    bottom: 10,
                })
                .shadow(theme::card_shadow())
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        // left_w + 8 px (espacement) + in_w + 8 px + out_w = largeur.
                        let row_width = ui.available_width();
                        let left_w = (row_width - out_w - in_w - 24.0).max(140.0);

                        ui.allocate_ui_with_layout(
                            vec2(left_w, 44.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if let Some(texture) = self.textures.get(&app.info.key) {
                                    ui.add(
                                        egui::Image::new((texture.id(), vec2(36.0, 36.0)))
                                            .corner_radius(8),
                                    );
                                } else {
                                    app_avatar(ui, &app.info);
                                }
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.add_space(1.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&app.info.name)
                                                .size(14.5)
                                                .strong()
                                                .color(theme::text()),
                                        )
                                        .truncate(),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&app.info.exe)
                                                    .size(11.5)
                                                    .color(theme::text_faint()),
                                            )
                                            .truncate(),
                                        );
                                        if app.is_playing() {
                                            status_dot(ui, theme::accent(), "Son en cours");
                                        }
                                        if app.is_recording() {
                                            status_dot(ui, theme::teal(), "Micro actif");
                                        }
                                    });
                                });
                            },
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let current_in = app.shown_route(Flow::Input);
                            if let Some(choice) = app_route_combo(
                                ui,
                                &format!("route-in-{}", app.info.key),
                                in_w,
                                &devices,
                                Flow::Input,
                                current_in,
                            ) {
                                change = Some((app.info.key.clone(), Flow::Input, choice));
                            }
                            let current_out = app.shown_route(Flow::Output);
                            if let Some(choice) = app_route_combo(
                                ui,
                                &format!("route-out-{}", app.info.key),
                                out_w,
                                &devices,
                                Flow::Output,
                                current_out,
                            ) {
                                change = Some((app.info.key.clone(), Flow::Output, choice));
                            }
                        });
                    });

                    if !app.pending.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(
                                "Routage en attente : il s'applique dès que l'application joue du son ou utilise le micro.",
                            )
                            .size(11.5)
                            .color(theme::text_faint()),
                        );
                    }

                    // Volume de l'application (curseur 0 à 100 % et muet).
                    let (volume, muted) = self.app_volume_state(app);
                    if let Some(percent) = volume {
                        ui.add_space(6.0);
                        let row_w = ui.available_width();
                        let spacing = ui.spacing().item_spacing.x;
                        let slider_w = (row_w - 32.0 - 46.0 - 2.0 * spacing).max(120.0);
                        ui.horizontal(|ui| {
                            if theme::mute_button(ui, &format!("app-mute-{}", app.info.key), muted)
                            {
                                app_mute = Some((app.info.key.clone(), !muted));
                            }
                            if let Some(value) = theme::volume_slider(
                                ui,
                                &format!("volume-app-{}", app.info.key),
                                slider_w,
                                percent,
                                muted,
                            ) {
                                app_volume = Some((app.info.key.clone(), value));
                            }
                            ui.allocate_ui_with_layout(
                                vec2(46.0, 24.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{} %", percent))
                                            .size(13.0)
                                            .strong()
                                            .color(if muted {
                                                theme::text_faint()
                                            } else {
                                                theme::text()
                                            }),
                                    );
                                },
                            );
                        });
                    } else {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Volume réglable quand l'application joue du son.")
                                .size(11.5)
                                .color(theme::text_faint()),
                        );
                    }
                });
            ui.add_space(2.0);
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

    fn empty_apps_card(&mut self, ui: &mut Ui) {
        let mut refresh_clicked = false;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(14.0);
                theme::icon_badge(
                    ui,
                    64.0,
                    theme::accent_soft(),
                    theme::accent(),
                    theme::IconKind::Speaker,
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Aucune application détectée")
                        .size(16.0)
                        .strong()
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new(
                        "Ouvrez une application ou lancez une lecture : elle apparaîtra ici en quelques secondes.",
                    )
                    .size(13.0)
                    .color(theme::text_muted()),
                );
                ui.add_space(10.0);
                if theme::button(ui, theme::secondary(), "Actualiser maintenant").clicked() {
                    refresh_clicked = true;
                }
                ui.add_space(14.0);
            });
        });
        if refresh_clicked {
            self.refresh();
        }
    }

    fn browser_tip_banner(&mut self, ui: &mut Ui) {
        let mut open_help = false;
        Frame::NONE
            .fill(theme::accent_soft())
            .stroke(Stroke::new(1.0, theme::tip_border()))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    theme::icon_badge(
                        ui,
                        30.0,
                        theme::accent(),
                        theme::on_color(theme::accent()),
                        theme::IconKind::Info,
                    );
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        // Réserve la place de l'icône (30 px), des espacements et du
                        // bouton « Voir l'aide » pour que tout reste sur une ligne.
                        ui.set_max_width((ui.available_width() - 155.0).max(220.0));
                        ui.label(
                            RichText::new("Un onglet = toute une application")
                                .size(13.5)
                                .strong()
                                .color(theme::text()),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Windows ne sépare pas les onglets d'un même navigateur. Pour envoyer YouTube sur les écouteurs et Netflix sur le casque en même temps, utilisez deux navigateurs : par exemple Chrome et Edge (ou Firefox).",
                                )
                                .size(12.5)
                                .color(theme::text_muted()),
                            )
                            .wrap(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button_sized(ui, theme::primary(), "Voir l'aide", vec2(0.0, 32.0))
                            .clicked()
                        {
                            open_help = true;
                        }
                    });
                });
            });
        if open_help {
            self.page = Page::Help;
        }
    }
}

/// Données affichées pour une sortie dans la carte « Volume des sorties ».
pub(crate) struct VolumeRow {
    pub id: String,
    pub name: String,
    pub percent: u8,
    pub muted: bool,
    pub adjustable: bool,
    pub is_default: bool,
}

/// Affiche une sortie dans la carte « Volume des sorties ». Renvoie le volume
/// et l'état muet demandés par l'utilisateur, s'il a agi sur cette ligne.
fn output_volume_row(
    ui: &mut Ui,
    row: &VolumeRow,
    name_w: f32,
    slider_w: f32,
) -> (Option<u8>, Option<bool>) {
    let mut volume = None;
    let mut muted = None;
    ui.horizontal(|ui| {
        let (badge_bg, badge_fg, kind) = if row.muted {
            (theme::danger_bg(), theme::danger(), theme::IconKind::SpeakerMuted)
        } else {
            (theme::accent_soft(), theme::accent(), theme::IconKind::Speaker)
        };
        theme::icon_badge(ui, 34.0, badge_bg, badge_fg, kind);
        ui.add_space(2.0);
        ui.allocate_ui_with_layout(
            vec2(name_w, 38.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(1.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&row.name)
                            .size(13.5)
                            .strong()
                            .color(theme::text()),
                    )
                    .truncate(),
                );
                if row.is_default {
                    ui.label(
                        RichText::new("Sortie par défaut de Windows")
                            .size(11.0)
                            .color(theme::accent()),
                    );
                } else {
                    ui.label(
                        RichText::new("Sortie audio")
                            .size(11.0)
                            .color(theme::text_faint()),
                    );
                }
            },
        );
        if row.adjustable {
            if theme::mute_button(ui, &format!("mute-{}", row.id), row.muted) {
                muted = Some(!row.muted);
            }
            if let Some(value) = theme::volume_slider(
                ui,
                &format!("volume-{}", row.id),
                slider_w,
                row.percent,
                row.muted,
            ) {
                volume = Some(value);
            }
        } else {
            // Appareil sans contrôle de volume : mêmes colonnes, grisées.
            let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
            let inner = egui::Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
            theme::paint_icon(
                ui.painter(),
                inner,
                theme::IconKind::SpeakerMuted,
                theme::border_strong(),
            );
            ui.allocate_ui_with_layout(
                vec2(slider_w, 24.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Volume non réglable sur cet appareil")
                                .size(12.0)
                                .color(theme::text_faint()),
                        )
                        .truncate(),
                    );
                },
            );
        }
        ui.allocate_ui_with_layout(
            vec2(46.0, 24.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                if row.adjustable {
                    ui.label(
                        RichText::new(format!("{} %", row.percent))
                            .size(13.0)
                            .strong()
                            .color(if row.muted {
                                theme::text_faint()
                            } else {
                                theme::text()
                            }),
                    );
                } else {
                    ui.label(RichText::new("—").size(13.0).color(theme::text_faint()));
                }
            },
        );
    });
    (volume, muted)
}

// ---------------------------------------------------------------------------
// Éléments réutilisables
// ---------------------------------------------------------------------------

fn warning_banner(ui: &mut Ui, text: &str) {
    Frame::NONE
        .fill(theme::warn_bg())
        .stroke(Stroke::new(1.0, theme::warn_border()))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::icon_badge(
                    ui,
                    24.0,
                    theme::warn(),
                    theme::on_color(theme::warn()),
                    theme::IconKind::Warning,
                );
                ui.add(
                    egui::Label::new(RichText::new(text).size(13.0).color(theme::warn())).wrap(),
                );
            });
        });
}

pub(crate) fn default_device_combo(
    ui: &mut Ui,
    salt: &str,
    width: f32,
    devices: &Devices,
    flow: Flow,
) -> Option<String> {
    let list = devices.list(flow);
    let current = devices.default_id(flow);
    if list.is_empty() {
        Frame::NONE
            .fill(theme::inset_bg())
            .stroke(Stroke::new(1.0, theme::border()))
            .corner_radius(9)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(width);
                ui.label(
                    RichText::new("Aucun appareil détecté")
                        .size(13.0)
                        .color(theme::text_muted()),
                );
            });
        return None;
    }
    let selected = current
        .and_then(|id| devices.find(flow, id))
        .map(|device| device.name.clone())
        .unwrap_or_else(|| "Choisir un appareil".to_string());
    let options: Vec<(Option<String>, String)> = list
        .iter()
        .map(|device| (Some(device.id.clone()), device.name.clone()))
        .collect();
    let choice = theme::combo(
        ui,
        salt,
        width,
        &selected,
        theme::text(),
        theme::border_strong(),
        &options,
        current,
    )?;
    match choice {
        Some(id) => {
            let unchanged = current
                .map(|c| c.eq_ignore_ascii_case(&id))
                .unwrap_or(false);
            if unchanged { None } else { Some(id) }
        }
        None => None,
    }
}

/// Liste déroulante d'une application : « Par défaut », appareils disponibles,
/// et éventuellement l'appareil mémorisé devenu introuvable.
pub(crate) fn app_route_combo(
    ui: &mut Ui,
    salt: &str,
    width: f32,
    devices: &Devices,
    flow: Flow,
    current: Option<&str>,
) -> Option<Option<String>> {
    let mut options: Vec<(Option<String>, String)> = Vec::new();
    let missing = current.filter(|id| devices.find(flow, id).is_none());
    let default_label = match flow {
        Flow::Output => "Par défaut (sortie Windows)",
        Flow::Input => "Par défaut (micro Windows)",
    };
    if let Some(id) = missing {
        options.push((
            Some(id.to_string()),
            "Appareil introuvable (débranché ?)".to_string(),
        ));
    }
    options.push((None, default_label.to_string()));
    for device in devices.list(flow) {
        options.push((Some(device.id.clone()), device.name.clone()));
    }

    let default_name = devices
        .default_id(flow)
        .and_then(|id| devices.find(flow, id))
        .map(|device| device.name.clone());
    let (selected_text, text_color, border_color) = match current {
        None => (
            match &default_name {
                Some(name) => format!("Par défaut · {}", shorten(name, 22)),
                None => "Par défaut (Windows)".to_string(),
            },
            theme::text(),
            theme::border_strong(),
        ),
        Some(id) => match devices.find(flow, id) {
            Some(device) => (device.name.clone(), theme::text(), theme::border_strong()),
            None => (
                "Appareil introuvable (débranché ?)".to_string(),
                theme::danger(),
                theme::danger_hover(),
            ),
        },
    };

    let choice = theme::combo(
        ui,
        salt,
        width,
        &selected_text,
        text_color,
        border_color,
        &options,
        current,
    )?;
    let unchanged = match (&choice, current) {
        (None, None) => true,
        (Some(new), Some(old)) => new.eq_ignore_ascii_case(old),
        _ => false,
    };
    if unchanged { None } else { Some(choice) }
}

pub(crate) fn status_dot(ui: &mut Ui, color: Color32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
    ui.label(
        RichText::new(text)
            .size(11.0)
            .color(theme::text_muted()),
    );
}

/// Avatar de secours quand aucune icône n'a pu être extraite de l'exécutable.
pub(crate) fn app_avatar(ui: &mut Ui, info: &AppInfo) {
    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
    let hash = info
        .key
        .bytes()
        .fold(0u32, |acc, byte| acc.wrapping_mul(31).wrapping_add(byte as u32));
    let palette: [(u8, u8, u8); 5] = [
        (0x53, 0x53, 0xD4),
        (0x0D, 0x8F, 0x83),
        (0xC2, 0x56, 0x0C),
        (0x7C, 0x3A, 0xED),
        (0xBE, 0x18, 0x5D),
    ];
    let (r, g, b) = palette[(hash as usize) % palette.len()];
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(r, g, b));
    let letter = info
        .name
        .chars()
        .next()
        .and_then(|ch| ch.to_uppercase().next())
        .unwrap_or('?');
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter.to_string(),
        FontId::new(17.0, FontFamily::Proportional),
        Color32::WHITE,
    );
}
