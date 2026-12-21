//! Remise de l'état audio de Windows en ordre à la fermeture d'AudioSplit.
//!
//! Pendant son fonctionnement, AudioSplit modifie deux choses dans Windows :
//! les routages persistants par application (`SetPersistedDefaultAudioEndpoint`)
//! et, quand un profil ou l'utilisateur le demande, les appareils par défaut.
//! Windows conserve ces choix après la fermeture du programme. À la fermeture,
//! ce module rend immédiatement leur appareil par défaut aux applications
//! actuellement routées, efface tous les routages persistants par application
//! et rétablit les appareils par défaut qu'AudioSplit avait changés. Les
//! réglages propres à AudioSplit (profils, thème, raccourci…) restent
//! enregistrés dans `config.toml` ; les volumes restent ceux de Windows.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Media::Audio::{IMMDeviceEnumerator, eConsole};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};

use super::engine::CLSID_MMDEVICE_ENUMERATOR;
use super::policy_config::{DefaultDeviceSetter, PolicyConfig};
use super::{Flow, win};

/// Verrou qui sérialise les modifications de routage du fil audio et la remise
/// en état de fermeture.
static ROUTE_LOCK: Mutex<()> = Mutex::new(());
/// Vrai dès que la remise en état a commencé : plus aucun routage ne doit être
/// appliqué.
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);
/// Journal des changements faits par AudioSplit pendant cette session.
static JOURNAL: Mutex<Journal> = Mutex::new(Journal::new());

/// Journal des modifications d'AudioSplit : appareils par défaut d'origine et
/// choisis, applications routées vers un appareil précis.
struct Journal {
    /// Vrai une fois les appareils par défaut d'origine mémorisés.
    known: bool,
    /// Appareil par défaut au lancement d'AudioSplit : [sortie, entrée].
    original: [Option<String>; 2],
    /// Dernier appareil par défaut choisi par AudioSplit : [sortie, entrée].
    set: [Option<String>; 2],
    /// Applications actuellement routées vers un appareil précis (dernière
    /// photo du fil audio), avec les processus ciblés, pour leur rendre tout de
    /// suite le son par défaut à la fermeture.
    live_routes: Vec<(Flow, Vec<u32>)>,
    /// Vrai une fois la remise en état effectuée (elle n'a lieu qu'une fois).
    restored: bool,
}

/// Ce qu'il faut remettre en état à la fermeture.
struct Plan {
    original: [Option<String>; 2],
    set: [Option<String>; 2],
    live_routes: Vec<(Flow, Vec<u32>)>,
}

impl Journal {
    const fn new() -> Self {
        Self {
            known: false,
            original: [None, None],
            set: [None, None],
            live_routes: Vec::new(),
            restored: false,
        }
    }

    /// Mémorise les appareils par défaut d'origine, une seule fois.
    fn remember_start(&mut self, output: Option<String>, input: Option<String>) {
        if self.known {
            return;
        }
        self.known = true;
        self.original = [output, input];
    }

    /// Retient l'appareil par défaut choisi par AudioSplit pour ce flux.
    fn remember_change(&mut self, flow: Flow, device_id: &str) {
        self.set[flow_slot(flow)] = Some(device_id.to_string());
    }

    /// Remplace la liste des applications actuellement routées (dernière
    /// photo du fil audio).
    fn remember_live_routes(&mut self, routes: Vec<(Flow, Vec<u32>)>) {
        self.live_routes = routes;
    }

    /// Extrait le plan de remise en état. Renvoie `None` si elle a déjà eu lieu.
    fn take_plan(&mut self) -> Option<Plan> {
        if self.restored {
            return None;
        }
        self.restored = true;
        Some(Plan {
            original: self.original.clone(),
            set: self.set.clone(),
            live_routes: std::mem::take(&mut self.live_routes),
        })
    }
}

fn lock_journal() -> std::sync::MutexGuard<'static, Journal> {
    JOURNAL.lock().unwrap_or_else(|poison| poison.into_inner())
}

fn flow_slot(flow: Flow) -> usize {
    match flow {
        Flow::Output => 0,
        Flow::Input => 1,
    }
}

/// Mémorise les appareils par défaut de Windows au démarrage d'AudioSplit,
/// avant que l'application ne les modifie.
pub fn remember_start(output: Option<String>, input: Option<String>) {
    lock_journal().remember_start(output, input);
}

/// Signale qu'AudioSplit vient de changer l'appareil par défaut d'un flux.
pub fn remember_default_change(flow: Flow, device_id: &str) {
    lock_journal().remember_change(flow, device_id);
}

/// Remplace la liste des applications actuellement routées vers un appareil
/// précis (mise à jour à chaque photo du fil audio).
pub fn remember_live_routes(routes: Vec<(Flow, Vec<u32>)>) {
    lock_journal().remember_live_routes(routes);
}

/// Vrai pendant la fermeture : le fil audio ne doit plus appliquer de routage.
pub fn is_shutting_down() -> bool {
    SHUTTING_DOWN.load(Ordering::SeqCst)
}

/// Exécute une modification des routages (application ou appareil par défaut)
/// en excluant la remise en état de fermeture. Renvoie `None` si la fermeture a
/// commencé : la modification ne doit pas être appliquée.
pub fn change_routes<T>(change: impl FnOnce() -> T) -> Option<T> {
    let _guard = ROUTE_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
    if is_shutting_down() {
        return None;
    }
    Some(change())
}

/// Retire les réglages de routage d'AudioSplit : rend leur appareil par défaut
/// aux applications actuellement routées, efface les routages persistants par
/// application et rétablit les appareils par défaut changés par AudioSplit.
/// Sans effet si la remise en état a déjà eu lieu.
///
/// Appelée au moment de quitter, depuis le fil du menu de notification ou le
/// fil principal d'eframe : l'initialisation COM est faite ici pour le fil
/// appelant.
pub fn restore_on_exit() {
    SHUTTING_DOWN.store(true, Ordering::SeqCst);
    let Some(plan) = lock_journal().take_plan() else {
        return;
    };
    // Attend la fin d'une éventuelle modification de routage en cours, puis
    // plus aucune ne peut commencer (voir `change_routes`).
    let _guard = ROUTE_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());

    // Le fil appelant n'a peut-être pas initialisé COM (fil du menu de
    // notification), ou l'a fait dans un autre mode (fil principal d'eframe).
    // Un échec quand COM est déjà initialisé n'empêche pas les appels ci-dessous.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let policy = PolicyConfig::new(win::windows_build()).ok();
    if let Some(policy) = &policy {
        // 1. Applications actuellement routées (y compris par un réglage d'une
        //    session précédente) : elles reprennent tout de suite le chemin par
        //    défaut de Windows, sans attendre un redémarrage.
        for (flow, pids) in &plan.live_routes {
            for &pid in pids {
                let _ = policy.set_endpoint(pid, *flow, None);
            }
        }
        // 2. Tous les routages persistants par application, y compris ceux des
        //    applications fermées et ceux restés d'une session précédente.
        let _ = policy.clear_all_endpoints();
    }

    // 3. Appareils par défaut changés par AudioSplit pendant la session.
    if plan.set.iter().all(Option::is_none) {
        return;
    }
    let Ok(setter) = DefaultDeviceSetter::new() else {
        return;
    };
    let Ok(enumerator) = (unsafe {
        CoCreateInstance::<_, IMMDeviceEnumerator>(&CLSID_MMDEVICE_ENUMERATOR, None, CLSCTX_ALL)
    }) else {
        return;
    };
    for (flow, slot) in [(Flow::Output, 0usize), (Flow::Input, 1usize)] {
        let current = current_default_endpoint(&enumerator, flow);
        if let Some(target) = default_to_restore(
            plan.original[slot].as_deref(),
            plan.set[slot].as_deref(),
            current.as_deref(),
        ) {
            let _ = setter.set_default_endpoint(target);
        }
    }
}

/// Appareil par défaut actuel de Windows pour ce flux (rôle console, comme
/// dans le reste de l'application).
fn current_default_endpoint(enumerator: &IMMDeviceEnumerator, flow: Flow) -> Option<String> {
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(flow.data_flow(), eConsole) }.ok()?;
    let raw = unsafe { device.GetId().ok()? };
    let id = unsafe { win::take_pwstr(raw) };
    if id.is_empty() { None } else { Some(id) }
}

/// Choisit l'appareil à rétablir pour un flux : seulement si AudioSplit a
/// changé l'appareil par défaut, que Windows utilise toujours celui qu'il a
/// choisi, et que l'appareil d'origine est différent.
fn default_to_restore<'a>(
    original: Option<&'a str>,
    set_by_us: Option<&str>,
    current: Option<&str>,
) -> Option<&'a str> {
    let set = set_by_us?;
    let current = current?;
    // L'utilisateur ou Windows a changé l'appareil entre-temps : on n'y touche pas.
    if !current.eq_ignore_ascii_case(set) {
        return None;
    }
    let original = original?;
    if original.eq_ignore_ascii_case(set) {
        return None;
    }
    Some(original)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEAKERS: &str = "{0.0.0.00000000}.{haut-parleurs}";
    const HEADPHONES: &str = "{0.0.0.00000000}.{casque}";
    const OTHER: &str = "{0.0.0.00000000}.{autre}";
    const MIC: &str = "{0.0.1.00000000}.{micro}";

    #[test]
    fn journal_remembers_initial_defaults_only_once() {
        let mut journal = Journal::new();
        journal.remember_start(Some(SPEAKERS.into()), Some(MIC.into()));
        journal.remember_start(Some(OTHER.into()), None);
        let plan = journal.take_plan().expect("plan attendu");
        assert_eq!(plan.original, [Some(SPEAKERS.into()), Some(MIC.into())]);
        assert_eq!(plan.set, [None, None]);
        assert!(plan.live_routes.is_empty());
    }

    #[test]
    fn journal_plan_is_taken_once_and_records_changes_per_flow() {
        let mut journal = Journal::new();
        journal.remember_start(Some(SPEAKERS.into()), Some(MIC.into()));
        journal.remember_change(Flow::Output, HEADPHONES);
        journal.remember_change(Flow::Input, "micro-usb");
        journal.remember_live_routes(vec![(Flow::Output, vec![10, 20])]);
        // Une photo plus récente remplace la précédente.
        journal.remember_live_routes(vec![(Flow::Output, vec![10, 20]), (Flow::Input, vec![30])]);
        let plan = journal.take_plan().expect("plan attendu");
        assert_eq!(plan.set[0].as_deref(), Some(HEADPHONES));
        assert_eq!(plan.set[1].as_deref(), Some("micro-usb"));
        assert_eq!(
            plan.live_routes,
            vec![(Flow::Output, vec![10, 20]), (Flow::Input, vec![30])]
        );
        assert!(journal.take_plan().is_none());
    }

    #[test]
    fn default_is_restored_only_when_it_is_still_our_choice() {
        // AudioSplit a choisi le casque et Windows l'utilise encore : on remet
        // les haut-parleurs d'origine.
        assert_eq!(
            default_to_restore(Some(SPEAKERS), Some(HEADPHONES), Some(HEADPHONES)),
            Some(SPEAKERS)
        );
        // Changé entre-temps par Windows ou par l'utilisateur : on n'y touche pas.
        assert_eq!(
            default_to_restore(Some(SPEAKERS), Some(HEADPHONES), Some(OTHER)),
            None
        );
        // AudioSplit n'a jamais changé l'appareil par défaut.
        assert_eq!(
            default_to_restore(Some(SPEAKERS), None, Some(SPEAKERS)),
            None
        );
        // L'appareil d'origine est déjà celui en service.
        assert_eq!(
            default_to_restore(Some(SPEAKERS), Some(SPEAKERS), Some(SPEAKERS)),
            None
        );
        // Aucun appareil d'origine connu, ou aucun appareil courant.
        assert_eq!(
            default_to_restore(None, Some(HEADPHONES), Some(HEADPHONES)),
            None
        );
        assert_eq!(
            default_to_restore(Some(SPEAKERS), Some(HEADPHONES), None),
            None
        );
        // Comparaison sans tenir compte de la casse.
        let upper = HEADPHONES.to_uppercase();
        assert_eq!(
            default_to_restore(Some(SPEAKERS), Some(HEADPHONES), Some(upper.as_str())),
            Some(SPEAKERS)
        );
    }
}
