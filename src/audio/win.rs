//! Petits utilitaires Win32 : chaînes UTF-16, processus, icônes, version de Windows.

use core::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM, PROPERTYKEY, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC, HGDIOBJ,
    SelectObject,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{
    SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DI_NORMAL, DestroyIcon, DrawIconEx, EnumWindows, GWL_EXSTYLE, GetClassNameW, GetIconInfo,
    GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowThreadProcessId, HICON,
    ICONINFO, IsWindowVisible, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, GUID, PCWSTR, PWSTR};

use super::IconRgba;

/// `PKEY_Device_FriendlyName` : nom lisible d'un périphérique audio
/// (« Casque (Realtek Audio) », « Micro (USB Audio) »…).
pub const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

/// Convertit une chaîne Rust en UTF-16 terminé par un zéro.
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Construit un `PCWSTR` à partir d'une chaîne large terminée par un zéro.
pub fn pcwstr(wide: &[u16]) -> PCWSTR {
    PCWSTR::from_raw(wide.as_ptr())
}

/// Copie une chaîne `PWSTR` allouée par Windows et libère la mémoire COM.
///
/// # Safety
/// `p` doit être soit nul, soit un pointeur valide alloué par `CoTaskMemAlloc`
/// (cas de `IMMDevice::GetId`).
pub unsafe fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let text = unsafe { p.to_string().unwrap_or_default() };
    unsafe { CoTaskMemFree(Some(p.0 as *const c_void)) };
    text
}

/// Numéro de build de Windows (par exemple 26200 pour Windows 11 25H2).
/// Renvoie `0` si la lecture du registre échoue.
pub fn windows_build() -> u32 {
    let subkey = to_wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let value = to_wide("CurrentBuildNumber");
    let mut buf = [0u16; 64];
    let mut size = (buf.len() * size_of::<u16>()) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            pcwstr(&subkey),
            pcwstr(&value),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    };
    if rc != ERROR_SUCCESS {
        return 0;
    }
    let units = (size as usize / size_of::<u16>()).min(buf.len());
    let text: String = String::from_utf16_lossy(&buf[..units])
        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_string();
    text.parse().unwrap_or(0)
}

/// Chemin complet de l'exécutable d'un processus, si Windows l'autorise.
pub fn process_image_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        let res = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR::from_raw(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        res.ok()?;
        buf.truncate(len as usize);
        if buf.is_empty() {
            return None;
        }
        Some(String::from_utf16_lossy(&buf))
    }
}

/// Description lisible d'un exécutable, lue dans ses ressources de version
/// (par exemple « Google Chrome » pour `chrome.exe`).
pub fn file_description(path: &str) -> Option<String> {
    let path_w = to_wide(path);
    let size = unsafe { GetFileVersionInfoSizeW(pcwstr(&path_w), None) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    unsafe { GetFileVersionInfoW(pcwstr(&path_w), None, size, data.as_mut_ptr() as *mut c_void) }
        .ok()?;

    let mut trans_ptr: *mut c_void = ptr::null_mut();
    let mut trans_len: u32 = 0;
    let translation_key = to_wide(r"\VarFileInfo\Translation");
    let found = unsafe {
        VerQueryValueW(
            data.as_ptr() as *const c_void,
            pcwstr(&translation_key),
            &mut trans_ptr,
            &mut trans_len,
        )
    };
    if !found.as_bool() || trans_ptr.is_null() || trans_len < 4 {
        return None;
    }
    let (lang, codepage) = unsafe {
        let words = trans_ptr as *const u16;
        (*words, *words.add(1))
    };
    let query = to_wide(&format!(
        r"\StringFileInfo\{lang:04x}{codepage:04x}\FileDescription"
    ));
    let mut value_ptr: *mut c_void = ptr::null_mut();
    let mut value_len: u32 = 0;
    let found = unsafe {
        VerQueryValueW(
            data.as_ptr() as *const c_void,
            pcwstr(&query),
            &mut value_ptr,
            &mut value_len,
        )
    };
    if !found.as_bool() || value_ptr.is_null() || value_len == 0 {
        return None;
    }
    let units = unsafe { std::slice::from_raw_parts(value_ptr as *const u16, value_len as usize) };
    let text = String::from_utf16_lossy(units);
    let text = text.trim_matches('\0').trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// Extrait l'icône d'un exécutable en pixels RGBA (alpha non prémultiplié).
pub fn extract_icon_rgba(path: &str, target_size: u32) -> Option<IconRgba> {
    let path_w = to_wide(path);
    let mut info = SHFILEINFOW::default();
    let ok = unsafe {
        SHGetFileInfoW(
            pcwstr(&path_w),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ok == 0 || info.hIcon.is_invalid() {
        return None;
    }
    let icon = info.hIcon;
    let raw = unsafe { icon_to_rgba(icon) };
    let _ = unsafe { DestroyIcon(icon) };

    let (width, height, pixels) = raw?;
    let pixels = if width == target_size && height == target_size {
        pixels
    } else {
        resize_rgba(&pixels, width, height, target_size, target_size)
    };
    Some(IconRgba {
        width: target_size,
        height: target_size,
        pixels,
    })
}

/// Redimensionne une image RGBA par interpolation bilinéaire (alpha prémultiplié
/// pendant le calcul pour éviter les halos sombres sur les bords).
fn resize_rgba(pixels: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    let (sw, sh) = (src_w.max(1) as f32, src_h.max(1) as f32);
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];
    let sample = |x: i32, y: i32| -> [f32; 4] {
        let xi = x.clamp(0, src_w as i32 - 1) as usize;
        let yi = y.clamp(0, src_h as i32 - 1) as usize;
        let idx = (yi * src_w as usize + xi) * 4;
        let a = pixels[idx + 3] as f32 / 255.0;
        [
            pixels[idx] as f32 * a,
            pixels[idx + 1] as f32 * a,
            pixels[idx + 2] as f32 * a,
            pixels[idx + 3] as f32,
        ]
    };
    for dy in 0..dst_h {
        for dx in 0..dst_w {
            let fx = (dx as f32 + 0.5) * sw / dst_w as f32 - 0.5;
            let fy = (dy as f32 + 0.5) * sh / dst_h as f32 - 0.5;
            let x0 = fx.floor() as i32;
            let y0 = fy.floor() as i32;
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
            let ty = (fy - y0 as f32).clamp(0.0, 1.0);
            let p00 = sample(x0, y0);
            let p10 = sample(x0 + 1, y0);
            let p01 = sample(x0, y0 + 1);
            let p11 = sample(x0 + 1, y0 + 1);
            let mut acc = [0.0f32; 4];
            for c in 0..4 {
                let top = p00[c] + (p10[c] - p00[c]) * tx;
                let bottom = p01[c] + (p11[c] - p01[c]) * tx;
                acc[c] = top + (bottom - top) * ty;
            }
            let idx = ((dy as usize) * (dst_w as usize) + dx as usize) * 4;
            let alpha = acc[3];
            if alpha > 0.0 {
                // acc[0..3] sont prémultipliés : on divise par l'alpha (0..255)
                // puis on remet les canaux dans l'échelle 0..255.
                out[idx] = (acc[0] / alpha * 255.0).clamp(0.0, 255.0).round() as u8;
                out[idx + 1] = (acc[1] / alpha * 255.0).clamp(0.0, 255.0).round() as u8;
                out[idx + 2] = (acc[2] / alpha * 255.0).clamp(0.0, 255.0).round() as u8;
                out[idx + 3] = alpha.clamp(0.0, 255.0).round() as u8;
            }
        }
    }
    out
}

/// Convertit un `HICON` en RGBA. Pour les icônes récentes (32 bits avec canal
/// alpha), les pixels du bitmap couleur sont lus directement pour conserver un
/// alpha non prémultiplié. Pour les icônes anciennes sans canal alpha, l'icône
/// est dessinée dans un bitmap 32 bits et la transparence vient de la luminance.
unsafe fn icon_to_rgba(icon: HICON) -> Option<(u32, u32, Vec<u8>)> {
    let mut ii = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut ii) }.ok()?;

    let result = unsafe {
        // 1. Cas normal : bitmap couleur 32 bits avec canal alpha.
        //    Lecture directe pour garder un alpha non prémultiplié.
        let mut direct = None;
        if let Some((width, height)) = bitmap_size(ii.hbmColor) {
            if width > 0 && height > 0 && width <= 512 && height <= 512 {
                if let Some(rgba) = read_bitmap_rgba(ii.hbmColor, width, height) {
                    if rgba.chunks_exact(4).any(|px| px[3] != 0) {
                        direct = Some((width, height, rgba));
                    }
                }
            }
        }
        direct.or_else(|| {
            // 2. Icône ancienne sans canal alpha (ou bitmap monochrome) : on
            //    la dessine dans un bitmap 32 bits, la transparence vient de
            //    la luminance.
            let (width, height) = match bitmap_size(ii.hbmColor) {
                Some((w, h)) => (w, h),
                None => {
                    let (w, mask_h) = bitmap_size(ii.hbmMask)?;
                    (w, (mask_h / 2).max(1))
                }
            };
            let pixels = draw_hicon_rgba(icon, width, height)?;
            Some((width, height, pixels))
        })
    };

    if !ii.hbmColor.is_invalid() {
        let _ = unsafe { DeleteObject(HGDIOBJ(ii.hbmColor.0)) };
    }
    if !ii.hbmMask.is_invalid() {
        let _ = unsafe { DeleteObject(HGDIOBJ(ii.hbmMask.0)) };
    }
    result
}

unsafe fn bitmap_size(hbm: HBITMAP) -> Option<(u32, u32)> {
    if hbm.is_invalid() {
        return None;
    }
    let mut bmp = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            HGDIOBJ(hbm.0),
            size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut BITMAP as *mut c_void),
        )
    };
    if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
        return None;
    }
    Some((bmp.bmWidth as u32, bmp.bmHeight as u32))
}

/// Lit un bitmap GDI en BGRA 32 bits (de haut en bas), puis convertit en RGBA.
/// L'alpha est celui du bitmap (souvent 0 pour les bitmaps GDI classiques).
unsafe fn read_bitmap_rgba(hbm: HBITMAP, width: u32, height: u32) -> Option<Vec<u8>> {
    let dc: HDC = unsafe { CreateCompatibleDC(None) };
    if dc.is_invalid() {
        return None;
    }
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width as i32,
        biHeight: -(height as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
    let lines = unsafe {
        GetDIBits(
            dc,
            hbm,
            0,
            height,
            Some(bgra.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        )
    };
    let _ = unsafe { DeleteDC(dc) };
    if lines == 0 {
        return None;
    }
    let mut rgba = bgra;
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(rgba)
}

/// Dessine un `HICON` dans un bitmap 32 bits et renvoie les pixels RGBA.
/// La transparence est déduite de la luminance (les pixels noirs non dessinés
/// restent transparents).
unsafe fn draw_hicon_rgba(icon: HICON, width: u32, height: u32) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width > 512 || height > 512 {
        return None;
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let dib = match CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(d) => d,
            Err(_) => {
                let _ = DeleteDC(dc);
                return None;
            }
        };
        let old = SelectObject(dc, HGDIOBJ(dib.0));
        let drawn = DrawIconEx(dc, 0, 0, icon, width as i32, height as i32, 0, None, DI_NORMAL);
        let _ = SelectObject(dc, old);
        let pixels = if drawn.is_ok() && !bits.is_null() {
            let count = (width as usize) * (height as usize) * 4;
            let raw = std::slice::from_raw_parts(bits as *const u8, count);
            let mut rgba = vec![0u8; count];
            for (dst, src) in rgba.chunks_exact_mut(4).zip(raw.chunks_exact(4)) {
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = if (src[0] | src[1] | src[2]) != 0 { 255 } else { 0 };
            }
            Some(rgba)
        } else {
            None
        };
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(dc);
        pixels
    }
}

/// Classes de fenêtres système à ignorer : bureau, barre des tâches, menus de
/// Windows et cadres des applications du Store (hébergés par
/// ApplicationFrameHost.exe, pas par l'application elle-même).
const SHELL_WINDOW_CLASSES: [&str; 6] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "ApplicationFrameWindow",
];

fn is_shell_window_class(class_name: &str) -> bool {
    SHELL_WINDOW_CLASSES
        .iter()
        .any(|class| class_name.eq_ignore_ascii_case(class))
}

/// Processus des applications ouvertes : une entrée par fenêtre principale
/// visible et titrée. Le focus n'intervient pas : une application ouverte en
/// arrière-plan est listée comme celle au premier plan.
pub fn open_app_process_ids() -> Vec<u32> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pids = unsafe { &mut *(lparam.0 as *mut Vec<u32>) };
        if let Some(pid) = unsafe { main_window_pid(hwnd) } {
            pids.push(pid);
        }
        BOOL(1)
    }

    let mut pids: Vec<u32> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(collect),
            LPARAM((&mut pids as *mut Vec<u32>) as isize),
        );
    }
    pids
}

/// Processus propriétaire d'une fenêtre principale, ou `None` si la fenêtre
/// n'en est pas une (masquée, sans titre, outil, cloaked, système).
unsafe fn main_window_pid(hwnd: HWND) -> Option<u32> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) <= 0 {
            return None;
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0 {
            return None;
        }
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class);
        if len > 0 {
            let class_name = String::from_utf16_lossy(&class[..len as usize]);
            if is_shell_window_class(&class_name) {
                return None;
            }
        }
        // Fenêtre « cloaked » : gardée visible par Windows mais non affichée
        // (application du Store en veille, autre bureau virtuel, etc.).
        let mut cloaked: u32 = 0;
        let cloaked_ok = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        )
        .is_ok();
        if cloaked_ok && cloaked != 0 {
            return None;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect).is_ok() && (rect.right <= rect.left || rect.bottom <= rect.top)
        {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == 4 || pid == std::process::id() {
            return None;
        }
        Some(pid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_window_classes_are_ignored() {
        assert!(is_shell_window_class("Progman"));
        assert!(is_shell_window_class("workerw"));
        assert!(is_shell_window_class("Shell_TrayWnd"));
        assert!(is_shell_window_class("ApplicationFrameWindow"));
        assert!(!is_shell_window_class("Chrome_WidgetWin_1"));
        assert!(!is_shell_window_class("Notepad"));
        assert!(!is_shell_window_class(""));
    }
}
