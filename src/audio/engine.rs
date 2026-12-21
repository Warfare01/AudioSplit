//! Fil de travail audio : énumération WASAPI, routage par application, profils.
//!
//! Ce fil possède tous les objets COM. Il tourne en boucle : il attend une
//! commande de l'interface ou le prochain rafraîchissement, applique la
//! commande, relit l'état de Windows, puis envoie une [`Snapshot`].

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::ptr;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use windows::core::{GUID, Interface};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AudioSessionState, AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, eConsole,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, STGM_READ, CoInitializeEx};
use windows::Win32::System::Variant::{VT_BSTR, VT_LPWSTR};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

use super::policy_config::{DefaultDeviceSetter, PolicyConfig, WIN11_BUILD};
use super::restore;
use super::win;
use super::{
    APP_ICON_SIZE, AppAudio, AppInfo, Command, DeviceInfo, Devices, Flow, Notice, POLL_INTERVAL,
    RouteWant, Snapshot, WorkerMessage,
};

/// `CLSID_MMDeviceEnumerator` (classe `MMDeviceEnumerator`).
pub(crate) const CLSID_MMDEVICE_ENUMERATOR: GUID =
    GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);

/// Période minimale entre deux tentatives d'application d'un profil qui a
/// échoué (par exemple appareil débranché).
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(6);

/// Message quand une sortie n'est plus dans la liste (débranchée ou disparue).
const DEVICE_NOT_FOUND_TEXT: &str =
    "Appareil introuvable : il a peut-être été débranché. Actualisez la liste, puis réessayez.";

struct FoundDevice {
    device: IMMDevice,
    info: DeviceInfo,
}

struct AppAccum {
    info: Arc<AppInfo>,
    output_pids: BTreeSet<u32>,
    input_pids: BTreeSet<u32>,
    /// Processus ayant une fenêtre ouverte, même sans session audio.
    window_pids: BTreeSet<u32>,
    volume: Option<u8>,
    muted: bool,
}

/// Réglage retenu pour une application sans session audio dans un flux.
#[derive(Clone, Debug, PartialEq)]
struct PendingRoute {
    device: Option<String>,
    /// Vrai si le réglage vient du profil actif (annulé quand il change).
    from_profile: bool,
}

/// Réglages en attente par flux. Windows refuse un routage par application
/// sans session audio (`E_INVALIDARG`) : le choix est retenu ici puis appliqué
/// dès qu'une session de lecture ou de micro apparaît.
#[derive(Debug, Default)]
struct PendingRoutes {
    output: BTreeMap<String, PendingRoute>,
    input: BTreeMap<String, PendingRoute>,
}

impl PendingRoutes {
    fn map(&self, flow: Flow) -> &BTreeMap<String, PendingRoute> {
        match flow {
            Flow::Output => &self.output,
            Flow::Input => &self.input,
        }
    }

    fn map_mut(&mut self, flow: Flow) -> &mut BTreeMap<String, PendingRoute> {
        match flow {
            Flow::Output => &mut self.output,
            Flow::Input => &mut self.input,
        }
    }

    fn set(&mut self, key: &str, flow: Flow, device: Option<String>, from_profile: bool) {
        self.map_mut(flow).insert(
            key.to_lowercase(),
            PendingRoute {
                device,
                from_profile,
            },
        );
    }

    fn clear(&mut self, key: &str, flow: Flow) {
        self.map_mut(flow).remove(&key.to_lowercase());
    }

    /// Annule les réglages posés par un profil, garde les choix manuels.
    fn clear_profile(&mut self) {
        self.output.retain(|_, pending| !pending.from_profile);
        self.input.retain(|_, pending| !pending.from_profile);
    }

    /// Réglage en attente pour ce flux (`Some(None)` = retour au défaut).
    fn route(&self, key: &str, flow: Flow) -> Option<Option<String>> {
        self.map(flow)
            .get(&key.to_lowercase())
            .map(|pending| pending.device.clone())
    }

    fn from_profile(&self, key: &str, flow: Flow) -> bool {
        self.map(flow)
            .get(&key.to_lowercase())
            .map(|pending| pending.from_profile)
            .unwrap_or(false)
    }

    fn list(&self, key: &str) -> Vec<(Flow, Option<String>)> {
        let mut pending = Vec::new();
        if let Some(device) = self.route(key, Flow::Output) {
            pending.push((Flow::Output, device));
        }
        if let Some(device) = self.route(key, Flow::Input) {
            pending.push((Flow::Input, device));
        }
        pending
    }

    fn keys(&self) -> Vec<String> {
        let keys: BTreeSet<&String> = self.output.keys().chain(self.input.keys()).collect();
        keys.into_iter().cloned().collect()
    }
}

struct FailureState {
    at: Instant,
    message: String,
}

/// Moteur audio : possède les objets COM et la dernière photo de l'état.
struct Engine {
    enumerator: IMMDeviceEnumerator,
    policy: Option<PolicyConfig>,
    setter: Option<DefaultDeviceSetter>,
    routing_supported: bool,
    routing_error: Option<String>,
    app_cache: HashMap<String, Arc<AppInfo>>,
    /// Sorties actives (identifiant en minuscules), pour régler leur volume
    /// sans relire toute la liste des appareils.
    output_devices: HashMap<String, IMMDevice>,
    /// Contrôles de volume des sessions de lecture actives, par application
    /// (clé en minuscules), pour régler le volume d'une application.
    app_sessions: HashMap<String, Vec<ISimpleAudioVolume>>,
    /// Réglages choisis pour des applications ouvertes sans son dans le flux
    /// concerné. Windows refuse le routage sans session audio : appliqués dès
    /// la lecture.
    pending: PendingRoutes,
    state: Snapshot,
}

impl Engine {
    fn new() -> Result<Self, String> {
        let build = win::windows_build();
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&CLSID_MMDEVICE_ENUMERATOR, None, CLSCTX_ALL) }.map_err(
                |e| {
                    format!(
                        "Impossible de joindre le service audio de Windows (code 0x{:08X}).",
                        e.code().0 as u32
                    )
                },
            )?;

        let routing_supported = build >= WIN11_BUILD;
        let mut routing_error = None;
        let policy = if routing_supported {
            match PolicyConfig::new(build) {
                Ok(p) => Some(p),
                Err(hr) => {
                    routing_error = Some(format!(
                        "Le routage par application de Windows 11 n'a pas pu être ouvert (code 0x{:08X}). Seuls les appareils par défaut sont disponibles.",
                        hr.0 as u32
                    ));
                    None
                }
            }
        } else {
            routing_error = Some(
                "Le routage par application demande Windows 11. Mettez Windows à jour pour choisir une sortie et un micro par application."
                    .to_string(),
            );
            None
        };

        let setter = DefaultDeviceSetter::new().ok();

        Ok(Self {
            enumerator,
            policy,
            setter,
            routing_supported: routing_supported && routing_error.is_none(),
            routing_error,
            app_cache: HashMap::new(),
            output_devices: HashMap::new(),
            app_sessions: HashMap::new(),
            pending: PendingRoutes::default(),
            state: Snapshot::default(),
        })
    }

    fn find_app(&self, key: &str) -> Option<AppAudio> {
        self.state
            .apps
            .iter()
            .find(|a| a.info.key.eq_ignore_ascii_case(key))
            .cloned()
    }

    /// Relit les appareils, les sessions actives et les routages mémorisés.
    fn refresh_state(&mut self) {
        let outputs = enumerate_devices(&self.enumerator, Flow::Output);
        let inputs = enumerate_devices(&self.enumerator, Flow::Input);
        let devices = Devices {
            outputs: outputs.iter().map(|d| d.info.clone()).collect(),
            inputs: inputs.iter().map(|d| d.info.clone()).collect(),
            default_output: default_endpoint_id(&self.enumerator, Flow::Output),
            default_input: default_endpoint_id(&self.enumerator, Flow::Input),
        };
        let (apps, sessions) = self.collect_apps(&outputs, &inputs);
        self.app_sessions = sessions;
        self.output_devices = outputs
            .iter()
            .map(|found| (found.info.id.to_lowercase(), found.device.clone()))
            .collect();
        self.state = Snapshot {
            devices,
            apps,
            routing_supported: self.routing_supported,
            routing_error: self.routing_error.clone(),
            updated_at: Some(Instant::now()),
        };
        // Applications actuellement routées vers un appareil précis : à la
        // fermeture, elles reprendront immédiatement le chemin par défaut.
        restore::remember_live_routes(live_routes(&self.state.apps));
    }

    fn info_for_pid(&mut self, pid: u32) -> Option<Arc<AppInfo>> {
        let path = win::process_image_path(pid)?;
        let exe = std::path::Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("processus.exe")
            .to_string();
        let key = exe.to_lowercase();
        if let Some(info) = self.app_cache.get(&key) {
            return Some(info.clone());
        }

        let stem = std::path::Path::new(&exe)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&exe);
        let name = win::file_description(&path).unwrap_or_else(|| capitalize(stem));
        let icon = win::extract_icon_rgba(&path, APP_ICON_SIZE).map(Arc::new);
        let info = Arc::new(AppInfo {
            key: key.clone(),
            exe,
            name,
            icon,
        });
        self.app_cache.insert(key, info.clone());
        Some(info)
    }

    fn collect_apps(
        &mut self,
        outputs: &[FoundDevice],
        inputs: &[FoundDevice],
    ) -> (Vec<AppAudio>, HashMap<String, Vec<ISimpleAudioVolume>>) {
        let mut acc: BTreeMap<String, AppAccum> = BTreeMap::new();
        let mut app_sessions: HashMap<String, Vec<ISimpleAudioVolume>> = HashMap::new();
        let own_pid = std::process::id();

        for (flow, devices) in [(Flow::Output, outputs), (Flow::Input, inputs)] {
            for found in devices {
                let Ok(manager) = (unsafe {
                    found
                        .device
                        .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                }) else {
                    continue;
                };
                let Ok(sessions) = (unsafe { manager.GetSessionEnumerator() }) else {
                    continue;
                };
                let count = unsafe { sessions.GetCount().unwrap_or(0) };
                for index in 0..count {
                    let Ok(control) = (unsafe { sessions.GetSession(index) }) else {
                        continue;
                    };
                    let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                        continue;
                    };
                    // Les sons système ne sont pas une application : on les ignore.
                    // S_OK (0) signifie « session de sons système » ; S_FALSE (1) non.
                    if unsafe { control2.IsSystemSoundsSession() }.0 == 0 {
                        continue;
                    }
                    let state = unsafe { control.GetState() }.unwrap_or(AudioSessionState(0));
                    if state != AudioSessionStateActive {
                        continue;
                    }
                    let pid = unsafe { control2.GetProcessId() }.unwrap_or(0);
                    if pid == 0 || pid == 4 || pid == own_pid {
                        continue;
                    }
                    let Some(info) = self.info_for_pid(pid) else {
                        continue;
                    };
                    let app_key = info.key.clone();
                    let entry = acc.entry(app_key.clone()).or_insert_with(|| AppAccum {
                        info,
                        output_pids: BTreeSet::new(),
                        input_pids: BTreeSet::new(),
                        window_pids: BTreeSet::new(),
                        volume: None,
                        muted: false,
                    });
                    match flow {
                        Flow::Output => {
                            entry.output_pids.insert(pid);
                            // Volume et muet de l'application : ceux de sa
                            // première session de lecture active.
                            if let Ok(simple) = control.cast::<ISimpleAudioVolume>() {
                                if entry.volume.is_none()
                                    && let Ok(scalar) = (unsafe { simple.GetMasterVolume() })
                                {
                                    entry.volume = Some(scalar_to_percent(scalar));
                                    entry.muted = unsafe { simple.GetMute() }
                                        .map(|value| value.as_bool())
                                        .unwrap_or(false);
                                }
                                if entry.volume.is_some() {
                                    app_sessions.entry(app_key).or_default().push(simple);
                                }
                            }
                        }
                        Flow::Input => {
                            entry.input_pids.insert(pid);
                        }
                    }
                }
            }
        }

        // Toutes les applications ouvertes, même sans son en cours : une
        // fenêtre principale visible suffit. Le focus n'a aucune importance.
        for pid in win::open_app_process_ids() {
            if pid == 0 || pid == 4 || pid == own_pid {
                continue;
            }
            let Some(info) = self.info_for_pid(pid) else {
                continue;
            };
            let app_key = info.key.clone();
            let entry = acc.entry(app_key).or_insert_with(|| AppAccum {
                info,
                output_pids: BTreeSet::new(),
                input_pids: BTreeSet::new(),
                window_pids: BTreeSet::new(),
                volume: None,
                muted: false,
            });
            entry.window_pids.insert(pid);
        }

        let mut apps: Vec<AppAudio> = acc
            .into_values()
            .map(|a| {
                let output_pids: Vec<u32> = a.output_pids.into_iter().collect();
                let input_pids: Vec<u32> = a.input_pids.into_iter().collect();
                let window_pids: Vec<u32> = a.window_pids.into_iter().collect();
                let mut all_pids = BTreeSet::new();
                all_pids.extend(output_pids.iter().copied());
                all_pids.extend(input_pids.iter().copied());
                all_pids.extend(window_pids.iter().copied());
                let pids: Vec<u32> = all_pids.into_iter().collect();
                let sample_pid = output_pids
                    .first()
                    .or_else(|| input_pids.first())
                    .or_else(|| window_pids.first())
                    .copied();
                let policy = self.policy.as_ref();
                let output_route = sample_pid
                    .and_then(|pid| policy.and_then(|p| p.get_endpoint(pid, Flow::Output)));
                let input_route = sample_pid
                    .and_then(|pid| policy.and_then(|p| p.get_endpoint(pid, Flow::Input)));
                let pending = self.pending.list(&a.info.key);
                AppAudio {
                    info: a.info,
                    output_pids,
                    input_pids,
                    pids,
                    output_route,
                    input_route,
                    pending,
                    volume: a.volume,
                    muted: a.muted,
                }
            })
            .collect();
        apps.sort_by(|a, b| {
            a.info
                .name
                .to_lowercase()
                .cmp(&b.info.name.to_lowercase())
                .then_with(|| a.info.key.cmp(&b.info.key))
        });
        (apps, app_sessions)
    }

    /// Applique un appareil (ou le retour au défaut) aux processus donnés.
    fn apply_route(
        &self,
        pids: &[u32],
        flow: Flow,
        device_id: Option<&str>,
    ) -> Result<(), String> {
        let Some(policy) = self.policy.as_ref() else {
            return Err(self.routing_error.clone().unwrap_or_else(|| {
                "Le routage par application n'est pas disponible sur cette version de Windows."
                    .to_string()
            }));
        };
        if pids.is_empty() {
            return Err(
                "Application introuvable : elle n'est peut-être plus ouverte. Actualisez la liste, puis réessayez."
                    .to_string(),
            );
        }
        if let Some(id) = device_id {
            if self.state.devices.find(flow, id).is_none() {
                return Err(
                    "Appareil introuvable : il a peut-être été débranché. Actualisez la liste, puis choisissez un autre appareil."
                        .to_string(),
                );
            }
        }
        let outcome = restore::change_routes(|| {
            for &pid in pids {
                if let Err(hr) = policy.set_endpoint(pid, flow, device_id) {
                    return Err(route_error_text(hr, flow, device_id.is_some()));
                }
            }
            Ok(())
        });
        // `None` : la fermeture a commencé, plus aucun routage ne doit être appliqué.
        outcome.unwrap_or(Ok(()))
    }

    /// Texte lisible d'un appareil cible pour un message de confirmation.
    fn route_label(&self, flow: Flow, device: Option<&str>) -> String {
        match device {
            None => "par défaut (Windows)".to_string(),
            Some(id) => self
                .state
                .devices
                .find(flow, id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "appareil introuvable".to_string()),
        }
    }

    /// Règle le volume principal d'une sortie (0 à 100). Renvoie le
    /// pourcentage appliqué.
    fn set_device_volume(&self, device_id: &str, percent: u8) -> Result<u8, String> {
        let control = self.output_volume_control(device_id)?;
        let percent = percent.min(100);
        unsafe { control.SetMasterVolumeLevelScalar(percent_to_scalar(percent), ptr::null()) }
            .map_err(|error| volume_error_text(error.code()))?;
        // Relit la valeur appliquée : certains pilotes arrondissent le volume.
        Ok(unsafe { control.GetMasterVolumeLevelScalar() }
            .map(scalar_to_percent)
            .unwrap_or(percent))
    }

    /// Coupe (`true`) ou réactive (`false`) le son d'une sortie. Renvoie l'état
    /// appliqué.
    fn set_device_muted(&self, device_id: &str, muted: bool) -> Result<bool, String> {
        let control = self.output_volume_control(device_id)?;
        unsafe { control.SetMute(muted, ptr::null()) }
            .map_err(|error| volume_error_text(error.code()))?;
        Ok(unsafe { control.GetMute() }
            .map(|value| value.as_bool())
            .unwrap_or(muted))
    }

    /// Ouvre le contrôle de volume d'une sortie active.
    fn output_volume_control(&self, device_id: &str) -> Result<IAudioEndpointVolume, String> {
        let Some(device) = self.output_devices.get(&device_id.to_lowercase()) else {
            return Err(DEVICE_NOT_FOUND_TEXT.to_string());
        };
        endpoint_volume(device).map_err(|error| volume_error_text(error.code()))
    }

    /// Met à jour le volume connu d'une sortie dans la photo courante, sans
    /// attendre le prochain rafraîchissement complet.
    fn update_output_volume(&mut self, device_id: &str, volume: Option<u8>, muted: Option<bool>) {
        let Some(device) = self
            .state
            .devices
            .outputs
            .iter_mut()
            .find(|device| device.id.eq_ignore_ascii_case(device_id))
        else {
            return;
        };
        if let Some(volume) = volume {
            device.volume = Some(volume);
        }
        if let Some(muted) = muted {
            device.muted = muted;
        }
    }

    /// Règle le volume d'une application (0 à 100). Renvoie le pourcentage
    /// appliqué.
    fn set_app_volume(&self, key: &str, percent: u8) -> Result<u8, String> {
        let controls = self.app_volume_controls(key)?;
        let percent = percent.min(100);
        let scalar = percent_to_scalar(percent);
        let mut applied = None;
        for control in controls {
            unsafe { control.SetMasterVolume(scalar, ptr::null()) }
                .map_err(|error| app_volume_error_text(error.code()))?;
            if applied.is_none() {
                applied = Some(
                    unsafe { control.GetMasterVolume() }
                        .map(scalar_to_percent)
                        .unwrap_or(percent),
                );
            }
        }
        Ok(applied.unwrap_or(percent))
    }

    /// Coupe (`true`) ou réactive (`false`) le son d'une application. Renvoie
    /// l'état appliqué.
    fn set_app_muted(&self, key: &str, muted: bool) -> Result<bool, String> {
        let controls = self.app_volume_controls(key)?;
        let mut applied = None;
        for control in controls {
            unsafe { control.SetMute(muted, ptr::null()) }
                .map_err(|error| app_volume_error_text(error.code()))?;
            if applied.is_none() {
                applied = Some(
                    unsafe { control.GetMute() }
                        .map(|value| value.as_bool())
                        .unwrap_or(muted),
                );
            }
        }
        Ok(applied.unwrap_or(muted))
    }

    /// Sessions de lecture actives d'une application, pour régler son volume.
    fn app_volume_controls(&self, key: &str) -> Result<&[ISimpleAudioVolume], String> {
        match self.app_sessions.get(&key.to_lowercase()) {
            Some(controls) if !controls.is_empty() => Ok(controls),
            _ => Err(
                "Cette application n'a pas de lecture en cours à régler. Lancez une lecture, puis réessayez."
                    .to_string(),
            ),
        }
    }

    /// Met à jour le volume connu d'une application dans la photo courante,
    /// sans attendre le prochain rafraîchissement complet.
    fn update_app_volume(&mut self, key: &str, volume: Option<u8>, muted: Option<bool>) {
        let Some(app) = self
            .state
            .apps
            .iter_mut()
            .find(|app| app.info.key.eq_ignore_ascii_case(key))
        else {
            return;
        };
        if let Some(volume) = volume {
            app.volume = Some(volume);
        }
        if let Some(muted) = muted {
            app.muted = muted;
        }
    }
}

/// Liste les applications qui suivent actuellement un appareil précis (et non
/// le choix par défaut de Windows), avec les processus à cibler pour chaque
/// flux.
fn live_routes(apps: &[AppAudio]) -> Vec<(Flow, Vec<u32>)> {
    let mut routes = Vec::new();
    for app in apps {
        if app.output_route.is_some() {
            routes.push((Flow::Output, app.pids_for(Flow::Output)));
        }
        if app.input_route.is_some() {
            routes.push((Flow::Input, app.pids_for(Flow::Input)));
        }
    }
    routes
}

/// Texte de confirmation quand un réglage de routage vient d'être appliqué.
fn route_success_text(name: &str, flow: Flow, device: Option<&str>, target: &str) -> String {
    match (flow, device) {
        (Flow::Output, Some(_)) => format!(
            "{name} : sortie réglée sur « {target} ». Si le son ne bascule pas tout de suite, mettez la lecture en pause puis relancez-la."
        ),
        (Flow::Output, None) => {
            format!("{name} suit de nouveau la sortie par défaut de Windows.")
        }
        (Flow::Input, Some(_)) => format!("{name} : micro réglé sur « {target} »."),
        (Flow::Input, None) => {
            format!("{name} suit de nouveau le micro par défaut de Windows.")
        }
    }
}

/// Texte quand le choix est retenu pour une application sans son dans ce flux.
fn pending_route_text(name: &str, flow: Flow, device: Option<&str>, target: &str) -> String {
    match (flow, device) {
        (Flow::Output, Some(_)) => format!(
            "{name} : sortie réglée sur « {target} », appliquée dès que l'application joue du son."
        ),
        (Flow::Output, None) => format!(
            "{name} suivra de nouveau la sortie par défaut de Windows dès qu'elle jouera du son."
        ),
        (Flow::Input, Some(_)) => format!(
            "{name} : micro réglé sur « {target} », appliqué dès que l'application utilise le micro."
        ),
        (Flow::Input, None) => format!(
            "{name} suivra de nouveau le micro par défaut de Windows dès qu'elle utilisera le micro."
        ),
    }
}

/// Résultat de l'application d'un profil à une application.
struct WantApplied {
    /// Description des changements (`None` si l'application était déjà réglée).
    change: Option<String>,
    /// Nombre de flux retenus en attente d'une session audio.
    pending: usize,
}

/// Applique un routage de profil à une application. Un flux sans session audio
/// active (application ouverte mais silencieuse) est retenu en attente : il
/// sera appliqué dès que l'application jouera du son ou utilisera le micro.
fn apply_want(
    engine: &mut Engine,
    app: &AppAudio,
    want: &RouteWant,
) -> Result<WantApplied, String> {
    let mut changed: Vec<String> = Vec::new();
    let mut pending = 0usize;
    for (flow, wanted) in [
        (Flow::Output, want.output.as_deref()),
        (Flow::Input, want.input.as_deref()),
    ] {
        if app.route(flow) == wanted {
            if app.pending_for(flow).is_some() {
                engine.pending.clear(&app.info.key, flow);
            }
            continue;
        }
        if app.pending_for(flow) == Some(wanted) {
            continue;
        }
        let label = match flow {
            Flow::Output => "sortie",
            Flow::Input => "entrée",
        };
        let target = engine.route_label(flow, wanted);
        let has_session = match flow {
            Flow::Output => !app.output_pids.is_empty(),
            Flow::Input => !app.input_pids.is_empty(),
        };
        if has_session {
            engine.apply_route(&app.pids_for(flow), flow, wanted)?;
            engine.pending.clear(&app.info.key, flow);
            changed.push(format!("{label} → {target}"));
        } else {
            engine
                .pending
                .set(&app.info.key, flow, wanted.map(str::to_string), true);
            pending += 1;
            changed.push(format!("{label} → {target} (en attente de lecture)"));
        }
    }
    Ok(WantApplied {
        change: if changed.is_empty() {
            None
        } else {
            Some(changed.join(", "))
        },
        pending,
    })
}

/// Boucle principale du fil audio.
pub fn run_worker(cmd_rx: Receiver<Command>, emit: impl Fn(WorkerMessage)) {
    // COM en mode multithread : les objets restent sur ce fil.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let mut engine = match Engine::new() {
        Ok(engine) => engine,
        Err(message) => {
            emit(WorkerMessage::Notice(Notice::error(message)));
            return;
        }
    };
    engine.refresh_state();
    // Appareils par défaut d'origine, avant toute modification par AudioSplit.
    restore::remember_start(
        engine.state.devices.default_output.clone(),
        engine.state.devices.default_input.clone(),
    );
    let initial = engine.state.clone();
    emit(WorkerMessage::Snapshot(initial.clone()));
    let mut last_emitted = Some(initial);

    let mut wants: Option<Vec<RouteWant>> = None;
    let mut profile_name: Option<String> = None;
    let mut applied: HashSet<String> = HashSet::new();
    let mut failures: HashMap<String, FailureState> = HashMap::new();
    let mut next_poll = Instant::now() + POLL_INTERVAL;

    loop {
        if restore::is_shutting_down() {
            break;
        }
        let timeout = next_poll.saturating_duration_since(Instant::now());
        let mut commands: Vec<Command> = Vec::new();
        match cmd_rx.recv_timeout(timeout) {
            Ok(command) => commands.push(command),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        while let Ok(command) = cmd_rx.try_recv() {
            commands.push(command);
        }

        let mut dirty = false;
        let mut changed = false;

        for command in commands {
            match command {
                Command::Refresh => {
                    dirty = true;
                }
                Command::SetDeviceVolume { device_id, percent } => {
                    match engine.set_device_volume(&device_id, percent) {
                        Ok(applied) => {
                            engine.update_output_volume(&device_id, Some(applied), None);
                            changed = true;
                        }
                        Err(error) => {
                            emit(WorkerMessage::Notice(Notice::error(error)));
                            dirty = true;
                        }
                    }
                }
                Command::SetDeviceMuted { device_id, muted } => {
                    match engine.set_device_muted(&device_id, muted) {
                        Ok(applied) => {
                            engine.update_output_volume(&device_id, None, Some(applied));
                            changed = true;
                        }
                        Err(error) => {
                            emit(WorkerMessage::Notice(Notice::error(error)));
                            dirty = true;
                        }
                    }
                }
                Command::SetAppVolume { key, percent } => {
                    let Some(app) = engine.find_app(&key) else {
                        emit(WorkerMessage::Notice(Notice::error(
                            "Application introuvable : elle a peut-être été fermée. La liste va s'actualiser.",
                        )));
                        dirty = true;
                        continue;
                    };
                    match engine.set_app_volume(&key, percent) {
                        Ok(applied) => {
                            engine.update_app_volume(&key, Some(applied), None);
                            changed = true;
                        }
                        Err(error) => {
                            emit(WorkerMessage::Notice(Notice::error(format!(
                                "{} : {error}",
                                app.info.name
                            ))));
                            dirty = true;
                        }
                    }
                }
                Command::SetAppMuted { key, muted } => {
                    let Some(app) = engine.find_app(&key) else {
                        emit(WorkerMessage::Notice(Notice::error(
                            "Application introuvable : elle a peut-être été fermée. La liste va s'actualiser.",
                        )));
                        dirty = true;
                        continue;
                    };
                    match engine.set_app_muted(&key, muted) {
                        Ok(applied) => {
                            engine.update_app_volume(&key, None, Some(applied));
                            changed = true;
                        }
                        Err(error) => {
                            emit(WorkerMessage::Notice(Notice::error(format!(
                                "{} : {error}",
                                app.info.name
                            ))));
                            dirty = true;
                        }
                    }
                }
                Command::SetDefaultDevice { flow, device_id } => {
                    let Some(device) = engine.state.devices.find(flow, &device_id).cloned() else {
                        emit(WorkerMessage::Notice(Notice::error(
                            "Appareil introuvable : il a peut-être été débranché. Actualisez la liste, puis réessayez.",
                        )));
                        dirty = true;
                        continue;
                    };
                    match &engine.setter {
                        None => emit(WorkerMessage::Notice(Notice::error(
                            "Le changement d'appareil par défaut n'est pas disponible sur ce système.",
                        ))),
                        Some(setter) => {
                            let outcome = restore::change_routes(|| {
                                let result = setter.set_default_endpoint(&device.id);
                                if result.is_ok() {
                                    restore::remember_default_change(flow, &device.id);
                                }
                                result
                            });
                            match outcome {
                                Some(Ok(())) => {
                                    let label = match flow {
                                        Flow::Output => "Sortie",
                                        Flow::Input => "Entrée",
                                    };
                                    emit(WorkerMessage::Notice(Notice::success(format!(
                                        "{label} par défaut de Windows : « {} ».",
                                        device.name
                                    ))));
                                }
                                Some(Err(hr)) => emit(WorkerMessage::Notice(Notice::error(format!(
                                    "Windows n'a pas pu changer l'appareil par défaut (code 0x{:08X}).",
                                    hr.0 as u32
                                )))),
                                // Fermeture en cours : ne rien appliquer de plus.
                                None => {}
                            }
                        }
                    }
                    dirty = true;
                }
                Command::SetAppRoute { key, flow, device } => {
                    let Some(app) = engine.find_app(&key) else {
                        emit(WorkerMessage::Notice(Notice::error(
                            "Application introuvable : elle a peut-être été fermée. La liste va s'actualiser.",
                        )));
                        dirty = true;
                        continue;
                    };
                    let target = engine.route_label(flow, device.as_deref());
                    let name = app.info.name.clone();
                    let has_session = match flow {
                        Flow::Output => !app.output_pids.is_empty(),
                        Flow::Input => !app.input_pids.is_empty(),
                    };
                    if !has_session {
                        // Application ouverte mais sans son dans ce flux :
                        // Windows refuse le routage sans session audio. Le
                        // choix est retenu et appliqué dès la lecture.
                        engine
                            .pending
                            .set(&app.info.key, flow, device.clone(), false);
                        emit(WorkerMessage::Notice(Notice::info(pending_route_text(
                            &name,
                            flow,
                            device.as_deref(),
                            &target,
                        ))));
                    } else {
                        match engine.apply_route(&app.pids_for(flow), flow, device.as_deref()) {
                            Ok(()) => {
                                engine.pending.clear(&app.info.key, flow);
                                emit(WorkerMessage::Notice(Notice::success(route_success_text(
                                    &name,
                                    flow,
                                    device.as_deref(),
                                    &target,
                                ))));
                            }
                            Err(error) => emit(WorkerMessage::Notice(Notice::error(format!(
                                "{name} : {error}"
                            )))),
                        }
                    }
                    dirty = true;
                }
                Command::SetProfileWants { profile, wants: new_wants } => {
                    applied.clear();
                    failures.clear();
                    // Un nouveau profil remplace les réglages en attente de
                    // l'ancien ; les choix manuels en attente restent.
                    engine.pending.clear_profile();
                    engine.refresh_state();
                    profile_name = profile;
                    wants = new_wants;
                    if let Some(list) = wants.as_ref() {
                        let mut configured = 0usize;
                        let mut pending = 0usize;
                        let mut pending_sound = 0usize;
                        let mut errors = 0usize;
                        let display_name = profile_name.clone().unwrap_or_default();
                        for want in list {
                            let Some(app) = engine.find_app(&want.key) else {
                                pending += 1;
                                continue;
                            };
                            match apply_want(&mut engine, &app, want) {
                                Ok(result) => {
                                    applied.insert(want.key.clone());
                                    configured += 1;
                                    pending_sound += result.pending;
                                }
                                Err(message) => {
                                    errors += 1;
                                    let full = format!(
                                        "Profil « {display_name} » — {} : {message}",
                                        app.info.name
                                    );
                                    failures.insert(
                                        want.key.clone(),
                                        FailureState {
                                            at: Instant::now(),
                                            message: full.clone(),
                                        },
                                    );
                                    emit(WorkerMessage::Notice(Notice::error(full)));
                                }
                            }
                        }
                        if errors == 0 {
                            let mut text = format!(
                                "Profil « {display_name} » appliqué : {configured} application(s) configurée(s)"
                            );
                            if pending_sound > 0 {
                                text.push_str(&format!(
                                    ", {pending_sound} réglage(s) en attente de lecture"
                                ));
                            }
                            if pending > 0 {
                                text.push_str(&format!(
                                    ", {pending} en attente de démarrage"
                                ));
                            }
                            text.push('.');
                            emit(WorkerMessage::Notice(Notice::success(text)));
                        } else {
                            emit(WorkerMessage::Notice(Notice::error(format!(
                                "Profil « {display_name} » appliqué partiellement : {errors} réglage(s) ont échoué."
                            ))));
                        }
                    }
                    dirty = true;
                }
            }
        }

        if Instant::now() < next_poll && !dirty {
            if changed {
                // Photo immédiate après un réglage de volume : l'horodatage
                // permet à l'interface de lever sa valeur en attente.
                engine.state.updated_at = Some(Instant::now());
                let snapshot = engine.state.clone();
                emit(WorkerMessage::Snapshot(snapshot.clone()));
                last_emitted = Some(snapshot);
            }
            continue;
        }

        engine.refresh_state();

        // Profil actif : router les applications qui viennent d'apparaître ou
        // réessayer celles qui avaient échoué.
        if let (Some(list), Some(display_name)) = (wants.as_ref(), profile_name.as_ref()) {
            let mut changed_any = false;
            for want in list {
                if applied.contains(&want.key) {
                    continue;
                }
                let Some(app) = engine.find_app(&want.key) else {
                    continue;
                };
                if let Some(failure) = failures.get(&want.key) {
                    if failure.at.elapsed() < RETRY_AFTER_FAILURE {
                        continue;
                    }
                }
                match apply_want(&mut engine, &app, want) {
                    Ok(result) => {
                        applied.insert(want.key.clone());
                        failures.remove(&want.key);
                        if let Some(change) = result.change {
                            changed_any = true;
                            emit(WorkerMessage::Notice(Notice::info(format!(
                                "Profil « {display_name} » : {} — {change}.",
                                app.info.name
                            ))));
                        }
                    }
                    Err(message) => {
                        let full = format!(
                            "Profil « {display_name} » — {} : {message}",
                            app.info.name
                        );
                        let is_new = failures
                            .get(&want.key)
                            .map(|f| f.message != full)
                            .unwrap_or(true);
                        failures.insert(
                            want.key.clone(),
                            FailureState {
                                at: Instant::now(),
                                message: full.clone(),
                            },
                        );
                        if is_new {
                            emit(WorkerMessage::Notice(Notice::error(full)));
                        }
                    }
                }
            }
            if changed_any {
                engine.refresh_state();
            }
        }

        // Réglages en attente : une application ouverte sans son reçoit son
        // routage dès qu'elle a une session active dans le flux concerné.
        let mut pending_applied = false;
        for key in engine.pending.keys() {
            let Some(app) = engine.find_app(&key) else {
                continue;
            };
            for flow in [Flow::Output, Flow::Input] {
                let Some(desired) = engine.pending.route(&key, flow) else {
                    continue;
                };
                let has_session = match flow {
                    Flow::Output => !app.output_pids.is_empty(),
                    Flow::Input => !app.input_pids.is_empty(),
                };
                if !has_session {
                    continue;
                }
                let from_profile = engine.pending.from_profile(&key, flow);
                let label = engine.route_label(flow, desired.as_deref());
                match engine.apply_route(&app.pids_for(flow), flow, desired.as_deref()) {
                    Ok(()) => {
                        engine.pending.clear(&key, flow);
                        emit(WorkerMessage::Notice(Notice::success(
                            route_success_text(
                                &app.info.name,
                                flow,
                                desired.as_deref(),
                                &label,
                            ),
                        )));
                        pending_applied = true;
                    }
                    Err(error) => {
                        engine.pending.clear(&key, flow);
                        // Un réglage de profil qui échoue repasse par le
                        // veilleur (nouvel essai dans 6 s) ; un choix manuel
                        // affiche l'erreur une fois.
                        let handled_by_profile = if from_profile {
                            if let Some(display_name) = profile_name.as_ref() {
                                let full = format!(
                                    "Profil « {display_name} » — {} : {error}",
                                    app.info.name
                                );
                                applied.remove(&key);
                                failures.insert(
                                    key.clone(),
                                    FailureState {
                                        at: Instant::now(),
                                        message: full.clone(),
                                    },
                                );
                                emit(WorkerMessage::Notice(Notice::error(full)));
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        if !handled_by_profile {
                            emit(WorkerMessage::Notice(Notice::error(format!(
                                "{} : {error}",
                                app.info.name
                            ))));
                        }
                        pending_applied = true;
                    }
                }
            }
        }
        if pending_applied {
            engine.refresh_state();
        }

        // N'envoyer une photo (et ne réveiller l'interface) que si l'état a
        // réellement changé : au repos, l'application reste silencieuse. Une
        // actualisation demandée ou un réglage refusé (`dirty`) envoie quand
        // même une photo horodatée, pour que l'interface lève ses valeurs en
        // attente même si le contenu n'a pas bougé.
        if dirty || last_emitted.as_ref() != Some(&engine.state) {
            engine.state.updated_at = Some(Instant::now());
            let snapshot = engine.state.clone();
            emit(WorkerMessage::Snapshot(snapshot.clone()));
            last_emitted = Some(snapshot);
        }
        next_poll = Instant::now() + POLL_INTERVAL;
    }
}

fn enumerate_devices(enumerator: &IMMDeviceEnumerator, flow: Flow) -> Vec<FoundDevice> {
    let mut devices = Vec::new();
    let Ok(collection) =
        (unsafe { enumerator.EnumAudioEndpoints(flow.data_flow(), DEVICE_STATE_ACTIVE) })
    else {
        return devices;
    };
    let count = unsafe { collection.GetCount().unwrap_or(0) };
    for index in 0..count {
        let Ok(device) = (unsafe { collection.Item(index) }) else {
            continue;
        };
        let Some(mut info) = device_info(&device) else {
            continue;
        };
        if flow == Flow::Output
            && let Some((volume, muted)) = read_device_volume(&device)
        {
            info.volume = Some(volume);
            info.muted = muted;
        }
        devices.push(FoundDevice { device, info });
    }
    devices
}

fn default_endpoint_id(enumerator: &IMMDeviceEnumerator, flow: Flow) -> Option<String> {
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(flow.data_flow(), eConsole) }.ok()?;
    device_id(&device)
}

fn device_id(device: &IMMDevice) -> Option<String> {
    let raw = unsafe { device.GetId().ok()? };
    let id = unsafe { win::take_pwstr(raw) };
    if id.is_empty() { None } else { Some(id) }
}

fn device_info(device: &IMMDevice) -> Option<DeviceInfo> {
    let id = device_id(device)?;
    let name = friendly_name(device).unwrap_or_else(|| "Périphérique audio".to_string());
    Some(DeviceInfo {
        id,
        name,
        volume: None,
        muted: false,
    })
}

/// Convertit un volume Windows (0.0 à 1.0) en pourcentage (0 à 100).
fn scalar_to_percent(scalar: f32) -> u8 {
    if !scalar.is_finite() {
        return 0;
    }
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Convertit un pourcentage (0 à 100) en volume Windows (0.0 à 1.0).
fn percent_to_scalar(percent: u8) -> f32 {
    percent.min(100) as f32 / 100.0
}

fn endpoint_volume(device: &IMMDevice) -> windows::core::Result<IAudioEndpointVolume> {
    unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
}

/// Lit le volume principal (en %) et l'état muet d'une sortie. Renvoie `None`
/// si l'appareil n'expose pas de contrôle de volume.
fn read_device_volume(device: &IMMDevice) -> Option<(u8, bool)> {
    let control = endpoint_volume(device).ok()?;
    let scalar = unsafe { control.GetMasterVolumeLevelScalar() }.ok()?;
    let muted = unsafe { control.GetMute() }
        .map(|value| value.as_bool())
        .unwrap_or(false);
    Some((scalar_to_percent(scalar), muted))
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let store: IPropertyStore = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(&win::PKEY_DEVICE_FRIENDLY_NAME).ok()?;
        let text = propvariant_string(&value);
        let _ = PropVariantClear(&mut value);
        text
    }
}

/// Extrait une chaîne d'un `PROPVARIANT` (`VT_LPWSTR` ou `VT_BSTR`).
///
/// # Safety
/// `value` doit être un `PROPVARIANT` initialisé et vivant.
unsafe fn propvariant_string(value: &PROPVARIANT) -> Option<String> {
    let inner = unsafe { &value.Anonymous.Anonymous };
    let text = if inner.vt == VT_LPWSTR {
        let ptr = unsafe { inner.Anonymous.pwszVal };
        if ptr.is_null() {
            None
        } else {
            unsafe { ptr.to_string().ok() }
        }
    } else if inner.vt == VT_BSTR {
        let bstr = unsafe { &*inner.Anonymous.bstrVal };
        Some(bstr.display().to_string())
    } else {
        None
    };
    text.map(|t| t.trim_matches('\0').trim().to_string())
        .filter(|t| !t.is_empty())
}

/// Message d'erreur lisible pour un `HRESULT` renvoyé par Windows lors d'un
/// changement de routage.
fn route_error_text(hr: windows::core::HRESULT, flow: Flow, has_device: bool) -> String {
    let code = hr.0 as u32;
    match code {
        0x8007_0005 => "Windows a refusé l'accès à cette application. Elle est peut-être protégée ou lancée par un autre utilisateur.".to_string(),
        0x8007_0057 => match flow {
            Flow::Output => "Windows ne peut pas router cette application tant qu'elle ne joue pas de son. Lancez une lecture, puis réessayez.".to_string(),
            Flow::Input => "Windows ne peut pas router cette application tant qu'elle n'utilise pas le micro. Lancez une capture, puis réessayez.".to_string(),
        },
        0x8007_0002 | 0x8007_0490 => format!(
            "{} introuvable : {} a peut-être été fermé ou débranché. Actualisez la liste, puis réessayez.",
            if has_device { "Appareil" } else { "Application" },
            if has_device {
                match flow {
                    Flow::Output => "l'appareil de sortie",
                    Flow::Input => "le micro",
                }
            } else {
                "l'application"
            }
        ),
        _ => format!("Windows n'a pas pu appliquer ce réglage (code 0x{code:08X})."),
    }
}

/// Message d'erreur lisible pour un `HRESULT` renvoyé par Windows lors d'un
/// réglage de volume.
fn volume_error_text(hr: windows::core::HRESULT) -> String {
    let code = hr.0 as u32;
    match code {
        0x8000_4002 => "Ce périphérique de sortie n'offre pas de réglage de volume.".to_string(),
        0x8007_0005 => "Windows a refusé l'accès au réglage de volume de cet appareil.".to_string(),
        0x8007_0002 | 0x8007_0490 => DEVICE_NOT_FOUND_TEXT.to_string(),
        _ => format!("Windows n'a pas pu régler le volume de cet appareil (code 0x{code:08X})."),
    }
}

/// Message d'erreur lisible pour un `HRESULT` renvoyé par Windows lors d'un
/// réglage de volume d'application.
fn app_volume_error_text(hr: windows::core::HRESULT) -> String {
    let code = hr.0 as u32;
    match code {
        0x8007_0005 => "Windows a refusé le réglage du volume de cette application.".to_string(),
        0x8007_0002 | 0x8007_0490 => {
            "Application introuvable : elle a peut-être été fermée. La liste va s'actualiser."
                .to_string()
        }
        _ => format!("Windows n'a pas pu régler le volume de cette application (code 0x{code:08X})."),
    }
}

/// Met une majuscule à la première lettre d'un nom de fichier sans description
/// (« vlc » → « Vlc »).
fn capitalize(stem: &str) -> String {
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => stem.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitalize_handles_empty_and_lowercase() {
        assert_eq!(capitalize("chrome"), "Chrome");
        assert_eq!(capitalize(""), "");
        assert_eq!(capitalize("VLC"), "VLC");
    }

    #[test]
    fn route_error_text_is_french_and_mentions_device() {
        let hr = windows::core::HRESULT(0x8007_0490u32 as i32);
        let text = route_error_text(hr, Flow::Input, true);
        assert!(text.contains("Appareil introuvable"));
        assert!(text.contains("micro"));
        let text = route_error_text(hr, Flow::Output, false);
        assert!(text.contains("Application introuvable"));
        let no_output = route_error_text(windows::core::HRESULT(0x8007_0057u32 as i32), Flow::Output, true);
        assert!(no_output.contains("joue pas de son"));
        let no_input = route_error_text(windows::core::HRESULT(0x8007_0057u32 as i32), Flow::Input, true);
        assert!(no_input.contains("micro"));
    }

    #[test]
    fn pending_routes_keep_manual_choices_and_clear_profile_ones() {
        let mut pending = PendingRoutes::default();
        pending.set("Discord.exe", Flow::Output, Some("iem".into()), true);
        pending.set("discord.exe", Flow::Input, None, false);
        pending.set("Brave.exe", Flow::Output, None, true);
        assert_eq!(
            pending.keys(),
            vec!["brave.exe".to_string(), "discord.exe".to_string()]
        );
        assert_eq!(
            pending.route("DISCORD.EXE", Flow::Output),
            Some(Some("iem".into()))
        );
        assert_eq!(pending.route("discord.exe", Flow::Input), Some(None));
        assert!(pending.from_profile("discord.exe", Flow::Output));
        assert!(!pending.from_profile("discord.exe", Flow::Input));
        assert_eq!(
            pending.list("discord.exe"),
            vec![
                (Flow::Output, Some("iem".to_string())),
                (Flow::Input, None)
            ]
        );
        pending.clear_profile();
        assert_eq!(pending.route("discord.exe", Flow::Output), None);
        assert_eq!(pending.route("brave.exe", Flow::Output), None);
        assert_eq!(pending.route("discord.exe", Flow::Input), Some(None));
        pending.clear("discord.exe", Flow::Input);
        assert!(pending.keys().is_empty());
    }

    #[test]
    fn route_texts_are_french_and_flow_specific() {
        let out = route_success_text("Discord", Flow::Output, Some("dev"), "Casque");
        assert!(out.contains("sortie réglée sur « Casque »"));
        let input = route_success_text("Discord", Flow::Input, Some("dev"), "Micro");
        assert!(input.contains("micro réglé sur « Micro »"));
        let default = route_success_text("Discord", Flow::Output, None, "");
        assert!(default.contains("sortie par défaut"));
        let pending = pending_route_text("Discord", Flow::Output, Some("dev"), "Casque");
        assert!(pending.contains("dès que l'application joue du son"));
        let pending_input = pending_route_text("Discord", Flow::Input, None, "");
        assert!(pending_input.contains("utilisera le micro"));
    }

    #[test]
    fn pids_for_falls_back_to_other_flow() {
        let info = Arc::new(AppInfo {
            key: "x.exe".into(),
            exe: "x.exe".into(),
            name: "X".into(),
            icon: None,
        });
        let app = AppAudio {
            info,
            output_pids: vec![10],
            input_pids: vec![],
            pids: vec![99],
            output_route: None,
            input_route: None,
            pending: vec![],
            volume: None,
            muted: false,
        };
        assert_eq!(app.pids_for(Flow::Output), vec![10]);
        assert_eq!(app.pids_for(Flow::Input), vec![10]);
    }

    #[test]
    fn pids_for_uses_window_pids_when_silent() {
        let info = Arc::new(AppInfo {
            key: "silencieuse.exe".into(),
            exe: "silencieuse.exe".into(),
            name: "Silencieuse".into(),
            icon: None,
        });
        let app = AppAudio {
            info,
            output_pids: vec![],
            input_pids: vec![],
            pids: vec![7, 8],
            output_route: None,
            input_route: None,
            pending: vec![],
            volume: None,
            muted: false,
        };
        assert_eq!(app.pids_for(Flow::Output), vec![7, 8]);
        assert_eq!(app.pids_for(Flow::Input), vec![7, 8]);
    }

    #[test]
    fn shown_route_prefers_pending_choice() {
        let info = Arc::new(AppInfo {
            key: "silencieuse.exe".into(),
            exe: "silencieuse.exe".into(),
            name: "Silencieuse".into(),
            icon: None,
        });
        let app = AppAudio {
            info,
            output_pids: vec![],
            input_pids: vec![],
            pids: vec![7],
            output_route: Some("windows-device".into()),
            input_route: None,
            pending: vec![(Flow::Output, Some("choisi".into())), (Flow::Input, None)],
            volume: None,
            muted: false,
        };
        assert_eq!(app.output_route.as_deref(), Some("windows-device"));
        assert_eq!(app.pending_for(Flow::Output), Some(Some("choisi")));
        assert_eq!(app.shown_route(Flow::Output), Some("choisi"));
        assert_eq!(app.pending_for(Flow::Input), Some(None));
        assert_eq!(app.shown_route(Flow::Input), None);
    }

    #[test]
    fn live_routes_lists_only_routed_apps_for_each_flow() {
        let info = |key: &str| {
            Arc::new(AppInfo {
                key: key.into(),
                exe: key.into(),
                name: key.into(),
                icon: None,
            })
        };
        let app = |key: &str,
                   output_route: Option<&str>,
                   input_route: Option<&str>,
                   output_pids: Vec<u32>,
                   input_pids: Vec<u32>| AppAudio {
            info: info(key),
            output_pids,
            input_pids,
            pids: vec![],
            pending: vec![],
            output_route: output_route.map(str::to_string),
            input_route: input_route.map(str::to_string),
            volume: None,
            muted: false,
        };
        let apps = vec![
            app("a.exe", None, None, vec![1], vec![2]),
            app("b.exe", Some("casque"), None, vec![3], vec![]),
            app("c.exe", None, Some("micro"), vec![4], vec![5]),
        ];
        assert_eq!(
            live_routes(&apps),
            vec![(Flow::Output, vec![3]), (Flow::Input, vec![5])]
        );
        assert!(live_routes(&[]).is_empty());
    }

    #[test]
    fn volume_conversions_are_bounded_and_rounded() {
        assert_eq!(scalar_to_percent(0.0), 0);
        assert_eq!(scalar_to_percent(1.0), 100);
        assert_eq!(scalar_to_percent(0.506), 51);
        assert_eq!(scalar_to_percent(0.504), 50);
        assert_eq!(scalar_to_percent(1.5), 100);
        assert_eq!(scalar_to_percent(-0.2), 0);
        assert_eq!(scalar_to_percent(f32::NAN), 0);
        assert_eq!(percent_to_scalar(0), 0.0);
        assert_eq!(percent_to_scalar(50), 0.5);
        assert_eq!(percent_to_scalar(150), 1.0);
    }

    #[test]
    fn app_volume_error_text_is_french() {
        let denied = app_volume_error_text(windows::core::HRESULT(0x8007_0005u32 as i32));
        assert!(denied.contains("refusé"));
        let gone = app_volume_error_text(windows::core::HRESULT(0x8007_0490u32 as i32));
        assert!(gone.contains("Application introuvable"));
        let other = app_volume_error_text(windows::core::HRESULT(0x8000_4005u32 as i32));
        assert!(other.contains("0x80004005"));
    }

    #[test]
    fn volume_error_text_is_french() {
        let missing_control = volume_error_text(windows::core::HRESULT(0x8000_4002u32 as i32));
        assert!(missing_control.contains("pas de réglage de volume"));
        let denied = volume_error_text(windows::core::HRESULT(0x8007_0005u32 as i32));
        assert!(denied.contains("refusé"));
        let gone = volume_error_text(windows::core::HRESULT(0x8007_0490u32 as i32));
        assert!(gone.contains("Appareil introuvable"));
        let other = volume_error_text(windows::core::HRESULT(0x8000_4005u32 as i32));
        assert!(other.contains("0x80004005"));
    }
}
