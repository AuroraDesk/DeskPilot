//! Настоящие значки Windows для рабочего стола DeskPilot: те же 48-пиксельные
//! иконки, что показывает сам рабочий стол и Проводник (Shell Image Factory с
//! запасным путём через SHGetFileInfo). Результат — PNG data URL, кэшируется.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn cache() -> &'static Mutex<HashMap<String, String>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_get(key: &str) -> Option<String> {
    cache().lock().ok().and_then(|m| m.get(key).cloned())
}

fn cache_put(key: String, value: String) {
    if let Ok(mut m) = cache().lock() {
        if m.len() >= 1500 {
            m.clear();
        }
        m.insert(key, value);
    }
}

/// Отдаёт data URL значков для переданных путей (ключ — исходный путь).
#[tauri::command]
pub async fn cmd_desk_icons(paths: Vec<String>) -> HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(move || compute_icons(paths))
        .await
        .unwrap_or_default()
}

fn compute_icons(paths: Vec<String>) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut todo: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw in paths.into_iter().take(400) {
        let p = raw.trim().to_string();
        if p.is_empty() || p.len() > 1000 {
            continue;
        }
        let key = p.to_lowercase();
        if !seen.insert(key.clone()) {
            continue;
        }
        if let Some(url) = cache_get(&key) {
            if !url.is_empty() {
                out.insert(p, url);
            }
            continue;
        }
        todo.push(p);
    }
    if todo.is_empty() {
        return out;
    }
    #[cfg(windows)]
    {
        let computed = imp::compute(&todo);
        for (path, url) in computed {
            cache_put(path.to_lowercase(), url.clone().unwrap_or_default());
            if let Some(u) = url {
                out.insert(path, u);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = todo;
    }
    out
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    use base64::Engine;
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};
    use windows::core::{Result as WinResult, HSTRING};
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, IBindCtx, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHFILEINFOW,
        SHGFI_FLAGS, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES, SIIGBF_BIGGERSIZEOK,
        SIIGBF_ICONONLY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    const ICON_SIZE: i32 = 48;

    struct ComGuard(bool);

    impl ComGuard {
        fn new() -> Self {
            let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            // S_OK и S_FALSE требуют парного CoUninitialize; RPC_E_CHANGED_MODE — нет.
            Self(hr.is_ok())
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    pub(super) fn compute(paths: &[String]) -> Vec<(String, Option<String>)> {
        let _com = ComGuard::new();
        paths
            .iter()
            .map(|p| (p.clone(), icon_data_url(p)))
            .collect()
    }

    fn icon_data_url(path: &str) -> Option<String> {
        let std_path = std::path::Path::new(path);
        let exists = std_path.exists();
        let is_dir = std_path.is_dir();
        unsafe {
            // 1) Shell Image Factory: 48px, тот же значок, что на рабочем столе.
            if let Ok(hbm) = factory_bitmap(path) {
                let png = hbitmap_to_png(hbm);
                let _ = DeleteObject(hbm.into());
                if png.is_some() {
                    return png;
                }
            }
            // 2) Запасной путь: SHGetFileInfo (32px large icon).
            let mut flags = SHGFI_ICON | SHGFI_LARGEICON;
            let mut attr = if is_dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
            if !exists {
                flags = flags | SHGFI_USEFILEATTRIBUTES;
                attr = FILE_ATTRIBUTE_NORMAL;
            }
            let _ = SHGFI_FLAGS(0);
            let mut sfi = SHFILEINFOW::default();
            let got = SHGetFileInfoW(
                &HSTRING::from(path),
                attr,
                Some(&mut sfi),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                flags,
            );
            if got != 0 && !sfi.hIcon.0.is_null() {
                let mut png = None;
                let mut ii = ICONINFO::default();
                if GetIconInfo(sfi.hIcon, &mut ii).is_ok() {
                    if !ii.hbmColor.0.is_null() {
                        png = hbitmap_to_png(ii.hbmColor);
                    }
                    let _ = DeleteObject(ii.hbmColor.into());
                    let _ = DeleteObject(ii.hbmMask.into());
                }
                let _ = DestroyIcon(sfi.hIcon);
                return png;
            }
            None
        }
    }

    unsafe fn factory_bitmap(path: &str) -> WinResult<HBITMAP> {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path), None::<&IBindCtx>)?;
        factory.GetImage(
            SIZE { cx: ICON_SIZE, cy: ICON_SIZE },
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
        )
    }

    unsafe fn hbitmap_to_png(hbm: HBITMAP) -> Option<String> {
        if hbm.0.is_null() {
            return None;
        }
        let mut bmp = BITMAP::default();
        let got = GetObjectW(
            hbm.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut c_void),
        );
        if got == 0 {
            return None;
        }
        let w = bmp.bmWidth;
        let h = bmp.bmHeight.abs();
        if w <= 0 || h <= 0 || w > 512 || h > 512 {
            return None;
        }
        let hdc = GetDC(None);
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = GetDIBits(
            hdc,
            hbm,
            0,
            h as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, hdc);
        if lines == 0 {
            return None;
        }
        // BGRA (Shell отдаёт premultiplied alpha) -> RGBA со «прямой» альфой.
        let has_alpha = bmp.bmBitsPixel == 32 && pixels.chunks_exact(4).any(|p| p[3] != 0);
        let mut rgba = vec![0u8; pixels.len()];
        for (i, p) in pixels.chunks_exact(4).enumerate() {
            let (b, g, r) = (p[0], p[1], p[2]);
            let (rr, gg, bb, aa) = if has_alpha {
                let a = p[3] as u32;
                if a == 0 {
                    (0, 0, 0, 0)
                } else {
                    let un = |c: u8| -> u8 { ((c as u32 * 255 + a / 2) / a).min(255) as u8 };
                    (un(r), un(g), un(b), a as u8)
                }
            } else if r == 0 && g == 0 && b == 0 {
                (0, 0, 0, 0)
            } else {
                (r, g, b, 255)
            };
            let o = i * 4;
            rgba[o] = rr;
            rgba[o + 1] = gg;
            rgba[o + 2] = bb;
            rgba[o + 3] = aa;
        }
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(&rgba, w as u32, h as u32, ExtendedColorType::Rgba8)
            .ok()?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
        Some(format!("data:image/png;base64,{b64}"))
    }
}
