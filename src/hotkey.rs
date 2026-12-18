//! Raccourci clavier global : affiche ou masque le panneau rapide.
//!
//! Windows ne sait pas enregistrer un raccourci à plusieurs touches avec
//! `RegisterHotKey` (une seule touche de base). On installe donc un crochet
//! clavier de bas niveau (`WH_KEYBOARD_LL`) dans un fil dédié qui possède sa
//! propre boucle de messages. Le crochet ne bloque aucune touche : les touches
//! continuent d'arriver aux autres applications.
//!
//! Un raccourci est un ensemble de modificateurs (Ctrl, Alt, Maj, Windows) et
//! de touches (1 à [`MAX_KEYS`]) maintenus enfoncés en même temps. Le raccourci
//! par défaut est `Ctrl + Num 9 + Num 8` : maintenir Ctrl, puis appuyer sur 9
//! et 8 du pavé numérique. La capture d'un nouveau raccourci se fait aussi par
//! ce crochet : l'utilisateur appuie sur les touches, puis les relâche.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

/// Nombre maximal de touches (hors modificateurs) dans un raccourci.
pub const MAX_KEYS: usize = 4;

/// Codes de touches virtuelles Windows utilisés par le module (valeurs Win32).
mod vk {
    pub const BACK: u16 = 0x08;
    pub const TAB: u16 = 0x09;
    #[cfg(test)]
    pub const CLEAR: u16 = 0x0C;
    pub const ENTER: u16 = 0x0D;
    pub const SHIFT: u16 = 0x10;
    pub const CONTROL: u16 = 0x11;
    pub const MENU: u16 = 0x12;
    pub const PAUSE: u16 = 0x13;
    pub const CAPITAL: u16 = 0x14;
    pub const ESCAPE: u16 = 0x1B;
    pub const SPACE: u16 = 0x20;
    pub const PRIOR: u16 = 0x21;
    pub const NEXT: u16 = 0x22;
    pub const END: u16 = 0x23;
    pub const HOME: u16 = 0x24;
    pub const LEFT: u16 = 0x25;
    pub const UP: u16 = 0x26;
    pub const RIGHT: u16 = 0x27;
    pub const DOWN: u16 = 0x28;
    pub const SNAPSHOT: u16 = 0x2C;
    pub const INSERT: u16 = 0x2D;
    pub const DELETE: u16 = 0x2E;
    pub const LWIN: u16 = 0x5B;
    pub const RWIN: u16 = 0x5C;
    pub const APPS: u16 = 0x5D;
    pub const NUMPAD0: u16 = 0x60;
    pub const MULTIPLY: u16 = 0x6A;
    pub const ADD: u16 = 0x6B;
    pub const SUBTRACT: u16 = 0x6D;
    pub const DECIMAL: u16 = 0x6E;
    pub const DIVIDE: u16 = 0x6F;
    pub const F1: u16 = 0x70;
    pub const F24: u16 = 0x87;
    pub const NUMLOCK: u16 = 0x90;
    pub const SCROLL: u16 = 0x91;
    pub const LSHIFT: u16 = 0xA0;
    pub const RSHIFT: u16 = 0xA1;
    pub const LCONTROL: u16 = 0xA2;
    pub const RCONTROL: u16 = 0xA3;
    pub const LMENU: u16 = 0xA4;
    pub const RMENU: u16 = 0xA5;
    pub const VOLUME_MUTE: u16 = 0xAD;
    pub const VOLUME_DOWN: u16 = 0xAE;
    pub const VOLUME_UP: u16 = 0xAF;
    pub const MEDIA_NEXT: u16 = 0xB0;
    pub const MEDIA_PREV: u16 = 0xB1;
    pub const MEDIA_STOP: u16 = 0xB2;
    pub const MEDIA_PLAY: u16 = 0xB3;
}

/// Touches nommées : jeton du fichier de réglages, code virtuel, libellé français.
const NAMED_KEYS: &[(&str, u16, &str)] = &[
    ("Space", vk::SPACE, "Espace"),
    ("Enter", vk::ENTER, "Entrée"),
    ("Tab", vk::TAB, "Tab"),
    ("Backspace", vk::BACK, "Retour arrière"),
    ("Escape", vk::ESCAPE, "Échap"),
    ("Insert", vk::INSERT, "Inser"),
    ("Delete", vk::DELETE, "Suppr"),
    ("Home", vk::HOME, "Origine"),
    ("End", vk::END, "Fin"),
    ("PageUp", vk::PRIOR, "Page préc."),
    ("PageDown", vk::NEXT, "Page suiv."),
    ("Up", vk::UP, "Flèche haut"),
    ("Down", vk::DOWN, "Flèche bas"),
    ("Left", vk::LEFT, "Flèche gauche"),
    ("Right", vk::RIGHT, "Flèche droite"),
    ("CapsLock", vk::CAPITAL, "Verr. maj"),
    ("NumLock", vk::NUMLOCK, "Verr. num"),
    ("ScrollLock", vk::SCROLL, "Arrêt défil"),
    ("PrintScreen", vk::SNAPSHOT, "Impr. écran"),
    ("Pause", vk::PAUSE, "Pause"),
    ("Apps", vk::APPS, "Menu"),
    ("VolumeMute", vk::VOLUME_MUTE, "Volume muet"),
    ("VolumeDown", vk::VOLUME_DOWN, "Volume -"),
    ("VolumeUp", vk::VOLUME_UP, "Volume +"),
    ("MediaNext", vk::MEDIA_NEXT, "Piste suivante"),
    ("MediaPrev", vk::MEDIA_PREV, "Piste précédente"),
    ("MediaStop", vk::MEDIA_STOP, "Stop"),
    ("MediaPlay", vk::MEDIA_PLAY, "Lecture/Pause"),
];

/// Événements envoyés par le fil du crochet clavier à l'interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyEvent {
    /// Le raccourci vient d'être pressé en entier : afficher ou masquer le panneau.
    Toggle,
    /// Nouveau raccourci capturé (toutes les touches ont été relâchées).
    Captured(Shortcut),
    /// Capture refusée : message d'explication en français.
    CaptureInvalid(String),
    /// Capture annulée avec la touche Échap.
    CaptureCancelled,
}

/// Raccourci clavier : modificateurs et touches maintenus enfoncés ensemble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Codes de touches virtuelles Windows, dans l'ordre d'appui.
    pub keys: Vec<u16>,
}

impl Default for Shortcut {
    /// `Ctrl + Num 9 + Num 8`.
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: false,
            shift: false,
            win: false,
            keys: vec![vk::NUMPAD0 + 9, vk::NUMPAD0 + 8],
        }
    }
}

impl Shortcut {
    /// Vérifie que le raccourci est utilisable. Renvoie un message en français
    /// sinon.
    pub fn validate(&self) -> Result<(), String> {
        if self.keys.is_empty() {
            return Err("Ajoutez au moins une touche au raccourci, en plus des modificateurs.".to_string());
        }
        if self.keys.len() > MAX_KEYS {
            return Err(format!(
                "Le raccourci contient trop de touches : {MAX_KEYS} touches au maximum, en plus des modificateurs."
            ));
        }
        if !(self.ctrl || self.alt || self.win) {
            return Err(
                "Le raccourci doit contenir Ctrl, Alt ou la touche Windows, en plus des autres touches."
                    .to_string(),
            );
        }
        for key in &self.keys {
            if !(0x08..=0xFE).contains(key) {
                return Err("Le raccourci contient une touche non reconnue.".to_string());
            }
            if modifier_group(*key).is_some() {
                return Err(
                    "Les modificateurs (Ctrl, Alt, Maj, Windows) ne se placent pas avec les autres touches."
                        .to_string(),
                );
            }
        }
        for (index, key) in self.keys.iter().enumerate() {
            if self.keys[..index].contains(key) {
                return Err("Le raccourci contient deux fois la même touche.".to_string());
            }
        }
        if self.keys.contains(&vk::ESCAPE) {
            return Err(
                "La touche Échap est réservée pour annuler la modification du raccourci."
                    .to_string(),
            );
        }
        if self.ctrl && self.alt && !self.shift && !self.win && self.keys.len() == 1 && self.keys[0] == vk::DELETE {
            return Err(
                "Ctrl + Alt + Suppr est réservé par Windows et ne peut pas servir de raccourci."
                    .to_string(),
            );
        }
        Ok(())
    }

    /// Texte lisible en français (« Ctrl + Num 9 + Num 8 »).
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Maj".to_string());
        }
        if self.win {
            parts.push("Windows".to_string());
        }
        for key in &self.keys {
            parts.push(key_label(*key));
        }
        parts.join(" + ")
    }

    /// Texte enregistré dans `config.toml` (« Ctrl+Num9+Num8 »).
    pub fn format(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.win {
            parts.push("Win".to_string());
        }
        for key in &self.keys {
            parts.push(key_token(*key));
        }
        parts.join("+")
    }

    /// Relit un texte produit par [`Shortcut::format`]. Renvoie `None` si le
    /// texte est illisible ou si le raccourci n'est pas acceptable.
    pub fn parse(text: &str) -> Option<Shortcut> {
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut win = false;
        let mut keys: Vec<u16> = Vec::new();
        for part in text.split('+') {
            let token = part.trim();
            if token.is_empty() {
                return None;
            }
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" | "maj" => shift = true,
                "win" | "windows" => win = true,
                _ => {
                    let key = parse_key_token(token)?;
                    if keys.contains(&key) {
                        return None;
                    }
                    keys.push(key);
                }
            }
        }
        let shortcut = Shortcut {
            ctrl,
            alt,
            shift,
            win,
            keys,
        };
        shortcut.validate().ok()?;
        Some(shortcut)
    }

    /// Compacte le raccourci dans un entier de 64 bits (partagé avec le fil du
    /// crochet clavier sans verrou).
    fn pack(&self) -> u64 {
        let mut value = 0u64;
        if self.ctrl {
            value |= 1;
        }
        if self.alt {
            value |= 2;
        }
        if self.shift {
            value |= 4;
        }
        if self.win {
            value |= 8;
        }
        let count = self.keys.len().min(MAX_KEYS) as u64;
        value |= count << 4;
        for (index, key) in self.keys.iter().take(MAX_KEYS).enumerate() {
            value |= ((*key & 0xFF) as u64) << (8 + 8 * index);
        }
        value
    }

    fn unpack(value: u64) -> Shortcut {
        let count = ((value >> 4) & 0x0F) as usize;
        let mut keys = Vec::new();
        for index in 0..count.min(MAX_KEYS) {
            keys.push(((value >> (8 + 8 * index)) & 0xFF) as u16);
        }
        Shortcut {
            ctrl: value & 1 != 0,
            alt: value & 2 != 0,
            shift: value & 4 != 0,
            win: value & 8 != 0,
            keys,
        }
    }
}

fn key_token(vk: u16) -> String {
    if (0x30..=0x39).contains(&vk) || (0x41..=0x5A).contains(&vk) {
        return ((vk as u8) as char).to_string();
    }
    if (vk::NUMPAD0..=vk::NUMPAD0 + 9).contains(&vk) {
        return format!("Num{}", vk - vk::NUMPAD0);
    }
    if (vk::F1..=vk::F24).contains(&vk) {
        return format!("F{}", vk - vk::F1 + 1);
    }
    let special = match vk {
        vk::MULTIPLY => Some("NumMul"),
        vk::ADD => Some("NumAdd"),
        vk::SUBTRACT => Some("NumSub"),
        vk::DECIMAL => Some("NumDot"),
        vk::DIVIDE => Some("NumDiv"),
        _ => None,
    };
    if let Some(token) = special {
        return token.to_string();
    }
    for (name, code, _) in NAMED_KEYS {
        if *code == vk {
            return (*name).to_string();
        }
    }
    format!("Key0x{vk:02X}")
}

fn parse_key_token(token: &str) -> Option<u16> {
    let trimmed = token.trim();
    let upper = trimmed.to_ascii_uppercase();
    if upper.len() == 1 {
        let byte = upper.as_bytes()[0];
        if byte.is_ascii_uppercase() || byte.is_ascii_digit() {
            return Some(byte as u16);
        }
    }
    if let Some(rest) = upper.strip_prefix('F')
        && let Ok(number) = rest.parse::<u16>()
        && (1..=24).contains(&number)
    {
        return Some(vk::F1 + number - 1);
    }
    if let Some(rest) = upper.strip_prefix("NUM") {
        match rest {
            "MUL" => return Some(vk::MULTIPLY),
            "ADD" => return Some(vk::ADD),
            "SUB" => return Some(vk::SUBTRACT),
            "DOT" => return Some(vk::DECIMAL),
            "DIV" => return Some(vk::DIVIDE),
            _ => {
                if let Ok(number) = rest.parse::<u16>()
                    && number <= 9
                {
                    return Some(vk::NUMPAD0 + number);
                }
            }
        }
    }
    if let Some(hex) = upper.strip_prefix("KEY0X")
        && hex.len() == 2
        && let Ok(code) = u16::from_str_radix(hex, 16)
        && (0x08..=0xFE).contains(&code)
    {
        return Some(code);
    }
    for (name, code, _) in NAMED_KEYS {
        if name.eq_ignore_ascii_case(trimmed) {
            return Some(*code);
        }
    }
    None
}

fn key_label(vk: u16) -> String {
    if (0x30..=0x39).contains(&vk) || (0x41..=0x5A).contains(&vk) {
        return ((vk as u8) as char).to_string();
    }
    if (vk::NUMPAD0..=vk::NUMPAD0 + 9).contains(&vk) {
        return format!("Num {}", vk - vk::NUMPAD0);
    }
    if (vk::F1..=vk::F24).contains(&vk) {
        return format!("F{}", vk - vk::F1 + 1);
    }
    let special = match vk {
        vk::MULTIPLY => Some("Num *"),
        vk::ADD => Some("Num +"),
        vk::SUBTRACT => Some("Num -"),
        vk::DECIMAL => Some("Num ."),
        vk::DIVIDE => Some("Num /"),
        _ => None,
    };
    if let Some(label) = special {
        return label.to_string();
    }
    for (_, code, label) in NAMED_KEYS {
        if *code == vk {
            return (*label).to_string();
        }
    }
    format!("Touche 0x{vk:02X}")
}

// ---------------------------------------------------------------------------
// Groupes de modificateurs
// ---------------------------------------------------------------------------

const SHIFT_KEYS: [u16; 3] = [vk::SHIFT, vk::LSHIFT, vk::RSHIFT];
const CTRL_KEYS: [u16; 3] = [vk::CONTROL, vk::LCONTROL, vk::RCONTROL];
const ALT_KEYS: [u16; 3] = [vk::MENU, vk::LMENU, vk::RMENU];
const WIN_KEYS: [u16; 2] = [vk::LWIN, vk::RWIN];
/// Ordre : Maj, Ctrl, Alt, Windows.
const MODIFIER_GROUPS: [&[u16]; 4] = [&SHIFT_KEYS, &CTRL_KEYS, &ALT_KEYS, &WIN_KEYS];

fn modifier_group(key: u16) -> Option<usize> {
    MODIFIER_GROUPS.iter().position(|group| group.contains(&key))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Modifiers {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
}

impl Modifiers {
    fn count(self) -> usize {
        self.ctrl as usize + self.alt as usize + self.shift as usize + self.win as usize
    }
}

fn modifiers_from(down: &[bool; 256]) -> Modifiers {
    Modifiers {
        ctrl: down[vk::CONTROL as usize]
            || down[vk::LCONTROL as usize]
            || down[vk::RCONTROL as usize],
        alt: down[vk::MENU as usize] || down[vk::LMENU as usize] || down[vk::RMENU as usize],
        shift: down[vk::SHIFT as usize]
            || down[vk::LSHIFT as usize]
            || down[vk::RSHIFT as usize],
        win: down[vk::LWIN as usize] || down[vk::RWIN as usize],
    }
}

/// Vrai si tous les modificateurs et toutes les touches du raccourci sont
/// enfoncés (les autres touches maintenues en même temps ne gênent pas).
fn chord_complete(down: &[bool; 256], shortcut: &Shortcut) -> bool {
    let modifiers = modifiers_from(down);
    (!shortcut.ctrl || modifiers.ctrl)
        && (!shortcut.alt || modifiers.alt)
        && (!shortcut.shift || modifiers.shift)
        && (!shortcut.win || modifiers.win)
        && shortcut.keys.iter().all(|key| down[*key as usize])
}

/// Remet les modificateurs en accord avec l'état réel du clavier
/// (`GetAsyncKeyState`), sauf le groupe de la touche en cours de traitement.
/// Cela évite qu'une touche « reste enfoncée » après un changement de bureau
/// (Ctrl + Alt + Suppr, écran de verrouillage…).
fn resync_modifiers(
    down: &mut [bool; 256],
    skip_group: Option<usize>,
    async_down: &dyn Fn(u16) -> bool,
) {
    for (index, group) in MODIFIER_GROUPS.iter().enumerate() {
        if skip_group == Some(index) {
            continue;
        }
        if group.len() == 3 {
            // Touche générique (Maj, Ctrl, Alt) : un seul drapeau pour les deux côtés.
            down[group[0] as usize] = async_down(group[0]);
            down[group[1] as usize] = false;
            down[group[2] as usize] = false;
        } else {
            for key in group.iter() {
                down[*key as usize] = async_down(*key);
            }
        }
    }
}

/// Traduit le code d'une touche du pavé numérique quand Verr. num est
/// désactivé (la touche envoie alors Page préc., Flèche haut…). Les touches de
/// navigation séparées portent le drapeau « étendu » et ne sont pas touchées.
fn normalize_key(raw_vk: u16, scan: u16, extended: bool) -> u16 {
    if extended {
        return raw_vk;
    }
    match scan {
        0x52 => vk::NUMPAD0,
        0x4F => vk::NUMPAD0 + 1,
        0x50 => vk::NUMPAD0 + 2,
        0x51 => vk::NUMPAD0 + 3,
        0x4B => vk::NUMPAD0 + 4,
        0x4C => vk::NUMPAD0 + 5,
        0x4D => vk::NUMPAD0 + 6,
        0x47 => vk::NUMPAD0 + 7,
        0x48 => vk::NUMPAD0 + 8,
        0x49 => vk::NUMPAD0 + 9,
        0x53 => vk::DECIMAL,
        _ => raw_vk,
    }
}

// ---------------------------------------------------------------------------
// Détection et capture (sans Win32, testable)
// ---------------------------------------------------------------------------

struct Tracker {
    down: [bool; 256],
    /// Touches non-modificatrices enfoncées, dans l'ordre d'appui (capture).
    order: Vec<u16>,
    best: Option<Shortcut>,
    best_score: (usize, usize),
    generation: u32,
}

impl Tracker {
    const fn new() -> Self {
        Self {
            down: [false; 256],
            order: Vec::new(),
            best: None,
            best_score: (0, 0),
            generation: 0,
        }
    }

    fn reset(&mut self) {
        self.down = [false; 256];
        self.order.clear();
        self.best = None;
        self.best_score = (0, 0);
    }

    /// Traite un événement clavier normalisé (touche du pavé numérique déjà
    /// traduite) et renvoie les événements à transmettre à l'interface.
    fn handle(
        &mut self,
        key: u16,
        down: bool,
        capturing: bool,
        shortcut: Shortcut,
        async_down: &dyn Fn(u16) -> bool,
    ) -> Vec<HotkeyEvent> {
        if !(0x08..=0xFE).contains(&key) {
            return Vec::new();
        }
        let before = if capturing {
            false
        } else {
            chord_complete(&self.down, &shortcut)
        };
        let repeat = self.down[key as usize] && down;

        let group = modifier_group(key);
        resync_modifiers(&mut self.down, group, async_down);
        if let Some(group) = group {
            for member in MODIFIER_GROUPS[group] {
                self.down[*member as usize] = false;
            }
            if down {
                self.down[key as usize] = true;
            }
        } else {
            self.down[key as usize] = down;
        }

        if capturing {
            if down && key == vk::ESCAPE {
                self.best = None;
                self.best_score = (0, 0);
                return vec![HotkeyEvent::CaptureCancelled];
            }
            if group.is_none() {
                if down && !repeat {
                    self.order.push(key);
                } else if !down {
                    self.order.retain(|pressed| *pressed != key);
                }
            }
            if down && !repeat {
                let keys = self.order.clone();
                if !keys.is_empty() {
                    let modifiers = modifiers_from(&self.down);
                    let score = (keys.len(), modifiers.count());
                    if score >= self.best_score {
                        self.best_score = score;
                        self.best = Some(Shortcut {
                            ctrl: modifiers.ctrl,
                            alt: modifiers.alt,
                            shift: modifiers.shift,
                            win: modifiers.win,
                            keys,
                        });
                    }
                }
            }
            if !down && !any_key_down(&self.down) {
                self.order.clear();
                self.best_score = (0, 0);
                if let Some(best) = self.best.take() {
                    return match best.validate() {
                        Ok(()) => vec![HotkeyEvent::Captured(best)],
                        Err(message) => vec![HotkeyEvent::CaptureInvalid(message)],
                    };
                }
            }
            return Vec::new();
        }

        if down && !before && chord_complete(&self.down, &shortcut) {
            return vec![HotkeyEvent::Toggle];
        }
        Vec::new()
    }
}

fn any_key_down(down: &[bool; 256]) -> bool {
    (0x08..=0xFE).any(|key| down[key])
}

// ---------------------------------------------------------------------------
// Crochet clavier global (WH_KEYBOARD_LL)
// ---------------------------------------------------------------------------

struct Shared {
    shortcut: AtomicU64,
    capturing: AtomicBool,
    generation: AtomicU32,
}

struct HookContext {
    shared: Arc<Shared>,
    events: Sender<HotkeyEvent>,
    /// Réveille le fil « hotkey-wake » qui demande le rafraîchissement egui.
    wake: Sender<()>,
}

static HOOK_CONTEXT: OnceLock<HookContext> = OnceLock::new();
static TRACKER: Mutex<Tracker> = Mutex::new(Tracker::new());

unsafe extern "system" fn keyboard_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 {
        let message = wparam.0 as u32;
        let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let up = message == WM_KEYUP || message == WM_SYSKEYUP;
        if (down || up)
            && let Some(context) = HOOK_CONTEXT.get()
        {
            // SAFETY : pour WH_KEYBOARD_LL, lparam pointe vers un KBDLLHOOKSTRUCT
            // valide pendant toute la durée du rappel.
            let keyboard = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            let raw_vk = (keyboard.vkCode & 0xFF) as u16;
            let scan = (keyboard.scanCode & 0xFF) as u16;
            let extended = keyboard.flags.0 & LLKHF_EXTENDED.0 != 0;
            let key = normalize_key(raw_vk, scan, extended);

            let capturing = context.shared.capturing.load(Ordering::SeqCst);
            let generation = context.shared.generation.load(Ordering::SeqCst);
            let shortcut = Shortcut::unpack(context.shared.shortcut.load(Ordering::SeqCst));

            let events = match TRACKER.lock() {
                Ok(mut tracker) => {
                    if tracker.generation != generation {
                        tracker.reset();
                        tracker.generation = generation;
                    }
                    tracker.handle(key, down, capturing, shortcut, &|vk| {
                        // SAFETY : GetAsyncKeyState est sans danger, simple lecture.
                        (unsafe { GetAsyncKeyState(vk as i32) }) < 0
                    })
                }
                Err(_) => Vec::new(),
            };

            for event in events {
                match &event {
                    HotkeyEvent::Captured(shortcut) => {
                        context
                            .shared
                            .shortcut
                            .store(shortcut.pack(), Ordering::SeqCst);
                        context.shared.capturing.store(false, Ordering::SeqCst);
                    }
                    HotkeyEvent::CaptureCancelled => {
                        context.shared.capturing.store(false, Ordering::SeqCst);
                    }
                    _ => {}
                }
                let _ = context.events.send(event);
                // Le rappel du crochet ne touche jamais à egui : il se contente
                // de réveiller un fil dédié (retour immédiat, pas de délai dépassé).
                let _ = context.wake.send(());
            }
        }
    }
    // SAFETY : appel standard de la chaîne des crochets.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Poignée du raccourci clavier global, conservée par l'application.
pub struct Hotkeys {
    shared: Arc<Shared>,
    events: Receiver<HotkeyEvent>,
}

impl Hotkeys {
    /// Change le raccourci actif sans redémarrer le crochet.
    pub fn set_shortcut(&self, shortcut: &Shortcut) {
        self.shared.shortcut.store(shortcut.pack(), Ordering::SeqCst);
    }

    /// Passe le crochet en mode capture : les touches pressées servent à
    /// composer le nouveau raccourci.
    pub fn start_capture(&self) {
        self.shared.generation.fetch_add(1, Ordering::SeqCst);
        self.shared.capturing.store(true, Ordering::SeqCst);
    }

    /// Annule la capture en cours (bouton Annuler, fermeture du panneau).
    pub fn cancel_capture(&self) {
        self.shared.capturing.store(false, Ordering::SeqCst);
        self.shared.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Récupère les événements reçus du crochet depuis le dernier appel.
    pub fn drain(&self) -> Vec<HotkeyEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            events.push(event);
        }
        events
    }
}

/// Retire l'enregistrement « raw input » clavier fait par winit (à appeler
/// sur le fil principal, après la création de la boucle d'événements).
///
/// winit enregistre le clavier et la souris en entrée brute ; tant qu'une
/// fenêtre du processus a le focus, Windows n'appelle alors plus les crochets
/// clavier de bas niveau du même processus. On retire seulement le clavier de
/// cet enregistrement : winit lit le clavier de ses fenêtres par les messages
/// classiques (`WM_KEYDOWN`), et la souris n'est pas touchée.
pub fn release_keyboard_raw_input() -> bool {
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01, // HID_USAGE_PAGE_GENERIC
        usUsage: 0x06,     // HID_USAGE_GENERIC_KEYBOARD
        dwFlags: RIDEV_REMOVE,
        hwndTarget: HWND(std::ptr::null_mut()),
    };
    // SAFETY : appel Win32 standard, sans pointeur persistant.
    unsafe {
        RegisterRawInputDevices(&[device], std::mem::size_of::<RAWINPUTDEVICE>() as u32).is_ok()
    }
}

/// Installe le crochet clavier global et démarre son fil avec sa boucle de
/// messages. Renvoie une erreur en français si Windows refuse le crochet.
pub fn install(shortcut: Shortcut, ctx: egui::Context) -> Result<Hotkeys, String> {
    let shared = Arc::new(Shared {
        shortcut: AtomicU64::new(shortcut.pack()),
        capturing: AtomicBool::new(false),
        generation: AtomicU32::new(0),
    });
    let (event_tx, event_rx) = mpsc::channel();
    let (wake_tx, wake_rx) = mpsc::channel::<()>();
    let wake_ctx = ctx;
    thread::Builder::new()
        .name("hotkey-wake".to_string())
        .spawn(move || {
            while wake_rx.recv().is_ok() {
                wake_ctx.request_repaint();
            }
        })
        .map_err(|error| {
            format!("Impossible de démarrer le fil du raccourci clavier : {error}")
        })?;
    if HOOK_CONTEXT
        .set(HookContext {
            shared: shared.clone(),
            events: event_tx,
            wake: wake_tx,
        })
        .is_err()
    {
        return Err("Le raccourci clavier global a déjà été installé.".to_string());
    }

    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    thread::Builder::new()
        .name("hotkey-hook".to_string())
        .spawn(move || {
            // SAFETY : le fil possède sa boucle de messages ; le crochet est
            // retiré avant la fin du fil.
            unsafe {
                let module = GetModuleHandleW(None).ok().map(|handle| HINSTANCE(handle.0));
                match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0) {
                    Ok(hook) => {
                        let _ = ready_tx.send(Ok(()));
                        let mut message = MSG::default();
                        // Boucle de messages obligatoire : Windows y appelle le
                        // crochet clavier de bas niveau.
                        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                            let _ = TranslateMessage(&message);
                            DispatchMessageW(&message);
                        }
                        let _ = UnhookWindowsHookEx(hook);
                    }
                    Err(error) => {
                        let code = error.code().0 as u32;
                        let _ = ready_tx.send(Err(format!(
                            "Impossible d'installer le raccourci clavier global (code Windows 0x{code:08X}). Le panneau rapide reste accessible par le bouton « Panneau rapide »."
                        )));
                    }
                }
            }
        })
        .map_err(|error| {
            format!("Impossible de démarrer le fil du raccourci clavier : {error}")
        })?;

    let ready = ready_rx.recv_timeout(Duration::from_secs(3));
    match ready {
        Ok(Ok(())) => Ok(Hotkeys {
            shared,
            events: event_rx,
        }),
        Ok(Err(message)) => Err(message),
        Err(_) => Err(
            "Le raccourci clavier global n'a pas pu démarrer à temps. Redémarrez AudioSplit."
                .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(ctrl: bool, alt: bool, shift: bool, win: bool, keys: &[u16]) -> Shortcut {
        Shortcut {
            ctrl,
            alt,
            shift,
            win,
            keys: keys.to_vec(),
        }
    }

    #[test]
    fn default_shortcut_is_ctrl_numpad_9_then_8() {
        let default = Shortcut::default();
        assert_eq!(default.format(), "Ctrl+Num9+Num8");
        assert_eq!(default.label(), "Ctrl + Num 9 + Num 8");
        assert_eq!(Shortcut::parse(&default.format()), Some(default.clone()));
        assert!(default.validate().is_ok());
        assert_eq!(Shortcut::unpack(default.pack()), default);
    }

    #[test]
    fn parse_accepts_and_rejects() {
        assert_eq!(
            Shortcut::parse("Ctrl+Alt+P"),
            Some(shortcut(true, true, false, false, &[0x50]))
        );
        assert_eq!(
            Shortcut::parse("Ctrl+Shift+Num0"),
            Some(shortcut(true, false, true, false, &[0x60]))
        );
        assert_eq!(
            Shortcut::parse("win+space"),
            Some(shortcut(false, false, false, true, &[vk::SPACE]))
        );
        assert_eq!(
            Shortcut::parse("Ctrl+Key0xBA"),
            Some(shortcut(true, false, false, false, &[0xBA]))
        );
        assert_eq!(
            Shortcut::parse("Ctrl+NumAdd"),
            Some(shortcut(true, false, false, false, &[vk::ADD]))
        );
        // Refusés : sans modificateur fort, sans touche, en double, trop long,
        // Échap réservé, texte inconnu.
        assert_eq!(Shortcut::parse("A"), None);
        assert_eq!(Shortcut::parse("Shift+A"), None);
        assert_eq!(Shortcut::parse("Ctrl"), None);
        assert_eq!(Shortcut::parse("Ctrl+P+P"), None);
        assert_eq!(Shortcut::parse("Ctrl+P+Q+R+S+T"), None);
        assert_eq!(Shortcut::parse("Ctrl+Escape"), None);
        assert_eq!(Shortcut::parse("Ctrl+Inconnue"), None);
        assert_eq!(Shortcut::parse("Ctrl+Alt+Delete"), None);
        assert_eq!(Shortcut::parse(""), None);
    }

    #[test]
    fn labels_are_french() {
        let s = shortcut(true, true, true, true, &[vk::F1 + 11, vk::UP, vk::NUMPAD0 + 9]);
        assert_eq!(s.format(), "Ctrl+Alt+Shift+Win+F12+Up+Num9");
        assert_eq!(s.label(), "Ctrl + Alt + Maj + Windows + F12 + Flèche haut + Num 9");
        let s = shortcut(true, false, false, false, &[0xBA]);
        assert_eq!(s.format(), "Ctrl+Key0xBA");
        assert_eq!(s.label(), "Ctrl + Touche 0xBA");
    }

    #[test]
    fn numpad_keys_are_normalized_by_scan_code() {
        // Verr. num désactivé : Page préc. (scan 0x49, non étendu) = pavé numérique 9.
        assert_eq!(normalize_key(vk::PRIOR, 0x49, false), vk::NUMPAD0 + 9);
        assert_eq!(normalize_key(vk::UP, 0x48, false), vk::NUMPAD0 + 8);
        assert_eq!(normalize_key(vk::CLEAR, 0x4C, false), vk::NUMPAD0 + 5);
        // Verr. num activé : même code.
        assert_eq!(normalize_key(vk::NUMPAD0 + 9, 0x49, false), vk::NUMPAD0 + 9);
        // Touches de navigation séparées (étendues) : inchangées.
        assert_eq!(normalize_key(vk::PRIOR, 0x49, true), vk::PRIOR);
        assert_eq!(normalize_key(vk::UP, 0x48, true), vk::UP);
    }

    #[test]
    fn tracker_triggers_only_when_chord_completes_once() {
        let chord = Shortcut::default();
        let mut tracker = Tracker::new();
        let with_ctrl = |key: u16| key == vk::CONTROL;
        // Ctrl seul, puis 9 : rien.
        assert!(tracker.handle(vk::LCONTROL, true, false, chord.clone(), &with_ctrl).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 9, true, false, chord.clone(), &with_ctrl).is_empty());
        // 8 complète le raccourci : un déclenchement.
        assert_eq!(
            tracker.handle(vk::NUMPAD0 + 8, true, false, chord.clone(), &with_ctrl),
            vec![HotkeyEvent::Toggle]
        );
        // Répétition automatique de 8 et appui sur 9 déjà enfoncé : rien.
        assert!(tracker.handle(vk::NUMPAD0 + 8, true, false, chord.clone(), &with_ctrl).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 9, true, false, chord.clone(), &with_ctrl).is_empty());
        // Relâchements : rien.
        assert!(tracker.handle(vk::NUMPAD0 + 8, false, false, chord.clone(), &with_ctrl).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 9, false, false, chord.clone(), &with_ctrl).is_empty());
        assert!(tracker.handle(vk::LCONTROL, false, false, chord.clone(), &|_| false).is_empty());
        // Sans Ctrl : rien.
        assert!(tracker.handle(vk::NUMPAD0 + 9, true, false, chord.clone(), &|_| false).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 8, true, false, chord.clone(), &|_| false).is_empty());
        // Un raccourci d'une seule touche (Ctrl + P) se déclenche aussi.
        let simple = shortcut(true, false, false, false, &[0x50]);
        let mut tracker = Tracker::new();
        assert!(tracker.handle(vk::LCONTROL, true, false, simple.clone(), &with_ctrl).is_empty());
        assert_eq!(
            tracker.handle(0x50, true, false, simple.clone(), &with_ctrl),
            vec![HotkeyEvent::Toggle]
        );
        assert!(tracker.handle(0x50, true, false, simple.clone(), &with_ctrl).is_empty());
    }

    #[test]
    fn capture_needs_all_keys_held_then_released() {
        let current = Shortcut::default();
        let mut tracker = Tracker::new();
        let with_ctrl = |key: u16| key == vk::CONTROL;
        assert!(tracker.handle(vk::LCONTROL, true, true, current.clone(), &with_ctrl).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 9, true, true, current.clone(), &with_ctrl).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 8, true, true, current.clone(), &with_ctrl).is_empty());
        // Le raccourci n'est validé qu'au relâchement de toutes les touches.
        assert!(tracker.handle(vk::NUMPAD0 + 8, false, true, current.clone(), &with_ctrl).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 9, false, true, current.clone(), &with_ctrl).is_empty());
        let events = tracker.handle(vk::LCONTROL, false, true, current.clone(), &|_| false);
        assert_eq!(
            events,
            vec![HotkeyEvent::Captured(Shortcut {
                ctrl: true,
                alt: false,
                shift: false,
                win: false,
                keys: vec![vk::NUMPAD0 + 9, vk::NUMPAD0 + 8],
            })]
        );
    }

    #[test]
    fn capture_rejects_without_ctrl_alt_or_win() {
        let current = Shortcut::default();
        let mut tracker = Tracker::new();
        let with_shift = |key: u16| key == vk::SHIFT;
        assert!(tracker.handle(vk::LSHIFT, true, true, current.clone(), &with_shift).is_empty());
        assert!(tracker.handle(0x41, true, true, current.clone(), &with_shift).is_empty());
        assert!(tracker.handle(0x41, false, true, current.clone(), &with_shift).is_empty());
        let events = tracker.handle(vk::LSHIFT, false, true, current.clone(), &|_| false);
        assert_eq!(events.len(), 1);
        match &events[0] {
            HotkeyEvent::CaptureInvalid(message) => {
                assert!(message.contains("Ctrl"), "message inattendu : {message}");
            }
            other => panic!("événement inattendu : {other:?}"),
        }
    }

    #[test]
    fn escape_cancels_capture() {
        let current = Shortcut::default();
        let mut tracker = Tracker::new();
        let with_ctrl = |key: u16| key == vk::CONTROL;
        assert!(tracker.handle(vk::LCONTROL, true, true, current.clone(), &with_ctrl).is_empty());
        let events = tracker.handle(vk::ESCAPE, true, true, current.clone(), &with_ctrl);
        assert_eq!(events, vec![HotkeyEvent::CaptureCancelled]);
    }

    #[test]
    fn extra_modifiers_do_not_block_trigger() {
        // Ctrl + Maj + Num 9 + Num 8 déclenche aussi le raccourci par défaut.
        let chord = Shortcut::default();
        let mut tracker = Tracker::new();
        let physical = |key: u16| key == vk::CONTROL || key == vk::SHIFT;
        assert!(tracker.handle(vk::LCONTROL, true, false, chord.clone(), &physical).is_empty());
        assert!(tracker.handle(vk::LSHIFT, true, false, chord.clone(), &physical).is_empty());
        assert!(tracker.handle(vk::NUMPAD0 + 9, true, false, chord.clone(), &physical).is_empty());
        assert_eq!(
            tracker.handle(vk::NUMPAD0 + 8, true, false, chord.clone(), &physical),
            vec![HotkeyEvent::Toggle]
        );
    }
}
