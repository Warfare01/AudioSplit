//! Page « Profils » : enregistrer les réglages actuels, appliquer un profil,
//! le réappliquer ou le supprimer (avec confirmation).

use eframe::egui;
use egui::{Align, FontFamily, FontId, Frame, Layout, Margin, RichText, Stroke, Ui, vec2};

use super::theme;
use super::{shorten, App, Page};
use crate::audio::{Devices, Flow};

impl App {
    pub(crate) fn profiles_page(&mut self, ui: &mut Ui) {
        self.delete_confirmation(ui);
        self.new_profile_card(ui);
        ui.add_space(18.0);

        if self.config.profiles.is_empty() {
            self.empty_profiles_card(ui);
            return;
        }

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Vos profils")
                    .size(16.0)
                    .strong()
                    .color(theme::text()),
            );
            ui.label(
                RichText::new(format!(
                    "{} enregistré(s) · cliquez sur Appliquer pour basculer",
                    self.config.profiles.len()
                ))
                .size(12.0)
                .color(theme::text_faint()),
            );
        });
        ui.add_space(6.0);

        let profiles = self.config.profiles.clone();
        let active = self.config.active_profile.clone();
        let devices = self.snapshot.devices.clone();
        let mut apply: Option<String> = None;
        let mut ask_delete: Option<String> = None;

        for profile in &profiles {
            let is_active = active
                .as_deref()
                .map(|name| name.eq_ignore_ascii_case(&profile.name))
                .unwrap_or(false);

            let frame = if is_active {
                Frame::NONE
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.6, theme::accent()))
                    .corner_radius(14)
                    .inner_margin(Margin::same(16))
                    .shadow(theme::card_shadow())
            } else {
                Frame::NONE
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border()))
                    .corner_radius(14)
                    .inner_margin(Margin::same(16))
                    .shadow(theme::card_shadow())
            };

            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&profile.name)
                            .size(15.5)
                            .strong()
                            .color(theme::text()),
                    );
                    if is_active {
                        theme::pill(ui, "Actif", theme::accent_soft(), theme::accent());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, theme::danger_soft(), "Supprimer").clicked() {
                            ask_delete = Some(profile.name.clone());
                        }
                        ui.add_space(2.0);
                        if is_active {
                            if theme::button(ui, theme::secondary(), "Réappliquer").clicked() {
                                apply = Some(profile.name.clone());
                            }
                        } else if theme::button(ui, theme::primary(), "Appliquer").clicked() {
                            apply = Some(profile.name.clone());
                        }
                    });
                });
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    let mut any_chip = false;
                    if let Some(id) = &profile.default_output {
                        let (label, missing) = device_chip_label(&devices, Flow::Output, id);
                        theme::chip(ui, &format!("Sortie par défaut : {label}"), missing);
                        any_chip = true;
                    }
                    if let Some(id) = &profile.default_input {
                        let (label, missing) = device_chip_label(&devices, Flow::Input, id);
                        theme::chip(ui, &format!("Micro par défaut : {label}"), missing);
                        any_chip = true;
                    }
                    for app in &profile.apps {
                        let raw_name = if app.display_name.is_empty() {
                            &app.exe
                        } else {
                            &app.display_name
                        };
                        let name = shorten(raw_name, 26);
                        let out_label = route_short_label(&devices, Flow::Output, app.output.as_deref());
                        let in_label = route_short_label(&devices, Flow::Input, app.input.as_deref());
                        let missing = route_missing(&devices, Flow::Output, app.output.as_deref())
                            || route_missing(&devices, Flow::Input, app.input.as_deref());
                        theme::chip(
                            ui,
                            &format!("{name} · sortie : {out_label} · micro : {in_label}"),
                            missing,
                        );
                        any_chip = true;
                    }
                    if !any_chip {
                        ui.label(
                            RichText::new("Profil vide")
                                .size(12.0)
                                .color(theme::text_faint()),
                        );
                    }
                });
            });
            ui.add_space(8.0);
        }

        if let Some(name) = apply {
            self.apply_profile(&name);
        }
        if let Some(name) = ask_delete {
            self.confirm_delete = Some(name);
        }
    }

    fn delete_confirmation(&mut self, ui: &mut Ui) {
        let Some(name) = self.confirm_delete.clone() else {
            return;
        };
        let mut cancel = false;
        let mut confirm = false;
        Frame::NONE
            .fill(theme::danger_bg())
            .stroke(Stroke::new(1.0, theme::danger_border()))
            .corner_radius(12)
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    theme::icon_badge(
                        ui,
                        26.0,
                        theme::danger(),
                        theme::on_color(theme::danger()),
                        theme::IconKind::Warning,
                    );
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("Supprimer le profil « {name} » ?"))
                                .size(14.0)
                                .strong()
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(
                                "Cette action est définitive. Les applications gardent leur routage actuel.",
                            )
                            .size(12.5)
                            .color(theme::text_muted()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, theme::danger_solid(), "Supprimer").clicked() {
                            confirm = true;
                        }
                        ui.add_space(2.0);
                        if theme::button(ui, theme::secondary(), "Annuler").clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        ui.add_space(12.0);
        if confirm {
            self.confirm_delete_profile();
        } else if cancel {
            self.confirm_delete = None;
        }
    }

    fn new_profile_card(&mut self, ui: &mut Ui) {
        let mut save_clicked = false;
        let path = self.config_path.clone();
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Enregistrer les réglages actuels");
            theme::muted(
                ui,
                "Le profil mémorise la sortie et le micro par défaut de Windows, ainsi que la sortie et le micro de chaque application détectée.",
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let button_w = 190.0;
                let edit_w = (ui.available_width() - button_w - 10.0).max(220.0);
                if profile_name_field(ui, &mut self.profile_name_input, edit_w) {
                    save_clicked = true;
                }
                if theme::button_sized(
                    ui,
                    theme::primary(),
                    "Enregistrer le profil",
                    vec2(button_w, 38.0),
                )
                .clicked()
                {
                    save_clicked = true;
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Fichier des profils : {path}"))
                    .size(11.0)
                    .color(theme::text_faint()),
            );
        });
        if save_clicked {
            self.save_current_as_profile();
        }
    }

    fn empty_profiles_card(&mut self, ui: &mut Ui) {
        let mut go_dashboard = false;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(14.0);
                theme::icon_badge(
                    ui,
                    60.0,
                    theme::accent_soft(),
                    theme::accent(),
                    theme::IconKind::Sliders,
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Aucun profil enregistré")
                        .size(16.0)
                        .strong()
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new(
                        "Réglez la sortie et le micro de vos applications dans le tableau de bord, puis enregistrez la combinaison ici. Exemple : « Jeu + navigateur ».",
                    )
                    .size(13.0)
                    .color(theme::text_muted()),
                );
                ui.add_space(10.0);
                if theme::button(ui, theme::soft(), "Aller au tableau de bord").clicked() {
                    go_dashboard = true;
                }
                ui.add_space(14.0);
            });
        });
        if go_dashboard {
            self.page = Page::Dashboard;
        }
    }
}

/// Champ de saisie du nom d'un profil (partagé avec le panneau rapide).
/// Renvoie vrai quand l'utilisateur appuie sur Entrée dans le champ.
pub(crate) fn profile_name_field(ui: &mut Ui, input: &mut String, width: f32) -> bool {
    let response = ui.add(
        egui::TextEdit::singleline(input)
            .hint_text("Nom du profil, ex. « Jeu + navigateur »")
            .desired_width(width)
            .font(FontId::new(14.0, FontFamily::Proportional))
            .text_color(theme::text())
            .frame(
                // La marge interne est portée par le cadre : quand un cadre
                // personnalisé est fourni, `.margin()` est ignoré.
                Frame::NONE
                    .fill(theme::surface())
                    .stroke(Stroke::new(1.0, theme::border_strong()))
                    .corner_radius(9)
                    .inner_margin(Margin::symmetric(12, 9)),
            ),
    );
    response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn route_missing(devices: &Devices, flow: Flow, route: Option<&str>) -> bool {
    route
        .map(|id| devices.find(flow, id).is_none())
        .unwrap_or(false)
}

fn device_chip_label(devices: &Devices, flow: Flow, id: &str) -> (String, bool) {
    match devices.find(flow, id) {
        Some(device) => (shorten(&device.name, 26), false),
        None => ("appareil introuvable".to_string(), true),
    }
}

fn route_short_label(devices: &Devices, flow: Flow, route: Option<&str>) -> String {
    match route {
        None => "par défaut".to_string(),
        Some(id) => device_chip_label(devices, flow, id).0,
    }
}
