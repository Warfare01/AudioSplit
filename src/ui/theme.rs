//! Thème visuel : couleurs, styles des widgets et icônes vectorielles dessinées
//! à la main (aucune police d'icônes externe n'est nécessaire).

use std::f32::consts::PI;

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Margin, Painter, Pos2,
    Response, RichText, Sense, Shape, Shadow, Stroke, TextStyle, Ui, pos2, vec2,
};

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

pub const BG: Color32 = Color32::from_rgb(0xF2, 0xF3, 0xF9);
pub const SIDEBAR_BG: Color32 = Color32::from_rgb(0x16, 0x19, 0x2E);
pub const SIDEBAR_CARD: Color32 = Color32::from_rgb(0x22, 0x26, 0x43);
pub const SIDEBAR_TEXT: Color32 = Color32::from_rgb(0xC3, 0xC8, 0xE0);
pub const SIDEBAR_MUTED: Color32 = Color32::from_rgb(0x8D, 0x94, 0xB6);
pub const SIDEBAR_ACCENT: Color32 = Color32::from_rgb(0xA5, 0xA7, 0xFF);

pub const CARD: Color32 = Color32::WHITE;
pub const BORDER: Color32 = Color32::from_rgb(0xE1, 0xE4, 0xF0);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0xC9, 0xCE, 0xE2);
pub const TEXT: Color32 = Color32::from_rgb(0x1B, 0x1F, 0x33);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x57, 0x5E, 0x78);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x86, 0x8C, 0xA5);

pub const ACCENT: Color32 = Color32::from_rgb(0x53, 0x53, 0xD4);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x45, 0x45, 0xBE);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0x3A, 0x3A, 0xA6);
pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(0x8B, 0x8D, 0xF0);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xEB, 0xEB, 0xFB);
pub const ACCENT_SOFT_HOVER: Color32 = Color32::from_rgb(0xDD, 0xDE, 0xF8);

pub const TEAL: Color32 = Color32::from_rgb(0x0D, 0x8F, 0x83);
pub const TEAL_SOFT: Color32 = Color32::from_rgb(0xE0, 0xF5, 0xF1);

pub const SUCCESS: Color32 = Color32::from_rgb(0x16, 0x8A, 0x3E);
pub const SUCCESS_BG: Color32 = Color32::from_rgb(0xE8, 0xF7, 0xEC);
pub const SUCCESS_BORDER: Color32 = Color32::from_rgb(0xBB, 0xE2, 0xC7);

pub const DANGER: Color32 = Color32::from_rgb(0xC8, 0x2A, 0x2A);
pub const DANGER_HOVER: Color32 = Color32::from_rgb(0xE5, 0x4B, 0x4B);
pub const DANGER_BG: Color32 = Color32::from_rgb(0xFD, 0xE9, 0xE9);
pub const DANGER_BORDER: Color32 = Color32::from_rgb(0xF3, 0xBF, 0xBF);

pub const WARN: Color32 = Color32::from_rgb(0x9A, 0x5B, 0x07);
pub const WARN_BG: Color32 = Color32::from_rgb(0xFE, 0xF4, 0xD8);
pub const WARN_BORDER: Color32 = Color32::from_rgb(0xF0, 0xD9, 0x9A);

pub const CHIP_BG: Color32 = Color32::from_rgb(0xF1, 0xF2, 0xF8);
pub const SERVICE_GREEN: Color32 = Color32::from_rgb(0x4A, 0xDE, 0x80);

pub const SLIDER_TRACK: Color32 = Color32::from_rgb(0xE3, 0xE6, 0xF2);
pub const SLIDER_TRACK_MUTED: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF5);
pub const SLIDER_FILL_MUTED: Color32 = Color32::from_rgb(0xB4, 0xBA, 0xD0);
pub const SLIDER_RING_MUTED: Color32 = Color32::from_rgb(0x9C, 0xA3, 0xBE);

// ---------------------------------------------------------------------------
// Style global
// ---------------------------------------------------------------------------

/// Applique la police, les tailles et les couleurs de base à tout le contexte egui.
pub fn install(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();

    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = Color32::from_rgb(0xF7, 0xF8, 0xFC);
    visuals.faint_bg_color = Color32::from_rgb(0xF6, 0xF7, 0xFB);
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = Color32::from_rgb(0xD9, 0xDA, 0xF8);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.warn_fg_color = WARN;
    visuals.error_fg_color = DANGER;

    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.weak_bg_fill = CARD;
    visuals.widgets.inactive.bg_fill = CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xF5, 0xF6, 0xFC);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0xF5, 0xF6, 0xFC);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_LIGHT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.weak_bg_fill = CARD;
    visuals.widgets.open.bg_fill = CARD;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);
    visuals.widgets.open.expansion = 0.0;

    visuals.window_corner_radius = CornerRadius::same(12);
    let shadow = Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(32),
    };
    visuals.window_shadow = shadow;
    visuals.popup_shadow = shadow;

    style.visuals = visuals;
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(12.0, 7.0);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.combo_width = 220.0;

    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(24.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );

    ctx.set_global_style(style);
}

// ---------------------------------------------------------------------------
// Cadres et textes
// ---------------------------------------------------------------------------

/// Ombre discrète utilisée par les cartes et les lignes d'application.
pub fn card_shadow() -> Shadow {
    Shadow {
        offset: [0, 2],
        blur: 8,
        spread: 0,
        color: Color32::from_rgba_premultiplied(24, 28, 64, 10),
    }
}

/// Carte blanche avec bordure fine, coins arrondis et ombre discrète.
pub fn card() -> Frame {
    Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14)
        .inner_margin(Margin::same(18))
        .shadow(card_shadow())
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(15.0).strong().color(TEXT));
}

pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.5).color(TEXT_MUTED));
}

// ---------------------------------------------------------------------------
// Boutons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct ButtonPalette {
    pub fill: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub text: Color32,
    pub border: Color32,
    pub border_hover: Color32,
}

pub const PRIMARY: ButtonPalette = ButtonPalette {
    fill: ACCENT,
    hover: ACCENT_HOVER,
    pressed: ACCENT_PRESSED,
    text: Color32::WHITE,
    border: ACCENT,
    border_hover: ACCENT_HOVER,
};

pub const SECONDARY: ButtonPalette = ButtonPalette {
    fill: CARD,
    hover: Color32::from_rgb(0xF5, 0xF6, 0xFC),
    pressed: ACCENT_SOFT,
    text: TEXT,
    border: BORDER_STRONG,
    border_hover: ACCENT,
};

pub const SOFT: ButtonPalette = ButtonPalette {
    fill: ACCENT_SOFT,
    hover: ACCENT_SOFT_HOVER,
    pressed: Color32::from_rgb(0xCF, 0xD1, 0xF3),
    text: ACCENT,
    border: ACCENT_SOFT,
    border_hover: ACCENT_LIGHT,
};

/// Bouton discret de la barre latérale sombre (texte clair sur fond foncé).
pub const SIDEBAR_BUTTON: ButtonPalette = ButtonPalette {
    fill: Color32::from_rgb(0x2C, 0x31, 0x52),
    hover: Color32::from_rgb(0x37, 0x3C, 0x64),
    pressed: Color32::from_rgb(0x41, 0x47, 0x76),
    text: Color32::from_rgb(0xE9, 0xEB, 0xF7),
    border: Color32::from_rgb(0x3A, 0x40, 0x66),
    border_hover: SIDEBAR_ACCENT,
};

pub const DANGER_SOFT: ButtonPalette = ButtonPalette {
    fill: DANGER_BG,
    hover: Color32::from_rgb(0xFB, 0xD7, 0xD7),
    pressed: Color32::from_rgb(0xF6, 0xC4, 0xC4),
    text: DANGER,
    border: DANGER_BG,
    border_hover: DANGER_BORDER,
};

pub const DANGER_SOLID: ButtonPalette = ButtonPalette {
    fill: DANGER,
    hover: DANGER_HOVER,
    pressed: Color32::from_rgb(0x9B, 0x1C, 0x1C),
    text: Color32::WHITE,
    border: DANGER,
    border_hover: DANGER_HOVER,
};

fn apply_palette(ui: &mut Ui, palette: ButtonPalette) {
    let widgets = &mut ui.style_mut().visuals.widgets;
    let states = [
        (&mut widgets.inactive, palette.fill, palette.border),
        (&mut widgets.hovered, palette.hover, palette.border_hover),
        (&mut widgets.active, palette.pressed, palette.border_hover),
        (&mut widgets.open, palette.hover, palette.border_hover),
    ];
    for (visual, fill, border) in states {
        visual.bg_fill = fill;
        visual.weak_bg_fill = fill;
        visual.bg_stroke = Stroke::new(1.0, border);
        visual.fg_stroke = Stroke::new(1.0, palette.text);
        visual.corner_radius = CornerRadius::same(9);
        visual.expansion = 0.0;
    }
}

/// Bouton standard (hauteur 34 px).
pub fn button(ui: &mut Ui, palette: ButtonPalette, text: &str) -> Response {
    button_sized(ui, palette, text, vec2(0.0, 34.0))
}

/// Bouton avec une taille minimale choisie.
pub fn button_sized(ui: &mut Ui, palette: ButtonPalette, text: &str, min_size: egui::Vec2) -> Response {
    let response = ui
        .scope(|ui| {
            apply_palette(ui, palette);
            ui.add(
                egui::Button::new(RichText::new(text).size(13.5).strong().color(palette.text))
                    .min_size(min_size)
                    .corner_radius(9),
            )
        })
        .inner;
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Petit bouton de la barre latérale sombre (hauteur 28 px, texte 12 px).
pub fn sidebar_button(ui: &mut Ui, text: &str) -> Response {
    let palette = SIDEBAR_BUTTON;
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = vec2(10.0, 5.0);
            apply_palette(ui, palette);
            ui.add(
                egui::Button::new(RichText::new(text).size(12.0).strong().color(palette.text))
                    .min_size(vec2(0.0, 28.0))
                    .corner_radius(8),
            )
        })
        .inner;
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Petite étiquette arrondie (« Actif », compteur…).
pub fn pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::NONE
        .fill(bg)
        .corner_radius(99)
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(fg));
        });
}

/// Pastille de résumé utilisée dans les cartes de profil.
pub fn chip(ui: &mut Ui, text: &str, warning: bool) {
    let (bg, fg) = if warning {
        (WARN_BG, WARN)
    } else {
        (CHIP_BG, TEXT_MUTED)
    };
    // Le texte est mesuré à l'avance : la puce est un bloc unique (une seule
    // taille allouée) que `horizontal_wrapped` peut renvoyer à la ligne.
    let font = FontId::new(12.0, FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let pad = vec2(9.0, 5.0);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    ui.painter().galley(rect.min + pad, galley, fg);
}

// ---------------------------------------------------------------------------
// Liste déroulante
// ---------------------------------------------------------------------------

/// Liste déroulante stylée.
///
/// `options` associe une valeur (`None` = « par défaut Windows ») à son libellé.
/// `current` est la valeur sélectionnée. Renvoie `Some(nouvelle_valeur)` quand
/// l'utilisateur choisit une autre entrée.
#[allow(clippy::too_many_arguments)]
pub fn combo(
    ui: &mut Ui,
    id_salt: &str,
    width: f32,
    selected_text: &str,
    selected_color: Color32,
    border_color: Color32,
    options: &[(Option<String>, String)],
    current: Option<&str>,
) -> Option<Option<String>> {
    let mut chosen: Option<Option<String>> = None;
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        for visual in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            visual.bg_fill = CARD;
            visual.weak_bg_fill = CARD;
            visual.corner_radius = CornerRadius::same(9);
            visual.expansion = 0.0;
        }
        widgets.inactive.bg_stroke = Stroke::new(1.0, border_color);
        widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_LIGHT);
        widgets.hovered.weak_bg_fill = Color32::from_rgb(0xF8, 0xF9, 0xFD);
        widgets.active.weak_bg_fill = ACCENT_SOFT;
        widgets.open.bg_stroke = Stroke::new(1.0, ACCENT);
        widgets.open.weak_bg_fill = Color32::from_rgb(0xF8, 0xF9, 0xFD);

        egui::ComboBox::from_id_salt(id_salt.to_string())
            .width(width)
            .truncate()
            .selected_text(
                RichText::new(selected_text)
                    .size(13.5)
                    .color(selected_color),
            )
            .show_ui(ui, |ui| {
                ui.set_min_width(width);
                for (value, label) in options {
                    let selected = value.as_deref() == current;
                    if ui
                        .selectable_label(selected, RichText::new(label).size(13.5))
                        .clicked()
                    {
                        chosen = Some(value.clone());
                    }
                }
            });
    });
    chosen
}

// ---------------------------------------------------------------------------
// Contrôles de volume
// ---------------------------------------------------------------------------

/// Curseur de volume (0 à 100 %). Renvoie la nouvelle valeur quand elle change
/// (clic sur la piste, glissement, ou flèches gauche/droite du clavier quand le
/// curseur a le focus).
pub fn volume_slider(
    ui: &mut Ui,
    id_salt: &str,
    width: f32,
    percent: u8,
    muted: bool,
) -> Option<u8> {
    let (rect, response) = ui
        .push_id(id_salt, |ui| {
            ui.allocate_exact_size(vec2(width, 24.0), Sense::click_and_drag())
        })
        .inner;
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let percent = percent.min(100);
    let painter = ui.painter();
    let pad = 8.0;
    let track_left = rect.left() + pad;
    let track_right = (rect.right() - pad).max(track_left + 1.0);
    let track_w = track_right - track_left;
    let mid_y = rect.center().y;
    let track_rect = egui::Rect::from_min_size(pos2(track_left, mid_y - 3.0), vec2(track_w, 6.0));
    let handle_x = track_left + (percent as f32 / 100.0) * track_w;
    let interacting = response.is_pointer_button_down_on() || response.dragged();
    let hovered = response.hovered();
    let focused = response.has_focus();
    let track_bg = if muted { SLIDER_TRACK_MUTED } else { SLIDER_TRACK };
    painter.rect_filled(track_rect, CornerRadius::same(3), track_bg);
    if percent > 0 {
        let fill_color = if muted {
            SLIDER_FILL_MUTED
        } else if interacting || hovered {
            ACCENT_HOVER
        } else {
            ACCENT
        };
        let fill_right = handle_x.clamp(track_left + 3.0, track_right);
        let fill = egui::Rect::from_min_max(track_rect.min, pos2(fill_right, track_rect.max.y));
        painter.rect_filled(fill, CornerRadius::same(3), fill_color);
    }
    let radius = if interacting || focused {
        8.0
    } else if hovered {
        7.5
    } else {
        7.0
    };
    let ring = if muted {
        SLIDER_RING_MUTED
    } else if interacting || hovered || focused {
        ACCENT_HOVER
    } else {
        ACCENT
    };
    painter.circle(
        pos2(handle_x, mid_y),
        radius,
        Color32::WHITE,
        Stroke::new(2.5, ring),
    );

    // Valeur demandée par le pointeur (clic rapide compris).
    if (interacting || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let t = ((pos.x - track_left) / track_w).clamp(0.0, 1.0);
        let next = (t * 100.0).round() as u8;
        if next != percent {
            return Some(next);
        }
    }

    // Flèches gauche/droite quand le curseur a le focus (après un clic).
    if focused {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let mut delta: i32 = 0;
        ui.input(|input| {
            if input.key_pressed(egui::Key::ArrowRight) {
                delta += 1;
            }
            if input.key_pressed(egui::Key::ArrowLeft) {
                delta -= 1;
            }
        });
        if delta != 0 {
            return Some((percent as i32 + delta).clamp(0, 100) as u8);
        }
    }
    None
}

/// Bouton « muet » d'une sortie : un clic coupe ou réactive le son.
pub fn mute_button(ui: &mut Ui, id_salt: &str, muted: bool) -> bool {
    let (rect, response) = ui
        .push_id(id_salt, |ui| {
            ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click())
        })
        .inner;
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if muted {
            "Réactiver le son"
        } else {
            "Couper le son"
        });
    let (bg, border, fg) = if muted {
        (DANGER_BG, DANGER_BORDER, DANGER)
    } else if response.hovered() {
        (SECONDARY.hover, ACCENT_LIGHT, TEXT)
    } else {
        (CARD, BORDER_STRONG, TEXT_MUTED)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(9),
        bg,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let inner = egui::Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
    paint_icon(
        painter,
        inner,
        if muted {
            IconKind::SpeakerMuted
        } else {
            IconKind::Speaker
        },
        fg,
    );
    response.clicked()
}

// ---------------------------------------------------------------------------
// Icônes vectorielles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Speaker,
    SpeakerMuted,
    Mic,
    Grid,
    Sliders,
    Help,
    Info,
    Check,
    Warning,
    Error,
}

/// Pastille ronde colorée contenant une icône vectorielle.
pub fn icon_badge(ui: &mut Ui, diameter: f32, bg: Color32, fg: Color32, kind: IconKind) {
    let (rect, _) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::hover());
    ui.painter().circle_filled(rect.center(), diameter / 2.0, bg);
    let inner = egui::Rect::from_center_size(rect.center(), vec2(diameter * 0.54, diameter * 0.54));
    paint_icon(ui.painter(), inner, kind, fg);
}

/// Dessine une icône vectorielle dans `rect`.
pub fn paint_icon(painter: &Painter, rect: egui::Rect, kind: IconKind, color: Color32) {
    let (l, t) = (rect.left(), rect.top());
    let (w, h) = (rect.width(), rect.height());
    let cx = l + 0.5 * w;
    let cy = t + 0.5 * h;
    let stroke_w = (w * 0.09).max(1.3);

    match kind {
        IconKind::Speaker | IconKind::SpeakerMuted => {
            let body = egui::Rect::from_min_max(
                pos2(l + 0.06 * w, t + 0.37 * h),
                pos2(l + 0.28 * w, t + 0.63 * h),
            );
            painter.rect_filled(body, CornerRadius::same(1), color);
            let cone = vec![
                pos2(l + 0.24 * w, t + 0.40 * h),
                pos2(l + 0.48 * w, t + 0.17 * h),
                pos2(l + 0.48 * w, t + 0.83 * h),
                pos2(l + 0.24 * w, t + 0.60 * h),
            ];
            painter.add(Shape::convex_polygon(cone, color, Stroke::NONE));
            if kind == IconKind::Speaker {
                for (radius, span) in [(0.17f32, 0.72f32), (0.32f32, 0.72f32)] {
                    let pts = arc_points(pos2(l + 0.46 * w, cy), radius * w, -span, span, 14);
                    painter.add(Shape::line(pts, Stroke::new(stroke_w, color)));
                }
            } else {
                let cross = Stroke::new((stroke_w * 1.15).max(1.5), color);
                painter.line_segment(
                    [
                        pos2(l + 0.66 * w, t + 0.34 * h),
                        pos2(l + 0.94 * w, t + 0.66 * h),
                    ],
                    cross,
                );
                painter.line_segment(
                    [
                        pos2(l + 0.94 * w, t + 0.34 * h),
                        pos2(l + 0.66 * w, t + 0.66 * h),
                    ],
                    cross,
                );
            }
        }
        IconKind::Mic => {
            let capsule = egui::Rect::from_center_size(
                pos2(cx, t + 0.35 * h),
                vec2(0.30 * w, 0.46 * h),
            );
            let cap_radius = (0.15f32 * w).round().max(1.0) as u8;
            painter.rect_filled(capsule, CornerRadius::same(cap_radius), color);
            let pts = arc_points(pos2(cx, t + 0.46 * h), 0.25 * w, 0.12, PI - 0.12, 16);
            painter.add(Shape::line(pts, Stroke::new(stroke_w, color)));
            painter.line_segment(
                [pos2(cx, t + 0.71 * h), pos2(cx, t + 0.86 * h)],
                Stroke::new(stroke_w, color),
            );
            painter.line_segment(
                [
                    pos2(cx - 0.17 * w, t + 0.86 * h),
                    pos2(cx + 0.17 * w, t + 0.86 * h),
                ],
                Stroke::new(stroke_w, color),
            );
        }
        IconKind::Grid => {
            let gap = 0.12 * w;
            let cell = (w - gap) / 2.0;
            let radius = (0.2f32 * cell).round().max(1.0) as u8;
            for (col, row) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                let cell_rect = egui::Rect::from_min_size(
                    pos2(l + col * (cell + gap), t + row * (cell + gap)),
                    vec2(cell, cell),
                );
                painter.rect_filled(cell_rect, CornerRadius::same(radius), color);
            }
        }
        IconKind::Sliders => {
            let rows = [(0.2f32, 0.68f32), (0.5f32, 0.32f32), (0.8f32, 0.58f32)];
            for (y, knob) in rows {
                let yy = t + y * h;
                painter.line_segment(
                    [pos2(l + 0.04 * w, yy), pos2(l + 0.96 * w, yy)],
                    Stroke::new(stroke_w, color),
                );
                painter.circle_filled(pos2(l + knob * w, yy), 0.16 * h, color);
            }
        }
        IconKind::Help => {
            painter.circle_stroke(rect.center(), w * 0.44, Stroke::new(stroke_w, color));
            painter.text(
                pos2(cx, cy + h * 0.04),
                Align2::CENTER_CENTER,
                "?",
                FontId::new(h * 0.66, FontFamily::Proportional),
                color,
            );
        }
        IconKind::Info => {
            painter.circle_filled(rect.center(), w * 0.5, color);
            let white = Color32::WHITE;
            painter.circle_filled(pos2(cx, t + 0.28 * h), 0.075 * w, white);
            painter.line_segment(
                [pos2(cx, t + 0.44 * h), pos2(cx, t + 0.74 * h)],
                Stroke::new(0.13 * w, white),
            );
        }
        IconKind::Check => {
            painter.circle_filled(rect.center(), w * 0.5, color);
            let white = Stroke::new((w * 0.13).max(1.5), Color32::WHITE);
            painter.add(Shape::line(
                vec![
                    pos2(l + 0.24 * w, t + 0.52 * h),
                    pos2(l + 0.43 * w, t + 0.70 * h),
                    pos2(l + 0.77 * w, t + 0.32 * h),
                ],
                white,
            ));
        }
        IconKind::Warning => {
            painter.circle_filled(rect.center(), w * 0.5, color);
            let white = Color32::WHITE;
            painter.line_segment(
                [pos2(cx, t + 0.24 * h), pos2(cx, t + 0.56 * h)],
                Stroke::new(0.13 * w, white),
            );
            painter.circle_filled(pos2(cx, t + 0.76 * h), 0.075 * w, white);
        }
        IconKind::Error => {
            painter.circle_filled(rect.center(), w * 0.5, color);
            let white = Stroke::new((w * 0.13).max(1.5), Color32::WHITE);
            painter.line_segment(
                [pos2(l + 0.30 * w, t + 0.30 * h), pos2(l + 0.70 * w, t + 0.70 * h)],
                white,
            );
            painter.line_segment(
                [pos2(l + 0.70 * w, t + 0.30 * h), pos2(l + 0.30 * w, t + 0.70 * h)],
                white,
            );
        }
    }
}

fn arc_points(center: Pos2, radius: f32, start: f32, end: f32, segments: usize) -> Vec<Pos2> {
    (0..=segments)
        .map(|i| {
            let angle = start + (end - start) * (i as f32 / segments as f32);
            pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Navigation (barre latérale sombre)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    Dashboard,
    Profiles,
    Help,
}

/// Ligne de navigation de la barre latérale. Renvoie `true` si elle est cliquée.
pub fn nav_item(
    ui: &mut Ui,
    selected: bool,
    icon: NavIcon,
    label: &str,
    badge: Option<String>,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    let painter = ui.painter();

    if selected {
        painter.rect_filled(rect, CornerRadius::same(10), Color32::from_white_alpha(24));
        let bar = egui::Rect::from_min_size(
            pos2(rect.left(), rect.top() + 9.0),
            vec2(3.0, rect.height() - 18.0),
        );
        painter.rect_filled(bar, CornerRadius::same(2), SIDEBAR_ACCENT);
    } else if hovered {
        painter.rect_filled(rect, CornerRadius::same(10), Color32::from_white_alpha(12));
    }

    let fg = if selected {
        Color32::WHITE
    } else if hovered {
        Color32::from_rgb(0xE9, 0xEB, 0xF7)
    } else {
        SIDEBAR_TEXT
    };
    let icon_rect =
        egui::Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(17.0, 17.0));
    let kind = match icon {
        NavIcon::Dashboard => IconKind::Grid,
        NavIcon::Profiles => IconKind::Sliders,
        NavIcon::Help => IconKind::Help,
    };
    paint_icon(painter, icon_rect, kind, fg);
    painter.text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(14.0, FontFamily::Proportional),
        fg,
    );
    if let Some(badge) = badge {
        let badge_rect = egui::Rect::from_center_size(
            pos2(rect.right() - 20.0, rect.center().y),
            vec2(24.0, 20.0),
        );
        painter.rect_filled(
            badge_rect,
            CornerRadius::same(10),
            Color32::from_white_alpha(if selected { 42 } else { 24 }),
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            badge,
            FontId::new(11.5, FontFamily::Proportional),
            fg,
        );
    }
    response.clicked()
}
