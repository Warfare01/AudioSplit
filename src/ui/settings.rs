//! Page « Paramètres » : thème de l'interface, lancement avec Windows,
//! fermeture vers la zone de notification, raccourci du panneau et dossier
//! des réglages.

use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Layout, Margin,
    Painter, RichText, Sense, Stroke, Ui, vec2,
};

use super::theme;
use super::{App, ShortcutAction};
use crate::audio::Notice;
use crate::config::{Config, ThemeChoice};
use crate::hotkey::Shortcut;

impl App {
    pub(crate) fn settings_page(&mut self, ui: &mut Ui) {
        let current_theme = self.config.theme;
        let mut chosen_theme: Option<ThemeChoice> = None;

        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Apparence");
            theme::muted(
                ui,
                "Choisissez le thème de l'interface. Le changement s'applique immédiatement, y compris au panneau rapide.",
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let width = ((ui.available_width() - 2.0 * spacing) / 3.0)
                    .floor()
                    .max(140.0);
                for choice in [ThemeChoice::Light, ThemeChoice::Dark, ThemeChoice::System] {
                    if theme_option(ui, choice, choice == current_theme, width) {
                        chosen_theme = Some(choice);
                    }
                }
            });
            ui.add_space(6.0);
            let description = match current_theme {
                ThemeChoice::Light => "Thème clair : fonds clairs et texte foncé.",
                ThemeChoice::Dark => "Thème sombre : fonds foncés et texte clair.",
                ThemeChoice::System => {
                    "Mode Système : AudioSplit suit le réglage clair ou sombre de Windows (Paramètres > Personnalisation > Couleurs)."
                }
            };
            theme::muted(ui, description);
        });
        if let Some(choice) = chosen_theme {
            self.set_theme(choice, ui.ctx());
        }
        ui.add_space(16.0);

        // --- Démarrage avec Windows
        let startup_enabled = self.startup_enabled;
        let startup_mismatch = startup_enabled && !self.startup_matches_exe;
        let mut toggle_startup = false;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Démarrage avec Windows");
            theme::muted(
                ui,
                "Lancez AudioSplit automatiquement à l'ouverture de votre session Windows. Aucun droit administrateur n'est demandé.",
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Lancer AudioSplit à l'ouverture de Windows")
                            .size(13.5)
                            .strong()
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(if startup_enabled { "Activé" } else { "Désactivé" })
                            .size(12.0)
                            .strong()
                            .color(if startup_enabled {
                                theme::success()
                            } else {
                                theme::text_muted()
                            }),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::toggle_switch(ui, "startup-toggle", startup_enabled)
                        .on_hover_text(if startup_enabled {
                            "Ne plus lancer AudioSplit à l'ouverture de Windows."
                        } else {
                            "Lancer AudioSplit à l'ouverture de Windows."
                        })
                        .clicked()
                    {
                        toggle_startup = true;
                    }
                });
            });
            if startup_mismatch {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Le lancement automatique pointe vers une autre copie d'AudioSplit. Désactivez puis réactivez l'option pour enregistrer cette copie.",
                    )
                    .size(12.0)
                    .color(theme::warn()),
                );
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Windows peut désactiver ce lancement dans le Gestionnaire des tâches, onglet « Applications au démarrage ».",
                )
                .size(11.5)
                .color(theme::text_faint()),
            );
        });
        if toggle_startup {
            self.set_startup_enabled(!startup_enabled);
        }
        ui.add_space(16.0);

        // --- Fenêtre et zone de notification
        let tray_available = self._tray.is_some();
        let close_to_tray = self.config.close_to_tray;
        let mut toggle_close: Option<bool> = None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Fenêtre et zone de notification");
            if tray_available {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(
                                "Fermer la fenêtre laisse AudioSplit actif dans la zone de notification",
                            )
                            .size(13.5)
                            .strong()
                            .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(
                                "Désactivée, fermer la fenêtre quitte AudioSplit : le raccourci du panneau s'arrête, les routages par application sont retirés et les appareils par défaut changés par AudioSplit sont rétablis.",
                            )
                            .size(12.0)
                            .color(theme::text_muted()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::toggle_switch(ui, "close-to-tray-toggle", close_to_tray)
                            .on_hover_text(if close_to_tray {
                                "Fermer la fenêtre quitte complètement AudioSplit."
                            } else {
                                "Fermer la fenêtre laisse AudioSplit dans la zone de notification."
                            })
                            .clicked()
                        {
                            toggle_close = Some(!close_to_tray);
                        }
                    });
                });
            } else {
                theme::muted(
                    ui,
                    "La zone de notification n'est pas disponible : fermer la fenêtre quitte AudioSplit.",
                );
            }
        });
        if let Some(value) = toggle_close {
            self.set_close_to_tray(value);
        }
        ui.add_space(16.0);

        // --- Raccourci du panneau rapide
        let shortcut = self.current_shortcut();
        let default = Shortcut::default();
        let capturing = self.shortcut_capture;
        let hook_available = self.hotkeys.is_some();
        let mut action = ShortcutAction::None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Raccourci du panneau rapide");
            theme::muted(
                ui,
                "Ce raccourci global affiche ou masque le panneau rapide, même fenêtre principale masquée. Il fonctionne sans pavé numérique : choisissez par exemple Ctrl + Alt + P.",
            );
            ui.add_space(10.0);
            if capturing {
                Frame::NONE
                    .fill(theme::accent_soft())
                    .stroke(Stroke::new(1.0, theme::accent_light()))
                    .corner_radius(10)
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(
                                "Appuyez sur le nouveau raccourci, puis relâchez les touches.",
                            )
                            .size(13.0)
                            .strong()
                            .color(theme::accent()),
                        );
                        ui.label(
                            RichText::new("Par exemple Ctrl + Alt + P. Échap annule.")
                                .size(12.0)
                                .color(theme::text_muted()),
                        );
                    });
                ui.add_space(8.0);
                if theme::button(ui, theme::soft(), "Annuler").clicked() {
                    action = ShortcutAction::Cancel;
                }
            } else {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(shortcut.label())
                            .size(14.0)
                            .strong()
                            .color(theme::text()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if hook_available {
                            if shortcut != default
                                && theme::button_sized(
                                    ui,
                                    theme::soft(),
                                    "Par défaut",
                                    vec2(0.0, 32.0),
                                )
                                .on_hover_text("Revenir à Ctrl + Num 9 + Num 8.")
                                .clicked()
                            {
                                action = ShortcutAction::Reset;
                            }
                            ui.add_space(2.0);
                            if theme::button_sized(
                                ui,
                                theme::secondary(),
                                "Changer",
                                vec2(0.0, 32.0),
                            )
                            .on_hover_text("Choisir un autre raccourci.")
                            .clicked()
                            {
                                action = ShortcutAction::Begin;
                            }
                        }
                    });
                });
                if !hook_available {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Le raccourci clavier global n'est pas disponible sur ce système. Utilisez le bouton « Panneau rapide » de la fenêtre principale.",
                        )
                        .size(12.0)
                        .color(theme::warn()),
                    );
                }
            }
        });
        self.run_shortcut_action(action);
        ui.add_space(16.0);

        // --- Fichier de réglages
        let path = self.config_path.clone();
        let profile_count = self.config.profiles.len();
        let mut open_folder = false;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section_title(ui, "Fichier de réglages");
            theme::muted(
                ui,
                "Les profils, le thème, le raccourci et l'option de fermeture sont enregistrés dans ce fichier. Le supprimer remet ces réglages dans leur état d'origine ; le lancement avec Windows, lui, est enregistré dans le registre de l'utilisateur.",
            );
            ui.add_space(10.0);
            Frame::NONE
                .fill(theme::inset_bg())
                .stroke(Stroke::new(1.0, theme::border()))
                .corner_radius(9)
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(RichText::new(&path).size(12.0).color(theme::text()))
                            .truncate(),
                    )
                    .on_hover_text(&path);
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if theme::button(ui, theme::secondary(), "Ouvrir le dossier").clicked() {
                    open_folder = true;
                }
                ui.label(
                    RichText::new(format!("{profile_count} profil(s) enregistré(s)"))
                        .size(12.0)
                        .color(theme::text_faint()),
                );
            });
        });
        if open_folder {
            self.open_settings_folder();
        }
    }

    /// Applique et enregistre un thème choisi dans les paramètres.
    pub(crate) fn set_theme(&mut self, choice: ThemeChoice, ctx: &egui::Context) {
        if self.config.theme == choice {
            return;
        }
        let previous = self.config.theme;
        self.config.theme = choice;
        if self.save_config() {
            let dark = choice.resolve_dark();
            theme::set_dark(dark);
            theme::install(ctx);
            self.theme_watch.set_enabled(choice == ThemeChoice::System);
            ctx.request_repaint();
            self.push_toast(Notice::success(format!("Thème : {}.", choice.label())));
        } else {
            self.config.theme = previous;
        }
    }

    /// En mode Système, applique le thème clair ou sombre actuel de Windows.
    pub(crate) fn sync_system_theme(&mut self, ctx: &egui::Context) {
        let dark = crate::system::system_prefers_dark();
        if theme::set_dark(dark) {
            theme::install(ctx);
            ctx.request_repaint();
        }
    }

    /// Active ou désactive le lancement d'AudioSplit à l'ouverture de Windows.
    pub(crate) fn set_startup_enabled(&mut self, enabled: bool) {
        match crate::system::set_startup(enabled) {
            Ok(()) => {
                self.startup_enabled = enabled;
                self.startup_matches_exe = enabled;
                if enabled {
                    self.push_toast(Notice::success(
                        "AudioSplit se lancera à l'ouverture de Windows.",
                    ));
                } else {
                    self.push_toast(Notice::info(
                        "AudioSplit ne se lancera plus à l'ouverture de Windows.",
                    ));
                }
            }
            Err(error) => self.push_toast(Notice::error(error)),
        }
    }

    /// Choisit si fermer la fenêtre laisse AudioSplit dans la zone de notification.
    pub(crate) fn set_close_to_tray(&mut self, enabled: bool) {
        if self.config.close_to_tray == enabled {
            return;
        }
        let previous = self.config.close_to_tray;
        self.config.close_to_tray = enabled;
        if self.save_config() {
            if enabled {
                self.push_toast(Notice::info(
                    "Fermer la fenêtre laissera AudioSplit actif dans la zone de notification.",
                ));
            } else {
                self.push_toast(Notice::info("Fermer la fenêtre quittera AudioSplit."));
            }
        } else {
            self.config.close_to_tray = previous;
        }
    }

    /// Ouvre le dossier des réglages dans l'Explorateur Windows.
    pub(crate) fn open_settings_folder(&mut self) {
        let dir = Config::dir();
        if let Err(error) = std::fs::create_dir_all(&dir) {
            self.push_toast(Notice::error(format!(
                "Impossible de créer le dossier de réglages « {} » : {error}",
                dir.display()
            )));
            return;
        }
        if let Err(error) = std::process::Command::new("explorer.exe").arg(&dir).spawn() {
            self.push_toast(Notice::error(format!(
                "Impossible d'ouvrir le dossier de réglages : {error}"
            )));
        }
    }
}

/// Case de choix d'un thème, avec un aperçu miniature. Renvoie vrai si elle
/// est cliquée.
fn theme_option(ui: &mut Ui, choice: ThemeChoice, selected: bool, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 78.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let p = theme::palette();
    let hovered = response.hovered();
    let (fill, stroke_color, stroke_w) = if selected {
        (p.accent_soft, p.accent, 2.0)
    } else if hovered {
        (p.surface_hover, p.accent_light, 1.0)
    } else {
        (p.surface, p.border_strong, 1.0)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(12),
        fill,
        Stroke::new(stroke_w, stroke_color),
        egui::StrokeKind::Inside,
    );

    // Aperçu miniature du thème (deux moitiés pour le mode Système).
    let preview = egui::Rect::from_min_size(rect.min + vec2(12.0, 19.0), vec2(58.0, 40.0));
    match choice {
        ThemeChoice::Light => paint_theme_preview(painter, preview, &theme::LIGHT),
        ThemeChoice::Dark => paint_theme_preview(painter, preview, &theme::DARK),
        ThemeChoice::System => {
            let mid = preview.center().x;
            let left = egui::Rect::from_min_max(preview.min, egui::pos2(mid, preview.max.y));
            let right = egui::Rect::from_min_max(egui::pos2(mid, preview.min.y), preview.max);
            let left_painter = painter.with_clip_rect(left.intersect(painter.clip_rect()));
            paint_theme_preview(&left_painter, preview, &theme::LIGHT);
            let right_painter = painter.with_clip_rect(right.intersect(painter.clip_rect()));
            paint_theme_preview(&right_painter, preview, &theme::DARK);
        }
    }
    // Contour net autour de l'aperçu, y compris au milieu du mode Système.
    painter.rect(
        preview,
        CornerRadius::same(7),
        Color32::TRANSPARENT,
        Stroke::new(1.0, p.border_strong),
        egui::StrokeKind::Inside,
    );

    let text_x = preview.right() + 10.0;
    painter.text(
        egui::pos2(text_x, rect.top() + 31.0),
        Align2::LEFT_CENTER,
        choice.label(),
        FontId::new(14.0, FontFamily::Proportional),
        p.text,
    );
    let subtitle = match choice {
        ThemeChoice::Light => "Fond clair",
        ThemeChoice::Dark => "Fond sombre",
        ThemeChoice::System => "Suit Windows",
    };
    painter.text(
        egui::pos2(text_x, rect.top() + 50.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::new(11.0, FontFamily::Proportional),
        p.text_muted,
    );

    // Pastille et coche quand le thème est sélectionné.
    if selected {
        let center = egui::pos2(rect.right() - 17.0, rect.top() + 17.0);
        painter.circle_filled(center, 9.0, p.accent);
        let check = Stroke::new(1.7, theme::on_color(p.accent));
        painter.line_segment([center + vec2(-4.0, 0.2), center + vec2(-1.2, 3.0)], check);
        painter.line_segment([center + vec2(-1.2, 3.0), center + vec2(4.2, -3.0)], check);
    }
    response.clicked()
}

/// Dessine une miniature de l'interface avec les couleurs d'une palette.
fn paint_theme_preview(painter: &Painter, rect: egui::Rect, colors: &theme::Palette) {
    painter.rect_filled(rect, CornerRadius::same(7), colors.bg);
    let card = egui::Rect::from_min_max(rect.min + vec2(5.0, 5.0), rect.max - vec2(5.0, 5.0));
    painter.rect(
        card,
        CornerRadius::same(4),
        colors.surface,
        Stroke::new(1.0, colors.border),
        egui::StrokeKind::Inside,
    );
    let inner_w = card.width() - 10.0;
    let accent_bar = egui::Rect::from_min_size(card.min + vec2(5.0, 5.0), vec2(14.0, 4.0));
    painter.rect_filled(accent_bar, CornerRadius::same(2), colors.accent);
    let line1 = egui::Rect::from_min_size(card.min + vec2(5.0, 13.0), vec2(inner_w, 3.0));
    painter.rect_filled(line1, CornerRadius::same(1), colors.text_muted);
    let line2 = egui::Rect::from_min_size(card.min + vec2(5.0, 19.0), vec2(inner_w * 0.65, 3.0));
    painter.rect_filled(line2, CornerRadius::same(1), colors.border_strong);
}
