//! Скриншоты рабочего стола DeskPilot: весь экран, активное окно, выделенная
//! область (оверлей region.html) и скролл-снимок активного окна со склейкой кадров.

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::data::AppState;

static REGION_VX: AtomicI32 = AtomicI32::new(0);
static REGION_VY: AtomicI32 = AtomicI32::new(0);

#[cfg(windows)]
mod win {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetForegroundWindow() -> isize;
        pub fn GetWindow(hwnd: isize, cmd: u32) -> isize;
        pub fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        pub fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        pub fn IsWindowVisible(hwnd: isize) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        pub fn GetSystemMetrics(index: i32) -> i32;
        pub fn GetCursorPos(pt: *mut Point) -> i32;
        pub fn SetCursorPos(x: i32, y: i32) -> i32;
        pub fn SetForegroundWindow(hwnd: isize) -> i32;
        pub fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
    }
}

#[cfg(windows)]
fn virtual_screen() -> (i32, i32, i32, i32) {
    unsafe {
        let vx = win::GetSystemMetrics(76);
        let vy = win::GetSystemMetrics(77);
        let mut vw = win::GetSystemMetrics(78);
        let mut vh = win::GetSystemMetrics(79);
        if vw <= 0 || vh <= 0 {
            vw = win::GetSystemMetrics(0);
            vh = win::GetSystemMetrics(1);
        }
        (vx, vy, vw, vh)
    }
}

#[cfg(not(windows))]
fn virtual_screen() -> (i32, i32, i32, i32) {
    (0, 0, 1920, 1080)
}

/// Снимок прямоугольной области экрана (BGRA, top-down, 4 байта на пиксель).
#[cfg(windows)]
fn capture_bgra(x: i32, y: i32, w: i32, h: i32) -> Result<Vec<u8>, String> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
        SRCCOPY,
    };
    if w <= 0 || h <= 0 || w > 20000 || h > 20000 {
        return Err("Некорректный размер области снимка".into());
    }
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem_dc, bmp.into());
        let _ = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), x, y, SRCCOPY);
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
        let mut pixels: Vec<u8> = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = GetDIBits(
            mem_dc,
            bmp,
            0,
            h as u32,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );
        SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        if lines == 0 {
            return Err("Не удалось получить пиксели экрана".into());
        }
        Ok(pixels)
    }
}

#[cfg(not(windows))]
fn capture_bgra(_x: i32, _y: i32, _w: i32, _h: i32) -> Result<Vec<u8>, String> {
    Err("Скриншоты поддерживаются только в Windows".into())
}

/// Запись BMP (32 бита, top-down) из BGRA-пикселей.
fn write_bmp(path: &std::path::Path, w: i32, h: i32, pixels: &[u8]) -> Result<(), String> {
    let file_size = 54 + pixels.len();
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&(-h).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(pixels);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, out).map_err(|e| format!("Не удалось сохранить снимок: {e}"))
}

fn shots_dir() -> std::path::PathBuf {
    let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    std::path::Path::new(&profile).join("Pictures").join("DeskPilot")
}

fn save_shot(
    state: &AppState,
    kind: &str,
    copy: bool,
    w: i32,
    h: i32,
    pixels: &[u8],
) -> Result<String, String> {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = shots_dir().join(format!("shot_{kind}_{ms}.bmp"));
    write_bmp(&path, w, h, pixels)?;
    if copy {
        crate::shell::clipboard::copy_screenshot(state, &path);
    }
    Ok(path.to_string_lossy().to_string())
}

fn emit_shot<R: Runtime>(app: &AppHandle<R>, ok: bool, path: &str, message: &str) {
    let _ = app.emit("shot-result", json!({ "ok": ok, "path": path, "message": message }));
}

/// Активное окно другого процесса (или следующее под ним в z-порядке):
/// (hwnd, x, y, w, h).
#[cfg(windows)]
fn target_window_rect() -> Option<(isize, i32, i32, i32, i32)> {
    unsafe {
        let mut h = win::GetForegroundWindow();
        for _ in 0..48 {
            if h == 0 {
                break;
            }
            if win::IsWindowVisible(h) != 0 {
                let mut pid = 0u32;
                win::GetWindowThreadProcessId(h, &mut pid);
                if pid != std::process::id() {
                    let ex = win::GetWindowLongPtrW(h, -20) as u32;
                    if (ex & 0x00000080) == 0 {
                        let mut r = win::Rect::default();
                        if win::GetWindowRect(h, &mut r) != 0 {
                            let w = r.right - r.left;
                            let hh = r.bottom - r.top;
                            if w >= 120 && hh >= 80 {
                                return Some((h, r.left, r.top, w, hh));
                            }
                        }
                    }
                }
            }
            h = win::GetWindow(h, 2); // GW_HWNDNEXT
        }
    }
    None
}

#[cfg(not(windows))]
fn target_window_rect() -> Option<(isize, i32, i32, i32, i32)> {
    None
}

fn clamped_rect(x: i32, y: i32, w: i32, h: i32) -> Result<(i32, i32, i32, i32), String> {
    let (vx, vy, vw, vh) = virtual_screen();
    let x0 = x.max(vx);
    let y0 = y.max(vy);
    let x1 = (x + w).min(vx + vw);
    let y1 = (y + h).min(vy + vh);
    let w = x1 - x0;
    let h = y1 - y0;
    if w < 5 || h < 5 {
        return Err("Область снимка пуста".into());
    }
    Ok((x0, y0, w, h))
}

#[tauri::command]
pub fn cmd_shot_full(app: AppHandle, state: State<'_, Arc<AppState>>, copy: Option<bool>) -> Result<String, String> {
    let (vx, vy, vw, vh) = virtual_screen();
    let px = capture_bgra(vx, vy, vw, vh)?;
    let path = save_shot(state.inner(), "full", copy.unwrap_or(true), vw, vh, &px)?;
    emit_shot(&app, true, &path, "Снимок всего экрана сохранён");
    Ok(path)
}

#[tauri::command]
pub fn cmd_shot_window(app: AppHandle, state: State<'_, Arc<AppState>>, copy: Option<bool>) -> Result<String, String> {
    let (x, y, w, h) = match target_window_rect() {
        Some(t) => clamped_rect(t.1, t.2, t.3, t.4).unwrap_or(virtual_screen()),
        None => virtual_screen(),
    };
    let px = capture_bgra(x, y, w, h)?;
    let path = save_shot(state.inner(), "window", copy.unwrap_or(true), w, h, &px)?;
    emit_shot(&app, true, &path, "Снимок активного окна сохранён");
    Ok(path)
}

#[tauri::command]
pub fn cmd_region_info() -> Value {
    json!({ "vx": REGION_VX.load(Ordering::Relaxed), "vy": REGION_VY.load(Ordering::Relaxed) })
}

/// Открывает прозрачное окно выделения области поверх всех окон.
#[tauri::command]
pub async fn cmd_shot_region_start(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("region") {
        let _ = w.close();
    }
    let (vx, vy, vw, vh) = virtual_screen();
    REGION_VX.store(vx, Ordering::Relaxed);
    REGION_VY.store(vy, Ordering::Relaxed);
    let w = tauri::WebviewWindowBuilder::new(&app, "region", tauri::WebviewUrl::App("region.html".into()))
        .title("DeskPilot — выделение области")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()
        .map_err(|e| format!("Не удалось открыть окно выделения: {e}"))?;
    let _ = w.set_position(tauri::PhysicalPosition::new(vx, vy));
    let _ = w.set_size(tauri::PhysicalSize::new(vw.max(200) as u32, vh.max(200) as u32));
    let _ = w.show();
    let _ = w.set_focus();
    Ok(())
}

#[tauri::command]
pub fn cmd_region_cancel(app: AppHandle) {
    if let Some(w) = app.get_webview_window("region") {
        let _ = w.close();
    }
}

#[tauri::command]
pub fn cmd_shot_region_finish(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    copy: Option<bool>,
) -> Result<String, String> {
    let (gx, gy, gw, gh) = match clamped_rect(x, y, w, h) {
        Ok(r) => r,
        Err(e) => {
            if let Some(win) = app.get_webview_window("region") {
                let _ = win.close();
            }
            return Err(e);
        }
    };
    let px = capture_bgra(gx, gy, gw, gh)?;
    let path = save_shot(state.inner(), "region", copy.unwrap_or(true), gw, gh, &px)?;
    if let Some(win) = app.get_webview_window("region") {
        let _ = win.close();
    }
    emit_shot(&app, true, &path, "Снимок области сохранён");
    Ok(path)
}

// ===========================================================================
// Скролл-снимок активного окна
// ===========================================================================

/// Хэши строк кадра. Сравниваем только прокручиваемую часть строки: без
/// левой статичной панели (первые 45% ширины) и правой полосы прокрутки
/// (последние 20 px), чтобы статичные панели окна не ломали поиск сдвига.
fn row_hashes(pixels: &[u8], w: i32, h: usize) -> Vec<u64> {
    let wi = w.max(0) as usize;
    let row_bytes = wi * 4;
    let x_from = ((wi * 45) / 100).min(wi);
    let x_to = wi.saturating_sub(20).max(x_from + 4).min(wi);
    let mut out = Vec::with_capacity(h);
    for r in 0..h {
        let row = &pixels[r * row_bytes + x_from * 4..r * row_bytes + x_to * 4];
        let mut hash: u64 = 0xcbf29ce484222325;
        for chunk in row.chunks(16) {
            for b in chunk {
                hash ^= *b as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        out.push(hash);
    }
    out
}

/// Прокручивает окно вниз колёсиком мыши и склеивает кадры по сдвигу содержимого.
/// Учитывает статичные полосы окна (заголовок, адресная строка, статусная строка):
/// после прокрутки cur[i] совпадает с prev[i + delta], поэтому ищем delta по
/// максимальной доле совпавших строк, а не по перекрытию «хвост-начало».
#[cfg(windows)]
fn scroll_capture(hwnd: isize, rect: (i32, i32, i32, i32)) -> Result<(Vec<u8>, i32, i32), String> {
    let (x0, y0, w, h) = clamped_rect(rect.0, rect.1, rect.2, rect.3)?;
    if h < 80 || w < 80 {
        return Err("Окно слишком маленькое для скролл-снимка".into());
    }
    let mut old_cursor = win::Point::default();
    unsafe {
        win::GetCursorPos(&mut old_cursor);
        // Активируем целевое окно: колесо мыши получает окно с фокусом.
        win::SetForegroundWindow(hwnd);
    }
    std::thread::sleep(Duration::from_millis(300));
    unsafe {
        win::SetCursorPos(x0 + w / 2, y0 + h / 2);
    }
    std::thread::sleep(Duration::from_millis(150));
    let result = (|| -> Result<(Vec<u8>, i32, i32), String> {
        let first = capture_bgra(x0, y0, w, h)?;
        let hu = h as usize;
        let mut stitched: Vec<u8> = first.clone();
        let mut prev = first;
        let mut prev_rows = row_hashes(&prev, w, hu);
        let mut total_h = h;
        let row_bytes = w as usize * 4;
        let max_h = 16_000i32;
        let mut stagnant = 0u32;
        for _ in 0..45 {
            if total_h >= max_h {
                break;
            }
            unsafe {
                win::mouse_event(0x0800, 0, 0, (-360i32) as u32, 0); // 3 щелчка колеса вниз
            }
            std::thread::sleep(Duration::from_millis(450));
            let cur = capture_bgra(x0, y0, w, h)?;
            let cur_rows = row_hashes(&cur, w, hu);
            // Статичные полосы окна (заголовок, адресная строка, статусная строка):
            // общий префикс и суффикс одинаковых строк двух кадров.
            let mut top = 0usize;
            while top < hu && cur_rows[top] == prev_rows[top] {
                top += 1;
            }
            let mut bottom = 0usize;
            while bottom < hu - top && cur_rows[hu - 1 - bottom] == prev_rows[hu - 1 - bottom] {
                bottom += 1;
            }
            let band = hu - top - bottom;
            // Сдвиг содержимого вверх на delta строк: cur[top+i] == prev[top+i+delta].
            let mut best_delta = 0usize;
            let mut best_ratio = 0.0f64;
            if band > 48 {
                for delta in 6..=(band - 24) {
                    let compared = band - delta;
                    if compared < 24 {
                        continue;
                    }
                    let mut matches = 0usize;
                    for i in 0..compared {
                        if cur_rows[top + i] == prev_rows[top + i + delta] {
                            matches += 1;
                        }
                    }
                    let ratio = matches as f64 / compared as f64;
                    if ratio > best_ratio {
                        best_ratio = ratio;
                        best_delta = delta;
                    }
                }
            }
            // Порог 0.5 устойчиво отличает прокрутку от случайных совпадений.
            if best_delta >= 6 && best_ratio >= 0.5 {
                stagnant = 0;
                // Новые строки — внизу полосы прокрутки (без статичного подвала).
                let end = hu - bottom;
                let start = end.saturating_sub(best_delta);
                let new_rows = (end - start) as i32;
                if total_h + new_rows > max_h {
                    let take = (max_h - total_h) as usize;
                    if take > 0 {
                        stitched.extend_from_slice(&cur[start * row_bytes..(start + take) * row_bytes]);
                        total_h += take as i32;
                    }
                    break;
                }
                stitched.extend_from_slice(&cur[start * row_bytes..end * row_bytes]);
                total_h += new_rows;
                prev = cur;
                prev_rows = cur_rows;
            } else {
                stagnant += 1;
                if stagnant >= 2 {
                    break;
                }
            }
        }
        Ok((stitched, w, total_h))
    })();
    unsafe {
        let _ = win::SetCursorPos(old_cursor.x, old_cursor.y);
    }
    result
}

#[cfg(not(windows))]
fn scroll_capture(_hwnd: isize, _rect: (i32, i32, i32, i32)) -> Result<(Vec<u8>, i32, i32), String> {
    Err("Скролл-снимок поддерживается только в Windows".into())
}

#[tauri::command]
pub async fn cmd_shot_scroll(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    copy: Option<bool>,
) -> Result<String, String> {
    let st = state.inner().clone();
    let app_handle = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        // Прячем always-on-top оверлеи DeskPilot (питомец, панель заряда): они
        // перекрывают окно и мешают склейке кадров. После снимка возвращаем.
        let mut overlays = Vec::new();
        for label in ["pet", "batterybar"] {
            if let Some(w) = app_handle.get_webview_window(label) {
                if w.is_visible().unwrap_or(false) {
                    let _ = w.hide();
                    overlays.push(w);
                }
            }
        }
        if !overlays.is_empty() {
            std::thread::sleep(Duration::from_millis(150));
        }
        let target = target_window_rect();
        let captured = match target {
            Some((hwnd, x, y, w, h)) => scroll_capture(hwnd, (x, y, w, h)),
            None => Err(
                "Нет активного окна: откройте окно с прокручиваемым содержимым (не сворачивая его)"
                    .to_string(),
            ),
        };
        for w in &overlays {
            let _ = w.show();
        }
        // Возвращаем фокус главному окну DeskPilot, чтобы управление осталось в приложении.
        #[cfg(windows)]
        if let Some(main) = app_handle.get_webview_window("main") {
            if let Ok(mh) = main.hwnd() {
                unsafe { win::SetForegroundWindow(mh.0 as isize); }
            }
        }
        let (pixels, w, h) = captured?;
        let path = save_shot(&st, "scroll", copy.unwrap_or(true), w, h, &pixels)?;
        emit_shot(&app_handle, true, &path, "Скролл-снимок сохранён");
        Ok(path)
    })
    .await;
    match res {
        Ok(inner) => inner,
        Err(e) => Err(format!("Ошибка скролл-снимка: {e}")),
    }
}
