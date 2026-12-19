//! Réglages propres à Windows : lancement d'AudioSplit à l'ouverture de la
//! session (clé `Run` du registre de l'utilisateur courant), thème clair/sombre
//! choisi dans Windows et libération de la mémoire résidente quand
//! l'application est inactive.
//!
//! Tout passe par `HKEY_CURRENT_USER` : aucun droit administrateur n'est
//! demandé et rien n'est modifié hors des réglages de l'utilisateur courant.

use core::ffi::c_void;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW,
    RegOpenKeyExW, RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::audio::win::{pcwstr, to_wide};

/// Clé `Run` de l'utilisateur courant : Windows y lit les programmes à lancer
/// à l'ouverture de la session.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Nom de la valeur créée dans la clé `Run`.
const RUN_VALUE: &str = "AudioSplit";
/// Clé des préférences de personnalisation de Windows.
const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
/// Valeur `AppsUseLightTheme` : 0 = applications en mode sombre, 1 = clair.
const APPS_USE_LIGHT_VALUE: &str = "AppsUseLightTheme";

/// Ligne de commande inscrite dans le registre pour lancer `exe` au démarrage.
pub fn startup_command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn error_text(code: WIN32_ERROR) -> String {
    match code.0 {
        5 => "accès refusé".to_string(),
        2 => "élément introuvable".to_string(),
        other => format!("code {other}"),
    }
}

/// Lit la valeur `AudioSplit` de la clé `Run`, si elle existe.
fn read_run_value() -> Option<String> {
    let subkey = to_wide(RUN_KEY);
    let value = to_wide(RUN_VALUE);
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            pcwstr(&subkey),
            pcwstr(&value),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let units = (size as usize / std::mem::size_of::<u16>()).min(buf.len());
    let text = String::from_utf16_lossy(&buf[..units]);
    let text = text.trim_matches('\0').trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// Vrai si Windows lance AudioSplit à l'ouverture de la session.
pub fn startup_enabled() -> bool {
    read_run_value().is_some()
}

/// Vrai si la valeur du registre désigne cette copie d'AudioSplit.
pub fn startup_points_to_current_exe() -> bool {
    let Some(saved) = read_run_value() else {
        return false;
    };
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    saved.trim().eq_ignore_ascii_case(startup_command(&exe).trim())
}

/// Active ou désactive le lancement d'AudioSplit à l'ouverture de Windows.
pub fn set_startup(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|error| format!("Impossible de trouver le chemin d'AudioSplit : {error}"))?;
        write_run_value(&startup_command(&exe))
    } else {
        delete_run_value()
    }
}

fn write_run_value(command: &str) -> Result<(), String> {
    let path = to_wide(RUN_KEY);
    let mut key = HKEY::default();
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            pcwstr(&path),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(format!(
            "Impossible d'activer le lancement avec Windows : {}.",
            error_text(rc)
        ));
    }
    let name = to_wide(RUN_VALUE);
    let data = to_wide(command);
    // REG_SZ attend les octets UTF-16 terminés par un zéro.
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    let rc = unsafe { RegSetValueExW(key, pcwstr(&name), None, REG_SZ, Some(bytes)) };
    let _ = unsafe { RegCloseKey(key) };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!(
            "Impossible d'activer le lancement avec Windows : {}.",
            error_text(rc)
        ))
    }
}

fn delete_run_value() -> Result<(), String> {
    let path = to_wide(RUN_KEY);
    let mut key = HKEY::default();
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            pcwstr(&path),
            None,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if rc == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if rc != ERROR_SUCCESS {
        return Err(format!(
            "Impossible de désactiver le lancement avec Windows : {}.",
            error_text(rc)
        ));
    }
    let name = to_wide(RUN_VALUE);
    let rc = unsafe { RegDeleteValueW(key, pcwstr(&name)) };
    let _ = unsafe { RegCloseKey(key) };
    if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(format!(
            "Impossible de désactiver le lancement avec Windows : {}.",
            error_text(rc)
        ))
    }
}

// ---------------------------------------------------------------------------
// Mémoire résidente
// ---------------------------------------------------------------------------

/// Délai sans activité avant de libérer la mémoire résidente du processus.
const TRIM_IDLE: Duration = Duration::from_secs(5);
/// Délai entre deux libérations quand l'application reste inactive.
const TRIM_EVERY: Duration = Duration::from_secs(5);

/// Horloge d'activité de l'interface, partagée entre l'application et le fil
/// qui libère la mémoire résidente quand plus rien ne bouge.
pub struct IdleClock {
    origin: Instant,
    last_ms: AtomicU64,
}

impl IdleClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
            last_ms: AtomicU64::new(0),
        }
    }

    /// Note une interaction de l'utilisateur (souris, clavier, fenêtre).
    pub fn touch(&self) {
        self.touch_at(self.origin.elapsed().as_millis() as u64);
    }

    /// Temps écoulé depuis la dernière interaction.
    pub fn idle_for(&self) -> Duration {
        self.idle_at(self.origin.elapsed().as_millis() as u64)
    }

    fn touch_at(&self, now_ms: u64) {
        self.last_ms.store(now_ms, Ordering::Relaxed);
    }

    fn idle_at(&self, now_ms: u64) -> Duration {
        let last = self.last_ms.load(Ordering::Relaxed);
        Duration::from_millis(now_ms.saturating_sub(last))
    }
}

/// Demande à Windows de vider la mémoire résidente du processus. Les pages
/// restent dans la mémoire virtuelle et sont rechargées à la demande.
pub fn trim_working_set() {
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    // SAFETY : appel Win32 sans paramètre invalide ; `usize::MAX` (-1) demande
    // au système de réduire l'ensemble de travail au minimum.
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// Démarre un fil discret qui libère la mémoire résidente après `TRIM_IDLE`
/// sans interaction, puis toutes les `TRIM_EVERY` tant que l'utilisateur ne
/// touche à rien. Il dort presque tout le temps ; un simple redessin (état
/// audio, thème Système, expiration d'un message) ne l'empêche pas d'agir.
pub fn spawn_idle_trimmer(clock: Arc<IdleClock>) {
    let _ = std::thread::Builder::new()
        .name("memory-trim".to_string())
        .spawn(move || {
            loop {
                let idle = clock.idle_for();
                let wait = if idle >= TRIM_IDLE {
                    TRIM_EVERY
                } else {
                    TRIM_IDLE - idle
                };
                std::thread::sleep(wait);
                if clock.idle_for() >= TRIM_IDLE {
                    trim_working_set();
                }
            }
        });
}

/// Vrai si Windows est réglé sur le mode sombre pour les applications.
/// Renvoie faux si la valeur est absente ou illisible (mode clair par défaut).
pub fn system_prefers_dark() -> bool {
    let subkey = to_wide(PERSONALIZE_KEY);
    let value = to_wide(APPS_USE_LIGHT_VALUE);
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            pcwstr(&subkey),
            pcwstr(&value),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    rc == ERROR_SUCCESS && data == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_quotes_the_path() {
        assert_eq!(
            startup_command(Path::new(r"D:\Programmes\AudioSplit\audiosplit.exe")),
            "\"D:\\Programmes\\AudioSplit\\audiosplit.exe\""
        );
        assert_eq!(
            startup_command(Path::new(r"C:\Program Files\AudioSplit\audiosplit.exe")),
            "\"C:\\Program Files\\AudioSplit\\audiosplit.exe\""
        );
    }

    #[test]
    fn idle_clock_reports_time_since_last_touch() {
        let clock = IdleClock::new();
        assert_eq!(clock.idle_at(5_000), Duration::from_millis(5_000));
        clock.touch_at(1_250);
        assert_eq!(clock.idle_at(5_000), Duration::from_millis(3_750));
        clock.touch_at(4_900);
        assert_eq!(clock.idle_at(5_000), Duration::from_millis(100));
        // Une valeur d'horloge antérieure ne produit jamais de durée négative.
        clock.touch_at(6_000);
        assert_eq!(clock.idle_at(5_000), Duration::ZERO);
    }

    #[test]
    fn error_messages_are_french() {
        assert!(error_text(WIN32_ERROR(5)).contains("accès refusé"));
        assert!(error_text(ERROR_FILE_NOT_FOUND).contains("introuvable"));
        assert!(error_text(WIN32_ERROR(87)).contains("87"));
    }
}
