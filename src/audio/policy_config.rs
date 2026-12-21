//! Accès COM direct aux interfaces **non documentées** de routage audio de Windows.
//!
//! Tout le code « non officiel » de l'application est isolé dans ce module.
//! Le reste de l'application n'utilise que les méthodes typées définies ici.
//!
//! # 1. Routage par application : `IAudioPolicyConfigFactory`
//!
//! Depuis Windows 10 1803, le mélangeur de volume de Windows permet de choisir
//! une sortie (ou une entrée) différente pour chaque application. Windows range
//! ce choix dans une politique audio persistante, par processus et par sens
//! (`eRender` = lecture, `eCapture` = enregistrement). L'interface qui expose
//! cette politique n'est pas documentée publiquement. Elle est implémentée par
//! la classe WinRT interne `Windows.Media.Internal.AudioPolicyConfig`, que l'on
//! obtient avec `RoGetActivationFactory` et l'un des deux IID connus :
//!
//! - `ab3d4648-e242-459f-b02f-541c70306324` : Windows 11 (build 22000 et plus),
//! - `2a59116d-6c4f-45e0-a74f-707e3fef9258` : Windows 10 19H1 à 21H2.
//!
//! Les deux interfaces ont la même disposition de table virtuelle (vérifiée
//! dans EarTrumpet et winappaudiorouter) :
//!
//! | index | méthode |
//! |------:|---------|
//! | 0..2  | `IUnknown` : `QueryInterface`, `AddRef`, `Release` |
//! | 3..5  | `IInspectable` : `GetIids`, `GetRuntimeClassName`, `GetTrustLevel` |
//! | 6..24 | 19 emplacements réservés (autres fonctions internes de la classe) |
//! | 25    | `SetPersistedDefaultAudioEndpoint(UINT pid, EDataFlow flux, ERole rôle, HSTRING id)` |
//! | 26    | `GetPersistedDefaultAudioEndpoint(UINT pid, EDataFlow flux, ERole rôle, HSTRING* id)` |
//! | 27    | `ClearAllPersistedApplicationDefaultEndpoints()` |
//!
//! Le choix d'un appareil se fait pour les trois rôles `eMultimedia`,
//! `eConsole` et `eCommunications` (comme le fait EarTrumpet) : Windows les
//! mémorise séparément et les applications utilisent l'un ou l'autre selon
//! leur usage (lecture, son système, appels). La lecture, elle, se fait sur
//! `eMultimedia`, le rôle le plus général. Pour revenir au choix par défaut de
//! Windows, on passe un `HSTRING` nul : cela efface uniquement le réglage du
//! processus, du flux et du rôle concernés.
//!
//! L'identifiant d'appareil attendu n'est pas l'identifiant WASAPI brut
//! (`{0.0.0.00000000}.{guid}`) mais un chemin de périphérique logiciel :
//!
//! - sortie : `\\?\SWD#MMDEVAPI#{id}#{e6327cad-dcec-4949-ae8a-991e976a79d2}`
//! - entrée : `\\?\SWD#MMDEVAPI#{id}#{2eef81be-33fa-4800-9670-1cd474972c3f}`
//!
//! `GetPersistedDefaultAudioEndpoint` renvoie ce même chemin ; on le déballe
//! avec [`unpack_device_id`]. Quand aucune politique n'existe pour le
//! processus, la méthode échoue avec `HRESULT` `0x80070490` (`ERROR_NOT_FOUND`)
//! ou renvoie une chaîne vide : l'application suit alors le périphérique par
//! défaut de Windows.
//!
//! # 2. Appareil par défaut de Windows : `IPolicyConfig`
//!
//! Choisir la sortie ou l'entrée par défaut de Windows passe par l'interface
//! `IPolicyConfig` (IID `f8679f50-850a-41cf-9c72-430f290290c8`), créée avec la
//! classe `CPolicyConfigClient` (CLSID `870af99c-171d-4f9e-af0d-e63df40c2bc9`).
//! L'interface est demandée explicitement par `QueryInterface` avec cet IID :
//! sur Windows 11, le pointeur `IUnknown` renvoyé par la création n'a pas la
//! table virtuelle d'`IPolicyConfig`.
//! Sa table virtuelle contient dix méthodes avant `SetDefaultEndpoint`
//! (index 13) : `GetMixFormat`, `GetDeviceFormat`, `ResetDeviceFormat`,
//! `SetDeviceFormat`, `GetProcessingPeriod`, `SetProcessingPeriod`,
//! `GetShareMode`, `SetShareMode`, `GetPropertyValue`, `SetPropertyValue`.
//! `SetDefaultEndpoint(PCWSTR id, ERole rôle)` est appelée pour les trois rôles
//! (`eConsole`, `eMultimedia`, `eCommunications`) afin que Windows et les
//! applications qui utilisent les rôles « communication » restent cohérents.
//!
//! Aucune de ces opérations ne demande de droits administrateur.

use core::ffi::c_void;
use std::ptr;

use windows::core::{GUID, HSTRING, HRESULT, IUnknown, Interface};
use windows::Win32::Media::Audio::{ERole, eCommunications, eConsole, eMultimedia};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

use super::Flow;

/// Nom de la classe WinRT interne qui expose la politique audio par application.
const POLICY_CONFIG_CLASS: &str = "Windows.Media.Internal.AudioPolicyConfig";

/// IID de `IAudioPolicyConfigFactory` sur Windows 11 (build 22000+).
const IID_POLICY_CONFIG_WIN11: GUID = GUID::from_u128(0xab3d4648_e242_459f_b02f_541c70306324);
/// IID de `IAudioPolicyConfigFactory` sur Windows 10 19H1 à 21H2.
const IID_POLICY_CONFIG_WIN10: GUID = GUID::from_u128(0x2a59116d_6c4f_45e0_a74f_707e3fef9258);

/// Premier build Windows 11 (21H2).
pub const WIN11_BUILD: u32 = 22000;

/// CLSID de `CPolicyConfigClient`, qui implémente `IPolicyConfig`.
const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
/// IID de `IPolicyConfig` (Windows 7 et plus), l'interface qui porte
/// `SetDefaultEndpoint`.
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

/// Index de `SetPersistedDefaultAudioEndpoint` dans la table virtuelle.
const VTBL_SET_PERSISTED: usize = 25;
/// Index de `GetPersistedDefaultAudioEndpoint` dans la table virtuelle.
const VTBL_GET_PERSISTED: usize = 26;
/// Index de `ClearAllPersistedApplicationDefaultEndpoints` dans la table virtuelle.
const VTBL_CLEAR_ALL_PERSISTED: usize = 27;
/// Index de `Release` (hérité de `IUnknown`).
const VTBL_RELEASE: usize = 2;
/// Index de `SetDefaultEndpoint` dans la table virtuelle d'`IPolicyConfig`.
const VTBL_SET_DEFAULT_ENDPOINT: usize = 13;

const DEVINTERFACE_AUDIO_RENDER: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
const DEVINTERFACE_AUDIO_CAPTURE: &str = "#{2eef81be-33fa-4800-9670-1cd474972c3f}";
const MMDEVAPI_TOKEN: &str = r"\\?\SWD#MMDEVAPI#";

type SetPersistedFn =
    unsafe extern "system" fn(*mut c_void, u32, i32, i32, *mut c_void) -> HRESULT;
type GetPersistedFn =
    unsafe extern "system" fn(*mut c_void, u32, i32, i32, *mut *mut c_void) -> HRESULT;
type ClearAllPersistedFn = unsafe extern "system" fn(*mut c_void) -> HRESULT;
type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
type QueryInterfaceFn =
    unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type SetDefaultEndpointFn =
    unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT;

/// Convertit un identifiant d'appareil WASAPI en chemin « SWD » attendu par
/// `SetPersistedDefaultAudioEndpoint`.
pub fn pack_device_id(flow: Flow, endpoint_id: &str) -> String {
    let suffix = match flow {
        Flow::Output => DEVINTERFACE_AUDIO_RENDER,
        Flow::Input => DEVINTERFACE_AUDIO_CAPTURE,
    };
    format!("{MMDEVAPI_TOKEN}{endpoint_id}{suffix}")
}

/// Fait l'opération inverse de [`pack_device_id`] : retire le préfixe
/// `\\?\SWD#MMDEVAPI#` et le suffixe `#{classe}` pour retrouver l'identifiant
/// WASAPI de l'appareil. Une chaîne qui n'a pas ce format est renvoyée telle
/// quelle (sans espaces autour).
pub fn unpack_device_id(packed: &str) -> String {
    let trimmed = packed.trim_matches('\0').trim();
    let mut id = trimmed;
    if id.len() >= MMDEVAPI_TOKEN.len()
        && id[..MMDEVAPI_TOKEN.len()].eq_ignore_ascii_case(MMDEVAPI_TOKEN)
    {
        id = &id[MMDEVAPI_TOKEN.len()..];
    }
    // Le chemin est suivi de `#{classe}` (parfois d'autres segments).
    // L'identifiant WASAPI, lui, ne contient jamais « #{ ».
    if let Some(pos) = id.find("#{") {
        id = &id[..pos];
    } else if id.len() >= DEVINTERFACE_AUDIO_RENDER.len()
        && id[id.len() - DEVINTERFACE_AUDIO_RENDER.len()..]
            .eq_ignore_ascii_case(DEVINTERFACE_AUDIO_RENDER)
    {
        id = &id[..id.len() - DEVINTERFACE_AUDIO_RENDER.len()];
    } else if id.len() >= DEVINTERFACE_AUDIO_CAPTURE.len()
        && id[id.len() - DEVINTERFACE_AUDIO_CAPTURE.len()..]
            .eq_ignore_ascii_case(DEVINTERFACE_AUDIO_CAPTURE)
    {
        id = &id[..id.len() - DEVINTERFACE_AUDIO_CAPTURE.len()];
    }
    id.trim().to_string()
}

/// Ouvre la fabrique WinRT `Windows.Media.Internal.AudioPolicyConfig` avec
/// l'IID fourni. Renvoie le pointeur brut de l'interface ou le `HRESULT`
/// d'échec.
unsafe fn ro_get_activation_factory(class_id: &HSTRING, iid: &GUID) -> Result<*mut c_void, HRESULT> {
    // Dans l'ABI WinRT, un HSTRING est un handle (pointeur) passé par valeur.
    // `HSTRING` étant transparent au-dessus d'un pointeur, copier ses octets
    // donne directement le handle attendu par la fonction.
    windows::core::link!("combase.dll" "system"
        fn RoGetActivationFactory(class_id: *mut c_void, iid: *const GUID, factory: *mut *mut c_void) -> HRESULT);

    let mut factory: *mut c_void = ptr::null_mut();
    let handle: *mut c_void = unsafe { core::mem::transmute_copy(class_id) };
    let hr = unsafe { RoGetActivationFactory(handle, iid, &mut factory) };
    if hr.is_ok() && !factory.is_null() {
        Ok(factory)
    } else {
        Err(hr)
    }
}

/// Lit le contenu d'un `HSTRING` WinRT et libère la chaîne.
///
/// `hstring` est un handle possédé : la méthode appelante ne doit plus
/// l'utiliser après cet appel.
unsafe fn take_hstring(hstring: *mut c_void) -> String {
    windows::core::link!("combase.dll" "system"
        fn WindowsGetStringRawBuffer(string: *mut c_void, length: *mut u32) -> *const u16);
    windows::core::link!("combase.dll" "system"
        fn WindowsDeleteString(string: *mut c_void) -> HRESULT);

    if hstring.is_null() {
        return String::new();
    }
    let mut len: u32 = 0;
    let raw = unsafe { WindowsGetStringRawBuffer(hstring, &mut len) };
    let text = if raw.is_null() {
        String::new()
    } else {
        let units = unsafe { core::slice::from_raw_parts(raw, len as usize) };
        String::from_utf16_lossy(units)
    };
    let _ = unsafe { WindowsDeleteString(hstring) };
    text
}

/// Politique audio par application (interface non documentée).
///
/// L'objet n'est pas `Send`/`Sync` : il doit rester sur le thread audio qui
/// l'a créé.
pub struct PolicyConfig {
    factory: *mut c_void,
}

impl PolicyConfig {
    /// Ouvre l'interface de politique audio. `build` est le numéro de build de
    /// Windows (voir `win::windows_build`) et sert à choisir l'IID.
    pub fn new(build: u32) -> Result<Self, HRESULT> {
        let class = HSTRING::from(POLICY_CONFIG_CLASS);
        let (first, second) = if build >= WIN11_BUILD {
            (&IID_POLICY_CONFIG_WIN11, &IID_POLICY_CONFIG_WIN10)
        } else {
            (&IID_POLICY_CONFIG_WIN10, &IID_POLICY_CONFIG_WIN11)
        };
        let factory = match unsafe { ro_get_activation_factory(&class, first) } {
            Ok(f) => f,
            Err(first_err) => match unsafe { ro_get_activation_factory(&class, second) } {
                Ok(f) => f,
                Err(_) => return Err(first_err),
            },
        };
        Ok(Self { factory })
    }

    /// Applique (ou efface) la sortie / l'entrée persistante d'un processus.
    ///
    /// - `flow` : `Flow::Output` (lecture) ou `Flow::Input` (enregistrement) ;
    /// - `endpoint_id` : identifiant WASAPI de l'appareil cible, ou `None`
    ///   pour revenir au choix par défaut de Windows.
    pub fn set_endpoint(
        &self,
        pid: u32,
        flow: Flow,
        endpoint_id: Option<&str>,
    ) -> Result<(), HRESULT> {
        let packed: Option<HSTRING> =
            endpoint_id.map(|id| HSTRING::from(pack_device_id(flow, id)));
        // Handle HSTRING ou NULL : un handle nul efface le réglage du
        // processus pour ce flux et ce rôle, sans toucher aux autres.
        let device: *mut c_void = match &packed {
            Some(s) => unsafe { core::mem::transmute_copy(s) },
            None => ptr::null_mut(),
        };

        // Windows mémorise un choix par rôle. On écrit les trois rôles :
        // multimédia et console (applications de bureau) et communication
        // (applications d'appel : VoIP, visioconférence).
        let mut first_error: Option<HRESULT> = None;
        for role in [eMultimedia, eConsole, eCommunications] {
            let hr = unsafe { self.call_set(pid, flow, role, device) };
            if hr.is_err() && first_error.is_none() {
                first_error = Some(hr);
            }
        }
        match first_error {
            Some(hr) => Err(hr),
            None => Ok(()),
        }
    }

    /// Lit l'appareil persistant d'un processus pour un flux. Renvoie `None`
    /// quand l'application suit le périphérique par défaut de Windows.
    pub fn get_endpoint(&self, pid: u32, flow: Flow) -> Option<String> {
        let mut raw: *mut c_void = ptr::null_mut();
        let hr = unsafe { self.call_get(pid, flow, eMultimedia, &mut raw) };
        if hr.is_err() || raw.is_null() {
            if !raw.is_null() {
                // Libère quand même la chaîne si elle a été allouée.
                let _ = unsafe { take_hstring(raw) };
            }
            return None;
        }
        let packed = unsafe { take_hstring(raw) };
        let id = unpack_device_id(&packed);
        if id.is_empty() { None } else { Some(id) }
    }

    /// Efface tous les routages persistants par application de Windows :
    /// chaque application suit de nouveau les appareils par défaut.
    pub fn clear_all_endpoints(&self) -> Result<(), HRESULT> {
        let vtable = unsafe { *(self.factory as *const *const *const c_void) };
        let func: ClearAllPersistedFn =
            unsafe { core::mem::transmute(*vtable.add(VTBL_CLEAR_ALL_PERSISTED)) };
        let hr = unsafe { func(self.factory) };
        if hr.is_ok() { Ok(()) } else { Err(hr) }
    }

    unsafe fn call_set(&self, pid: u32, flow: Flow, role: ERole, device: *mut c_void) -> HRESULT {
        let vtable = unsafe { *(self.factory as *const *const *const c_void) };
        let func: SetPersistedFn =
            unsafe { core::mem::transmute(*vtable.add(VTBL_SET_PERSISTED)) };
        unsafe { func(self.factory, pid, flow.data_flow().0, role.0, device) }
    }

    unsafe fn call_get(
        &self,
        pid: u32,
        flow: Flow,
        role: ERole,
        out: *mut *mut c_void,
    ) -> HRESULT {
        let vtable = unsafe { *(self.factory as *const *const *const c_void) };
        let func: GetPersistedFn =
            unsafe { core::mem::transmute(*vtable.add(VTBL_GET_PERSISTED)) };
        unsafe { func(self.factory, pid, flow.data_flow().0, role.0, out) }
    }
}

impl Drop for PolicyConfig {
    fn drop(&mut self) {
        if !self.factory.is_null() {
            unsafe {
                let vtable = *(self.factory as *const *const *const c_void);
                let release: ReleaseFn = core::mem::transmute(*vtable.add(VTBL_RELEASE));
                release(self.factory);
            }
        }
    }
}

/// Change l'appareil par défaut de Windows (`IPolicyConfig::SetDefaultEndpoint`).
///
/// L'objet COM est créé dans le thread courant et libéré à la destruction.
pub struct DefaultDeviceSetter {
    object: IUnknown,
}

impl DefaultDeviceSetter {
    /// Crée `CPolicyConfigClient` et demande l'interface `IPolicyConfig`.
    /// Échoue avec le `HRESULT` de `CoCreateInstance` ou de `QueryInterface`
    /// si la classe ou l'interface n'est pas disponible.
    pub fn new() -> Result<Self, HRESULT> {
        let object: IUnknown =
            unsafe { CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL) }
                .map_err(|e| e.code())?;
        // Le pointeur `IUnknown` renvoyé par `CoCreateInstance` n'expose pas
        // `IPolicyConfig` en première position sur Windows 11 : ses méthodes
        // ne sont pas celles attendues aux index ci-dessous (l'appel réussit
        // sans changer l'appareil par défaut). On demande donc explicitement
        // l'interface par son IID.
        let policy = query_interface(&object, &IID_POLICY_CONFIG)?;
        Ok(Self { object: policy })
    }

    /// Définit `endpoint_id` comme appareil par défaut pour les trois rôles.
    pub fn set_default_endpoint(&self, endpoint_id: &str) -> Result<(), HRESULT> {
        // Chaîne UTF-16 terminée par un zéro, comme l'attend `PCWSTR`.
        let mut wide: Vec<u16> = endpoint_id.encode_utf16().collect();
        wide.push(0);

        let raw = self.object.as_raw();
        let vtable = unsafe { *(raw as *const *const *const c_void) };
        let func: SetDefaultEndpointFn =
            unsafe { core::mem::transmute(*vtable.add(VTBL_SET_DEFAULT_ENDPOINT)) };

        for role in [eConsole, eMultimedia, eCommunications] {
            let hr = unsafe { func(raw, wide.as_ptr(), role.0) };
            if hr.is_err() {
                return Err(hr);
            }
        }
        Ok(())
    }
}

/// Demande une interface à un objet COM par son IID (`QueryInterface`).
fn query_interface(object: &IUnknown, iid: &GUID) -> Result<IUnknown, HRESULT> {
    let raw = object.as_raw();
    let vtable = unsafe { *(raw as *const *const *const c_void) };
    let func: QueryInterfaceFn = unsafe { core::mem::transmute(*vtable) };
    let mut out: *mut c_void = ptr::null_mut();
    let hr = unsafe { func(raw, iid, &mut out) };
    if hr.is_ok() && !out.is_null() {
        Ok(unsafe { IUnknown::from_raw(out) })
    } else {
        Err(hr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT_ID: &str = "{0.0.0.00000000}.{7c3d7b6e-1f7e-4a4d-9a2b-0e1c2d3e4f50}";
    const INPUT_ID: &str = "{0.0.1.00000000}.{11111111-2222-3333-4444-555555555555}";

    #[test]
    fn pack_output_has_expected_shape() {
        let packed = pack_device_id(Flow::Output, OUTPUT_ID);
        assert_eq!(
            packed,
            format!(
                r"\\?\SWD#MMDEVAPI#{OUTPUT_ID}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}"
            )
        );
    }

    #[test]
    fn pack_input_has_expected_shape() {
        let packed = pack_device_id(Flow::Input, INPUT_ID);
        assert!(packed.starts_with(r"\\?\SWD#MMDEVAPI#"));
        assert!(packed.ends_with("#{2eef81be-33fa-4800-9670-1cd474972c3f}"));
        assert!(packed.contains(INPUT_ID));
    }

    #[test]
    fn unpack_roundtrips_both_flows() {
        for (flow, id) in [(Flow::Output, OUTPUT_ID), (Flow::Input, INPUT_ID)] {
            let packed = pack_device_id(flow, id);
            assert_eq!(unpack_device_id(&packed), id);
        }
    }

    #[test]
    fn unpack_accepts_plain_ids_and_odd_case() {
        assert_eq!(unpack_device_id(OUTPUT_ID), OUTPUT_ID);
        let upper = pack_device_id(Flow::Output, OUTPUT_ID).to_uppercase();
        assert_eq!(unpack_device_id(&upper), OUTPUT_ID.to_uppercase());
    }

    #[test]
    fn unpack_accepts_trailing_data_after_class() {
        // Certaines versions renvoient un chemin complet terminé par un GUID
        // de propriété ; on ne garde que l'identifiant de l'endpoint.
        let packed = format!(
            r"\\?\SWD#MMDEVAPI#{OUTPUT_ID}#{{e6327cad-dcec-4949-ae8a-991e976a79d2}}#extra"
        );
        assert_eq!(unpack_device_id(&packed), OUTPUT_ID);
    }
}
