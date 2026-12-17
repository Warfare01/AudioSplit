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
                            theme::ACCENT_SOFT,
                            theme::ACCENT,
                            theme::IconKind::Speaker,
                        );
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Sortie par défaut")
                                    .size(13.5)
                                    .strong()
                                    .color(theme::TEXT),
                            );
                            ui.label(
                                RichText::new("Son système, jeux, musique")
                                    .size(11.5)
                                    .color(theme::TEXT_MUTED),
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
                    Stroke::new(1.0, theme::BORDER),
                );
                ui.add_space(gap);

                // --- Entrée ---
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.horizontal(|ui| {
                        theme::icon_badge(
                            ui,
                            38.0,
                            theme::TEAL_SOFT,
                            theme::TEAL,
                            theme::IconKind::Mic,
                        );
                        ui.add_space(2.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Entrée par défaut")
                                    .size(13.5)
                                    .strong()
                                    .color(theme::TEXT),
                            );
                            ui.label(
                                RichText::new("Micro des appels et enregistrements")
                                    .size(11.5)
                                    .color(theme::TEXT_MUTED),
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
                    .color(theme::TEXT),
            );
            if !apps.is_empty() {
                theme::pill(ui, &apps.len().to_string(), theme::ACCENT_SOFT, theme::ACCENT);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("Les changements s'appliquent immédiatement")
                        .size(12.0)
                        .color(theme::TEXT_FAINT),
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
                            .color(theme::TEXT_FAINT),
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
                                        .color(theme::TEAL),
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
                                        .color(theme::ACCENT),
                                );
                            },
                        );
                    });
                });
            });
        ui.add_space(4.0);

        let mut change: Option<(String, Flow, Option<String>)> = None;
        for app in &apps {
            Frame::NONE
                .fill(theme::CARD)
                .stroke(Stroke::new(1.0, theme::BORDER))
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
                                                .color(theme::TEXT),
                                        )
                                        .truncate(),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&app.info.exe)
                                                    .size(11.5)
                                                    .color(theme::TEXT_FAINT),
                                            )
                                            .truncate(),
                                        );
                                        if app.is_playing() {
                                            status_dot(ui, theme::ACCENT, "Son en cours");
                                        }
                                        if app.is_recording() {
                                            status_dot(ui, theme::TEAL, "Micro actif");
                                        }
                                    });
                                });
                            },
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let current_in = app.input_route.as_deref();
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
                            let current_out = app.output_route.as_deref();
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
                });
            ui.add_space(2.0);
        }

        if let Some((key, flow, device)) = change {
            self.on_app_route_change(&key, flow, device);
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
                    theme::ACCENT_SOFT,
                    theme::ACCENT,
                    theme::IconKind::Speaker,
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Aucune application audio détectée")
                        .size(16.0)
                        .strong()
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new(
                        "Lancez une vidéo, un jeu ou un appel : l'application apparaîtra ici en quelques secondes.",
                    )
                    .size(13.0)
                    .color(theme::TEXT_MUTED),
                );
                ui.add_space(10.0);
                if theme::button(ui, theme::SECONDARY, "Actualiser maintenant").clicked() {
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
            .fill(theme::ACCENT_SOFT)
            .stroke(Stroke::new(1.0, Color32::from_rgb(0xD6, 0xD8, 0xF5)))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    theme::icon_badge(
                        ui,
                        30.0,
                        theme::ACCENT,
                        Color32::WHITE,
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
                                .color(theme::TEXT),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Windows ne sépare pas les onglets d'un même navigateur. Pour envoyer YouTube sur les écouteurs et Netflix sur le casque en même temps, utilisez deux navigateurs : par exemple Chrome et Edge (ou Firefox).",
                                )
                                .size(12.5)
                                .color(theme::TEXT_MUTED),
                            )
                            .wrap(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button_sized(ui, theme::PRIMARY, "Voir l'aide", vec2(0.0, 32.0))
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

// ---------------------------------------------------------------------------
// Éléments réutilisables
// ---------------------------------------------------------------------------

fn warning_banner(ui: &mut Ui, text: &str) {
    Frame::NONE
        .fill(theme::WARN_BG)
        .stroke(Stroke::new(1.0, theme::WARN_BORDER))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                theme::icon_badge(
                    ui,
                    24.0,
                    theme::WARN,
                    Color32::WHITE,
                    theme::IconKind::Warning,
                );
                ui.add(
                    egui::Label::new(RichText::new(text).size(13.0).color(theme::WARN)).wrap(),
                );
            });
        });
}

fn default_device_combo(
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
            .fill(Color32::from_rgb(0xF7, 0xF8, 0xFC))
            .stroke(Stroke::new(1.0, theme::BORDER))
            .corner_radius(9)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(width);
                ui.label(
                    RichText::new("Aucun appareil détecté")
                        .size(13.0)
                        .color(theme::TEXT_MUTED),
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
        theme::TEXT,
        theme::BORDER_STRONG,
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
fn app_route_combo(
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
            theme::TEXT,
            theme::BORDER_STRONG,
        ),
        Some(id) => match devices.find(flow, id) {
            Some(device) => (device.name.clone(), theme::TEXT, theme::BORDER_STRONG),
            None => (
                "Appareil introuvable (débranché ?)".to_string(),
                theme::DANGER,
                theme::DANGER_HOVER,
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

fn status_dot(ui: &mut Ui, color: Color32, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
    ui.label(
        RichText::new(text)
            .size(11.0)
            .color(theme::TEXT_MUTED),
    );
}

/// Avatar de secours quand aucune icône n'a pu être extraite de l'exécutable.
fn app_avatar(ui: &mut Ui, info: &AppInfo) {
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
