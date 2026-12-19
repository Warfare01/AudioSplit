//! Instance unique d'AudioSplit : un mutex Windows nommé empêche deux copies
//! simultanées ; un second lancement ramène la fenêtre existante au premier
//! plan (même masquée dans la zone de notification) puis s'arrête.

use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, E_ACCESSDENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SetLastError,
    WIN32_ERROR,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
};
use windows::core::PCWSTR;

use crate::audio::win::{pcwstr, to_wide};

/// Nom du mutex Windows qui garantit une seule copie d'AudioSplit par session.
const SINGLE_INSTANCE_MUTEX: &str = r"Local\AudioSplit.SingleInstance";

/// Attente maximale de la fenêtre de la première copie au démarrage.
const FOCUS_WAIT: Duration = Duration::from_millis(1500);
const FOCUS_STEP: Duration = Duration::from_millis(100);

/// Résultat de la prise du mutex d'instance unique.
pub enum SingleInstanceGuard {
    /// Cette copie détient le mutex ; le garder jusqu'à la fin du programme.
    Owner(SingleInstance),
    /// Une autre copie d'AudioSplit tourne déjà dans la session.
    AlreadyRunning,
    /// Le mutex n'a pas pu être créé pour une autre raison ; l'application
    /// continue sans verrou.
    Unavailable,
}

/// Mutex d'instance unique, libéré automatiquement à la fermeture.
pub struct SingleInstance(HANDLE);

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY : poignée valide obtenue par CreateMutexW.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn acquire_named_instance(name: &str) -> SingleInstanceGuard {
    let wide = to_wide(name);
    // SAFETY : nom UTF-16 terminé par un zéro ; aucun attribut de sécurité.
    unsafe {
        SetLastError(WIN32_ERROR(0));
        match CreateMutexW(None, false, pcwstr(&wide)) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(handle);
                    SingleInstanceGuard::AlreadyRunning
                } else {
                    SingleInstanceGuard::Owner(SingleInstance(handle))
                }
            }
            // Un mutex du même nom créé par une copie plus privilégiée refuse
            // l'accès : c'est aussi la preuve qu'AudioSplit tourne déjà.
            Err(error) if error.code() == E_ACCESSDENIED => SingleInstanceGuard::AlreadyRunning,
            Err(_) => SingleInstanceGuard::Unavailable,
        }
    }
}

/// Prend le mutex d'instance unique d'AudioSplit.
pub fn acquire_single_instance() -> SingleInstanceGuard {
    acquire_named_instance(SINGLE_INSTANCE_MUTEX)
}

/// Ramène au premier plan la fenêtre d'une copie d'AudioSplit déjà ouverte
/// (y compris si elle est masquée dans la zone de notification). Réessaie
/// pendant 1,5 seconde au cas où la première copie n'a pas encore créé sa
/// fenêtre (double-clic très rapide).
pub fn focus_existing_window(title: &str) {
    let wide = to_wide(title);
    let mut remaining = FOCUS_WAIT;
    loop {
        // SAFETY : appels Win32 avec une chaîne valide.
        unsafe {
            if let Ok(hwnd) = FindWindowW(PCWSTR::null(), pcwstr(&wide)) {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                return;
            }
        }
        if remaining.is_zero() {
            return;
        }
        let step = remaining.min(FOCUS_STEP);
        std::thread::sleep(step);
        remaining -= step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn single_instance_mutex_is_exclusive() {
        let name = format!(r"Local\AudioSplit.Test.{}", std::process::id());
        let first = acquire_named_instance(&name);
        assert!(matches!(first, SingleInstanceGuard::Owner(_)));
        assert!(matches!(
            acquire_named_instance(&name),
            SingleInstanceGuard::AlreadyRunning
        ));
        drop(first);
        let again = acquire_named_instance(&name);
        assert!(matches!(again, SingleInstanceGuard::Owner(_)));
        drop(again);
    }

    #[test]
    fn focus_gives_up_when_no_window_matches() {
        // Titre inexistant : la boucle d'attente doit se terminer sans bloquer.
        let start = Instant::now();
        focus_existing_window("AudioSplit — titre de test inexistant");
        assert!(start.elapsed() < Duration::from_millis(3000));
    }
}
