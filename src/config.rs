//! Réglages persistants : profils et profil actif.
//!
//! Le fichier est stocké en TOML sous `%APPDATA%\AudioSplit\config.toml`.
//! Les routages « en direct » (sortie et micro de chaque application) sont
//! mémorisés par Windows 11 lui-même ; ce fichier ne contient que les profils
//! et le nom du profil actif.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::hotkey::Shortcut;

/// Dossier créé dans `%APPDATA%`.
pub const APP_DIR: &str = "AudioSplit";
/// Nom du fichier de réglages.
pub const CONFIG_FILE: &str = "config.toml";
/// Version du format de fichier.
pub const CONFIG_VERSION: u32 = 1;
/// Longueur maximale d'un nom de profil (en caractères).
pub const MAX_PROFILE_NAME: usize = 48;

/// Thème de l'interface choisi dans l'onglet Paramètres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    /// Thème clair (par défaut).
    #[default]
    Light,
    /// Thème sombre.
    Dark,
    /// Suit le mode clair ou sombre choisi dans Windows.
    System,
}

impl ThemeChoice {
    /// Lit la valeur enregistrée dans le fichier de réglages. Une valeur
    /// inconnue revient au thème clair sans rendre le fichier illisible.
    pub fn parse(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "dark" | "sombre" => Self::Dark,
            "system" | "systeme" | "système" => Self::System,
            _ => Self::Light,
        }
    }

    /// Valeur écrite dans le fichier de réglages.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    /// Nom affiché dans l'interface.
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Clair",
            Self::Dark => "Sombre",
            Self::System => "Système",
        }
    }

    /// Vrai si le thème effectif est sombre (choix direct ou thème de Windows).
    pub fn resolve_dark(self) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => crate::system::system_prefers_dark(),
        }
    }
}

impl Serialize for ThemeChoice {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ThemeChoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(Self::parse(&text))
    }
}

/// Réglages complets de l'application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<String>,
    /// Raccourci clavier global du panneau rapide (« Ctrl+Num9+Num8 »…).
    #[serde(default = "default_panel_shortcut")]
    pub panel_shortcut: String,
    /// Thème de l'interface.
    #[serde(default)]
    pub theme: ThemeChoice,
    /// Fermer la fenêtre laisse AudioSplit actif dans la zone de notification.
    #[serde(default = "default_close_to_tray")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub profiles: Vec<Profile>,
}

fn default_version() -> u32 {
    CONFIG_VERSION
}

fn default_panel_shortcut() -> String {
    Shortcut::default().format()
}

fn default_close_to_tray() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            active_profile: None,
            panel_shortcut: default_panel_shortcut(),
            theme: ThemeChoice::Light,
            close_to_tray: true,
            profiles: Vec::new(),
        }
    }
}

/// Ensemble de routages enregistré sous un nom.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// Sortie par défaut de Windows au moment de l'enregistrement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_output: Option<String>,
    /// Entrée par défaut de Windows au moment de l'enregistrement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_input: Option<String>,
    #[serde(default)]
    pub apps: Vec<ProfileApp>,
}

/// Routage d'une application dans un profil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileApp {
    /// Clé de l'application : nom de l'exécutable en minuscules.
    pub exe: String,
    /// Nom lisible au moment de l'enregistrement (pour l'affichage).
    #[serde(default)]
    pub display_name: String,
    /// Sortie choisie (`None` = suivre la sortie par défaut de Windows).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Micro choisi (`None` = suivre l'entrée par défaut de Windows).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
}

impl Config {
    /// Dossier des réglages : `%APPDATA%\AudioSplit`.
    pub fn dir() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let mut path = PathBuf::from(appdata);
            path.push(APP_DIR);
            path
        } else {
            std::env::temp_dir().join(APP_DIR)
        }
    }

    /// Chemin du fichier de réglages : `%APPDATA%\AudioSplit\config.toml`.
    pub fn path() -> PathBuf {
        Self::dir().join(CONFIG_FILE)
    }

    /// Charge les réglages. Renvoie aussi un éventuel avertissement en français
    /// (fichier illisible mis de côté, par exemple).
    pub fn load() -> (Config, Option<String>) {
        Self::load_from(&Self::path())
    }

    /// Variante de [`Config::load`] avec un chemin explicite (utilisée par les tests).
    pub fn load_from(path: &Path) -> (Config, Option<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return (Config::default(), None);
            }
            Err(error) => {
                return (
                    Config::default(),
                    Some(format!(
                        "Impossible de lire le fichier de réglages « {} » : {error}. Les réglages par défaut seront utilisés.",
                        path.display()
                    )),
                );
            }
        };

        match toml::from_str::<Config>(&text) {
            Ok(mut config) => {
                config.sanitize();
                (config, None)
            }
            Err(_) => {
                // On met le fichier abîmé de côté pour ne pas le perdre.
                let backup = path.with_extension("toml.invalide");
                let moved = std::fs::rename(path, &backup).is_ok()
                    || std::fs::copy(path, &backup).is_ok();
                let warning = if moved {
                    format!(
                        "Le fichier de réglages était illisible. Il a été mis de côté dans « {} » et un nouveau fichier sera créé.",
                        backup.display()
                    )
                } else {
                    "Le fichier de réglages était illisible. Les réglages par défaut seront utilisés.".to_string()
                };
                (Config::default(), Some(warning))
            }
        }
    }

    /// Enregistre les réglages dans `%APPDATA%\AudioSplit\config.toml`.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::path())
    }

    /// Variante de [`Config::save`] avec un chemin explicite.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                return Err(format!(
                    "Impossible de créer le dossier de réglages « {} » : {error}",
                    parent.display()
                ));
            }
        }
        let text = toml::to_string_pretty(self)
            .map_err(|error| format!("Impossible de préparer les réglages : {error}"))?;
        // Écriture dans un fichier temporaire puis renommage : le fichier
        // existant n'est jamais à moitié écrasé.
        let temp = path.with_extension("toml.tmp");
        if let Err(error) = std::fs::write(&temp, text.as_bytes()) {
            return Err(format!(
                "Impossible d'enregistrer les réglages dans « {} » : {error}",
                path.display()
            ));
        }
        if let Err(error) = std::fs::rename(&temp, path) {
            let _ = std::fs::remove_file(&temp);
            return Err(format!(
                "Impossible d'enregistrer les réglages dans « {} » : {error}",
                path.display()
            ));
        }
        Ok(())
    }

    /// Nettoie les données lues : noms vides retirés, doublons fusionnés,
    /// profil actif recalé sur un profil existant.
    pub fn sanitize(&mut self) {
        self.version = CONFIG_VERSION;
        let mut profiles: Vec<Profile> = Vec::new();
        for profile in self.profiles.drain(..) {
            let name = profile.name.trim().to_string();
            if name.is_empty() || name.chars().count() > MAX_PROFILE_NAME {
                continue;
            }
            if profiles
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case(&name))
            {
                continue;
            }
            let mut apps: Vec<ProfileApp> = Vec::new();
            for mut app in profile.apps {
                app.exe = app.exe.trim().to_lowercase();
                if app.exe.is_empty() {
                    continue;
                }
                app.display_name = app.display_name.trim().to_string();
                app.output = app.output.take().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                app.input = app.input.take().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                if let Some(existing) = apps.iter_mut().find(|a| a.exe == app.exe) {
                    *existing = app;
                } else {
                    apps.push(app);
                }
            }
            profiles.push(Profile {
                name,
                default_output: profile.default_output.filter(|s| !s.trim().is_empty()),
                default_input: profile.default_input.filter(|s| !s.trim().is_empty()),
                apps,
            });
        }
        self.profiles = profiles;
        self.active_profile = self.active_profile.take().and_then(|active| {
            self.profiles
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(active.trim()))
                .map(|p| p.name.clone())
        });
        // Un raccourci illisible ou refusé revient au raccourci par défaut.
        self.panel_shortcut = match Shortcut::parse(self.panel_shortcut.trim()) {
            Some(shortcut) => shortcut.format(),
            None => default_panel_shortcut(),
        };
    }

    /// Raccourci clavier du panneau rapide (valeur par défaut si le texte
    /// enregistré est invalide).
    pub fn shortcut(&self) -> Shortcut {
        Shortcut::parse(&self.panel_shortcut).unwrap_or_default()
    }

    /// Enregistre un nouveau raccourci du panneau rapide dans les réglages.
    pub fn set_shortcut(&mut self, shortcut: &Shortcut) {
        self.panel_shortcut = shortcut.format();
    }

    /// Cherche un profil par son nom (sans tenir compte de la casse).
    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name.trim()))
    }

    /// Vrai si un profil porte déjà ce nom (sans tenir compte de la casse).
    pub fn has_profile(&self, name: &str) -> bool {
        self.profile(name).is_some()
    }

    /// Vérifie qu'un nom de profil est acceptable. Renvoie un message
    /// d'erreur en français, ou `None` si le nom convient.
    pub fn validate_new_profile_name(&self, name: &str) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Some(
                "Donnez un nom au profil (par exemple « Jeu + navigateur »).".to_string(),
            );
        }
        if trimmed.chars().count() > MAX_PROFILE_NAME {
            return Some(format!(
                "Le nom du profil est trop long ({MAX_PROFILE_NAME} caractères maximum)."
            ));
        }
        if self.has_profile(trimmed) {
            return Some(format!(
                "Un profil porte déjà le nom « {trimmed} ». Choisissez un autre nom."
            ));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_path(label: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "audiosplit-test-{}-{}-{n}",
            std::process::id(),
            label
        ));
        dir.join("config.toml")
    }

    fn sample_config() -> Config {
        Config {
            version: CONFIG_VERSION,
            active_profile: Some("Jeu + navigateur".to_string()),
            panel_shortcut: default_panel_shortcut(),
            theme: ThemeChoice::Dark,
            close_to_tray: false,
            profiles: vec![Profile {
                name: "Jeu + navigateur".to_string(),
                default_output: Some("{0.0.0.00000000}.{out}".to_string()),
                default_input: None,
                apps: vec![
                    ProfileApp {
                        exe: "chrome.exe".to_string(),
                        display_name: "Google Chrome".to_string(),
                        output: Some("{0.0.0.00000000}.{ecouteurs}".to_string()),
                        input: None,
                    },
                    ProfileApp {
                        exe: "discord.exe".to_string(),
                        display_name: "Discord".to_string(),
                        output: Some("{0.0.0.00000000}.{casque}".to_string()),
                        input: Some("{0.0.1.00000000}.{micro}".to_string()),
                    },
                ],
            }],
        }
    }

    #[test]
    fn save_then_load_roundtrip() {
        let path = temp_path("roundtrip");
        let config = sample_config();
        config.save_to(&path).expect("enregistrement");
        let (loaded, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(loaded, config);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn saved_file_is_readable_toml() {
        let path = temp_path("readable");
        sample_config().save_to(&path).expect("enregistrement");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("active_profile = \"Jeu + navigateur\""));
        assert!(text.contains("theme = \"dark\""));
        assert!(text.contains("close_to_tray = false"));
        assert!(text.contains("[[profiles]]"));
        assert!(text.contains("[[profiles.apps]]"));
        assert!(text.contains("exe = \"chrome.exe\""));
        // Les valeurs None ne doivent pas apparaître.
        assert!(!text.contains("input = \"\""));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn missing_file_gives_default_config() {
        let path = temp_path("missing");
        let (loaded, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(loaded, Config::default());
    }

    #[test]
    fn invalid_file_is_backed_up() {
        let path = temp_path("invalid");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "ceci n'est pas du [[[toml").unwrap();
        let (loaded, warning) = Config::load_from(&path);
        assert_eq!(loaded, Config::default());
        let warning = warning.expect("avertissement attendu");
        assert!(warning.contains("illisible"));
        assert!(path.with_extension("toml.invalide").exists());
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn sanitize_removes_duplicates_and_fixes_active() {
        let mut config = Config {
            version: 0,
            active_profile: Some("  autre  ".to_string()),
            panel_shortcut: "invalide".to_string(),
            theme: ThemeChoice::Light,
            close_to_tray: true,
            profiles: vec![
                Profile {
                    name: "  Jeu  ".into(),
                    default_output: None,
                    default_input: None,
                    apps: vec![],
                },
                Profile {
                    name: "jeu".into(),
                    default_output: None,
                    default_input: None,
                    apps: vec![],
                },
                Profile {
                    name: "   ".into(),
                    default_output: None,
                    default_input: None,
                    apps: vec![],
                },
            ],
        };
        config.sanitize();
        assert_eq!(config.profiles.len(), 1);
        assert_eq!(config.profiles[0].name, "Jeu");
        assert_eq!(config.active_profile, None);
        assert_eq!(config.version, CONFIG_VERSION);
        assert_eq!(config.panel_shortcut, "Ctrl+Num9+Num8");
    }

    #[test]
    fn panel_shortcut_is_saved_and_invalid_text_falls_back() {
        let path = temp_path("shortcut");
        let mut config = Config::default();
        assert_eq!(config.shortcut(), Shortcut::default());
        let custom = Shortcut {
            ctrl: true,
            alt: true,
            shift: false,
            win: false,
            keys: vec![0x50],
        };
        config.set_shortcut(&custom);
        assert_eq!(config.panel_shortcut, "Ctrl+Alt+P");
        config.save_to(&path).expect("enregistrement");
        let (loaded, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(loaded.shortcut(), custom);
        // Texte refusé (Maj seule) : retour au raccourci par défaut.
        std::fs::write(&path, "panel_shortcut = \"Maj+A\"\n").unwrap();
        let (loaded, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(loaded.shortcut(), Shortcut::default());
        assert_eq!(loaded.panel_shortcut, "Ctrl+Num9+Num8");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn profile_name_validation() {
        let config = sample_config();
        assert!(config.validate_new_profile_name("   ").is_some());
        assert!(config.validate_new_profile_name("jeu + navigateur").is_some());
        assert!(
            config
                .validate_new_profile_name(&"x".repeat(MAX_PROFILE_NAME + 1))
                .is_some()
        );
        assert!(config.validate_new_profile_name("Travail").is_none());
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let path = temp_path("partial");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "[[profiles]]\nname = \"Musique\"\n[[profiles.apps]]\nexe = \"Spotify.exe\"\n",
        )
        .unwrap();
        let (config, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(config.version, CONFIG_VERSION);
        assert_eq!(config.profiles.len(), 1);
        assert_eq!(config.profiles[0].apps[0].exe, "spotify.exe");
        assert_eq!(config.profiles[0].apps[0].output, None);
        assert_eq!(config.theme, ThemeChoice::Light);
        assert!(config.close_to_tray);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn theme_setting_is_read_and_invalid_value_falls_back() {
        let path = temp_path("theme");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "theme = \"dark\"\nclose_to_tray = false\n").unwrap();
        let (config, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(config.theme, ThemeChoice::Dark);
        assert!(!config.close_to_tray);
        // Valeur inconnue : thème clair, sans perdre le reste du fichier.
        std::fs::write(&path, "theme = \"inconnu\"\n").unwrap();
        let (config, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(config.theme, ThemeChoice::Light);
        assert!(config.close_to_tray);
        // Enregistrement : valeurs en minuscules lisibles.
        let config = Config {
            theme: ThemeChoice::System,
            ..Config::default()
        };
        config.save_to(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("theme = \"system\""));
        assert!(text.contains("close_to_tray = true"));
        let (loaded, _) = Config::load_from(&path);
        assert_eq!(loaded.theme, ThemeChoice::System);
        assert_eq!(loaded, config);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
