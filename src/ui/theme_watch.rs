//! Surveillance du thème clair/sombre de Windows quand le thème « Système »
//! est choisi. La lecture du registre se fait dans un fil de fond ; le fil
//! d'interface n'est réveillé que lorsque le thème change réellement, ce qui
//! supprime le redessin périodique et garde la mémoire résidente au repos.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use eframe::egui;

use super::theme;

/// Intervalle entre deux lectures du thème Windows en mode Système.
const POLL_INTERVAL: Duration = Duration::from_millis(1500);

/// Fil de surveillance du thème Windows (un seul par application).
pub struct ThemeWatch {
    /// Ordres d'activation (vrai pour le thème « Système »).
    commands: Sender<bool>,
}

impl ThemeWatch {
    /// Démarre la surveillance. `enabled` est vrai pour le thème « Système ».
    pub fn start(ctx: egui::Context, enabled: bool) -> Self {
        Self::start_with(
            enabled,
            POLL_INTERVAL,
            move || ctx.request_repaint(),
            crate::system::system_prefers_dark,
            theme::is_dark,
        )
    }

    /// Démarre la surveillance avec des dépendances injectables (tests).
    fn start_with(
        enabled: bool,
        period: Duration,
        wake: impl Fn() + Send + 'static,
        prefers_dark: impl Fn() -> bool + Send + 'static,
        current_dark: impl Fn() -> bool + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel::<bool>();
        let _ = std::thread::Builder::new()
            .name("theme-watch".to_string())
            .spawn(move || watch_theme(rx, enabled, period, wake, prefers_dark, current_dark));
        Self { commands: tx }
    }

    /// Active ou désactive la surveillance selon le thème choisi.
    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.commands.send(enabled);
    }
}

/// Boucle du fil : active, lit le thème à chaque période et réveille
/// l'interface seulement s'il diffère de celui affiché ; inactive, dort sur
/// le canal sans aucun réveil périodique.
fn watch_theme(
    rx: Receiver<bool>,
    mut active: bool,
    period: Duration,
    wake: impl Fn(),
    prefers_dark: impl Fn() -> bool,
    current_dark: impl Fn() -> bool,
) {
    loop {
        let command = if active {
            match rx.recv_timeout(period) {
                Ok(value) => Some(value),
                Err(RecvTimeoutError::Timeout) => {
                    if prefers_dark() != current_dark() {
                        wake();
                    }
                    None
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(value) => Some(value),
                Err(_) => break,
            }
        };
        if let Some(value) = command {
            active = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;
    use std::time::Instant;

    fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if condition() {
                return true;
            }
            thread::sleep(Duration::from_millis(5));
        }
        condition()
    }

    #[test]
    fn watches_only_when_enabled_and_wakes_on_change() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let prefers = Arc::new(AtomicBool::new(true));
        let current = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<bool>();
        let (w, p, c) = (wakes.clone(), prefers.clone(), current.clone());
        let handle = thread::spawn(move || {
            watch_theme(
                rx,
                true,
                Duration::from_millis(10),
                move || {
                    w.fetch_add(1, Ordering::SeqCst);
                },
                move || p.load(Ordering::SeqCst),
                move || c.load(Ordering::SeqCst),
            );
        });

        // Thème de Windows différent de celui affiché : l'interface est réveillée.
        assert!(wait_until(
            || wakes.load(Ordering::SeqCst) > 0,
            Duration::from_millis(500)
        ));

        // Dès que l'interface a appliqué le thème, plus aucun réveil.
        current.store(true, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(30));
        let settled = wakes.load(Ordering::SeqCst);
        thread::sleep(Duration::from_millis(80));
        assert_eq!(wakes.load(Ordering::SeqCst), settled);

        // Mode Système désactivé : aucun réveil, même si le thème diffère.
        tx.send(false).unwrap();
        prefers.store(false, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(30));
        let paused = wakes.load(Ordering::SeqCst);
        thread::sleep(Duration::from_millis(80));
        assert_eq!(wakes.load(Ordering::SeqCst), paused);

        // Réactivation : la surveillance reprend et réveille l'interface.
        tx.send(true).unwrap();
        assert!(wait_until(
            || wakes.load(Ordering::SeqCst) > paused,
            Duration::from_millis(500)
        ));

        drop(tx);
        handle.join().unwrap();
    }
}
