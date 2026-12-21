//! Couche audio : types partagés et fil de travail qui parle à Windows.
//!
//! L'interface graphique ne touche jamais directement à COM : elle envoie des
//! [`Command`] au fil de travail et lit des [`Snapshot`] et des [`Notice`].

pub mod engine;
pub mod policy_config;
pub mod restore;
pub mod win;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{EDataFlow, eCapture, eRender};

pub use crate::icon::IconRgba;

/// Intervalle entre deux photos de l'état audio.
pub const POLL_INTERVAL: Duration = Duration::from_millis(900);

/// Taille (en pixels) des icônes d'applications extraites des exécutables.
pub const APP_ICON_SIZE: u32 = 36;

/// Sens d'un flux audio : lecture (sortie) ou enregistrement (entrée).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flow {
    Output,
    Input,
}

impl Flow {
    pub fn data_flow(self) -> EDataFlow {
        match self {
            Flow::Output => eRender,
            Flow::Input => eCapture,
        }
    }

}

/// Un périphérique audio actif, tel que Windows le décrit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Identifiant WASAPI, par exemple `{0.0.0.00000000}.{guid}`.
    pub id: String,
    /// Nom lisible (« Casque (Realtek Audio) »…).
    pub name: String,
    /// Volume principal en pourcentage (0 à 100) pour une sortie. `None`
    /// pour une entrée ou si l'appareil n'offre pas de réglage de volume.
    pub volume: Option<u8>,
    /// Vrai si le son de la sortie est coupé (muet).
    pub muted: bool,
}

/// Sorties et entrées disponibles, avec les choix par défaut de Windows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    pub outputs: Vec<DeviceInfo>,
    pub inputs: Vec<DeviceInfo>,
    pub default_output: Option<String>,
    pub default_input: Option<String>,
}

impl Devices {
    pub fn list(&self, flow: Flow) -> &[DeviceInfo] {
        match flow {
            Flow::Output => &self.outputs,
            Flow::Input => &self.inputs,
        }
    }

    pub fn find(&self, flow: Flow, id: &str) -> Option<&DeviceInfo> {
        self.list(flow).iter().find(|d| d.id.eq_ignore_ascii_case(id))
    }

    pub fn default_id(&self, flow: Flow) -> Option<&str> {
        match flow {
            Flow::Output => self.default_output.as_deref(),
            Flow::Input => self.default_input.as_deref(),
        }
    }
}

/// Identité stable d'une application, mémorisée entre deux rafraîchissements.
#[derive(Clone, Debug, PartialEq)]
pub struct AppInfo {
    /// Clé de regroupement : nom de l'exécutable en minuscules (« chrome.exe »).
    pub key: String,
    /// Nom de l'exécutable (« chrome.exe »).
    pub exe: String,
    /// Nom lisible (« Google Chrome »).
    pub name: String,
    /// Icône extraite de l'exécutable.
    pub icon: Option<Arc<IconRgba>>,
}

/// Une application ouverte (fenêtre visible) ou qui joue / enregistre du son.
#[derive(Clone, Debug, PartialEq)]
pub struct AppAudio {
    pub info: Arc<AppInfo>,
    /// Processus ayant une session de lecture active.
    pub output_pids: Vec<u32>,
    /// Processus ayant une session d'enregistrement active.
    pub input_pids: Vec<u32>,
    /// Processus connus de l'application : fenêtres ouvertes et sessions audio.
    /// Sert à lire le routage mémorisé par Windows et à cibler ses processus.
    pub pids: Vec<u32>,
    /// Sortie mémorisée par Windows pour cette application (`None` = suit la
    /// sortie par défaut de Windows).
    pub output_route: Option<String>,
    /// Micro mémorisé par Windows pour cette application (`None` = suit
    /// l'entrée par défaut de Windows).
    pub input_route: Option<String>,
    /// Réglages choisis pour une application ouverte sans son dans le flux
    /// concerné : Windows refuse le routage tant qu'elle n'a pas de session
    /// audio. Ils s'appliquent dès qu'elle joue du son ou utilise le micro.
    pub pending: Vec<(Flow, Option<String>)>,
    /// Volume de lecture de l'application (0 à 100). `None` si l'application
    /// n'a pas de session de lecture réglable pour le moment.
    pub volume: Option<u8>,
    /// Vrai si le son de l'application est coupé (muet).
    pub muted: bool,
}

impl AppAudio {
    /// Processus à cibler pour changer le réglage d'un flux. Si l'application
    /// n'a pas de session dans ce flux, on cible quand même ses processus
    /// actifs : Windows associe la politique à l'application. Une application
    /// sans aucune session audio n'est pas routée directement (Windows refuse
    /// sans session) : son choix passe par `pending`.
    pub fn pids_for(&self, flow: Flow) -> Vec<u32> {
        let preferred = match flow {
            Flow::Output => &self.output_pids,
            Flow::Input => &self.input_pids,
        };
        if !preferred.is_empty() {
            preferred.clone()
        } else if !self.output_pids.is_empty() {
            self.output_pids.clone()
        } else if !self.input_pids.is_empty() {
            self.input_pids.clone()
        } else {
            self.pids.clone()
        }
    }

    pub fn route(&self, flow: Flow) -> Option<&str> {
        match flow {
            Flow::Output => self.output_route.as_deref(),
            Flow::Input => self.input_route.as_deref(),
        }
    }

    /// Réglage en attente pour ce flux : `Some(None)` = retour au choix par
    /// défaut, `Some(Some(id))` = appareil choisi, `None` = rien en attente.
    pub fn pending_for(&self, flow: Flow) -> Option<Option<&str>> {
        self.pending
            .iter()
            .find(|(f, _)| *f == flow)
            .map(|(_, device)| device.as_deref())
    }

    /// Choix à afficher dans les menus : le réglage en attente s'il existe,
    /// sinon le réglage mémorisé par Windows.
    pub fn shown_route(&self, flow: Flow) -> Option<&str> {
        match self.pending_for(flow) {
            Some(device) => device,
            None => self.route(flow),
        }
    }

    pub fn is_playing(&self) -> bool {
        !self.output_pids.is_empty()
    }

    pub fn is_recording(&self) -> bool {
        !self.input_pids.is_empty()
    }
}

/// État complet de l'audio à un instant donné.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub devices: Devices,
    pub apps: Vec<AppAudio>,
    /// Vrai si le routage par application est disponible (Windows 11).
    pub routing_supported: bool,
    /// Explication en français quand le routage n'est pas disponible.
    pub routing_error: Option<String>,
    /// Heure de la dernière actualisation.
    pub updated_at: Option<Instant>,
}

/// Deux photos sont égales quand leur contenu l'est, même si l'heure de
/// relevé diffère : le fil audio n'envoie et ne réveille l'interface que
/// lorsque quelque chose a réellement changé.
impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        self.devices == other.devices
            && self.apps == other.apps
            && self.routing_supported == other.routing_supported
            && self.routing_error == other.routing_error
    }
}

/// Gravité d'un message envoyé par le fil audio à l'interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Success,
    Error,
}

/// Message à afficher à l'utilisateur (toast).
#[derive(Clone, Debug)]
pub struct Notice {
    pub level: NoticeLevel,
    pub text: String,
}

impl Notice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Info,
            text: text.into(),
        }
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Success,
            text: text.into(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Error,
            text: text.into(),
        }
    }
}

/// Routage attendu pour une application dans un profil.
/// `None` signifie « suivre le choix par défaut de Windows ».
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteWant {
    pub key: String,
    pub output: Option<String>,
    pub input: Option<String>,
}

/// Commandes envoyées par l'interface au fil audio.
#[derive(Debug)]
pub enum Command {
    /// Relire immédiatement les appareils et les sessions.
    Refresh,
    /// Changer la sortie ou le micro d'une application.
    SetAppRoute {
        key: String,
        flow: Flow,
        device: Option<String>,
    },
    /// Changer la sortie ou l'entrée par défaut de Windows.
    SetDefaultDevice { flow: Flow, device_id: String },
    /// Régler le volume principal d'une sortie (0 à 100).
    SetDeviceVolume { device_id: String, percent: u8 },
    /// Couper (`true`) ou réactiver (`false`) le son d'une sortie.
    SetDeviceMuted { device_id: String, muted: bool },
    /// Régler le volume d'une application (0 à 100).
    SetAppVolume { key: String, percent: u8 },
    /// Couper (`true`) ou réactiver (`false`) le son d'une application.
    SetAppMuted { key: String, muted: bool },
    /// Activer un profil (le fil applique ses routages aux applications qui
    /// démarrent) ou le désactiver (`wants = None`).
    SetProfileWants {
        profile: Option<String>,
        wants: Option<Vec<RouteWant>>,
    },
}

/// Messages envoyés par le fil audio à l'interface.
#[derive(Debug)]
pub enum WorkerMessage {
    Snapshot(Snapshot),
    Notice(Notice),
}

/// Poignées de communication avec le fil audio.
pub struct Worker {
    pub tx: Sender<Command>,
    pub rx: Receiver<WorkerMessage>,
}

/// Démarre le fil audio. Les messages reçus réveillent l'interface via
/// `ctx.request_repaint()`.
pub fn spawn_worker(ctx: egui::Context) -> Worker {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (msg_tx, msg_rx) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("audio-worker".to_string())
        .spawn(move || {
            let emit = move |message: WorkerMessage| {
                let _ = msg_tx.send(message);
                ctx.request_repaint();
            };
            engine::run_worker(cmd_rx, emit);
        });
    Worker {
        tx: cmd_tx,
        rx: msg_rx,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(volume: Option<u8>) -> DeviceInfo {
        DeviceInfo {
            id: "{0.0.0.00000000}.{id}".to_string(),
            name: "Casque".to_string(),
            volume,
            muted: false,
        }
    }

    #[test]
    fn snapshot_equality_ignores_timestamp_and_detects_changes() {
        let mut first = Snapshot {
            devices: Devices {
                outputs: vec![output(Some(50))],
                inputs: Vec::new(),
                default_output: Some(output(Some(50)).id),
                default_input: None,
            },
            apps: Vec::new(),
            routing_supported: true,
            routing_error: None,
            updated_at: Some(Instant::now()),
        };
        let mut second = first.clone();
        second.updated_at = Some(Instant::now());
        assert_eq!(first, second);

        second.devices.outputs[0].volume = Some(60);
        assert_ne!(first, second);

        second.devices.outputs[0].volume = Some(50);
        second.routing_supported = false;
        assert_ne!(first, second);
        first.routing_error = Some("erreur".to_string());
        second.routing_supported = true;
        second.routing_error = first.routing_error.clone();
        assert_eq!(first, second);
    }
}
