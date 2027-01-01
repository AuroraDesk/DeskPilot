//! Питомцы рабочего стола: отдельное прозрачное окно поверх всех окон,
//! выбор персонажа, масштаб, перетаскивание и «гуляние» по экрану.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::core::config::AppSettings;
use crate::data::AppState;

const PET_BASE: f64 = 190.0;

/// Маска непрозрачных пикселей питомца (0/1), приходит из окна питомца после отрисовки.
struct PetMask {
    w: usize,
    h: usize,
    solid: Vec<u8>,
}

static PET_MASK: Mutex<PetMask> = Mutex::new(PetMask { w: 0, h: 0, solid: Vec::new() });
static PET_DRAGGING: AtomicBool = AtomicBool::new(false);

/// Попадает ли точка (u, v — доли окна 0..1) в непрозрачный контур питомца.
/// Пока маска не пришла, окно ведёт себя как раньше — кликабельно целиком.
fn mask_hit(mask: &PetMask, u: f64, v: f64) -> bool {
    if mask.w == 0 || mask.h == 0 || mask.solid.len() != mask.w * mask.h {
        return true;
    }
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return false;
    }
    let mx = ((u * mask.w as f64).floor() as usize).min(mask.w - 1);
    let my = ((v * mask.h as f64).floor() as usize).min(mask.h - 1);
    mask.solid[my * mask.w + mx] != 0
}

#[cfg(windows)]
mod win {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetCursorPos(pt: *mut Point) -> i32;
        pub fn IsWindowVisible(hwnd: isize) -> i32;
        pub fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
    }
}

pub fn window_size(scale_pct: u32) -> f64 {
    (PET_BASE * scale_pct.clamp(60, 140) as f64 / 100.0).round().max(120.0)
}

/// Применяет настройки питомца: показывает/скрывает окно, задаёт размер и позицию.
pub fn apply<R: Runtime>(app: &AppHandle<R>, settings: &AppSettings) {
    let Some(w) = app.get_webview_window("pet") else { return };
    if !settings.pet_enabled || crate::shell::fullscreen::is_active() {
        let _ = w.hide();
        return;
    }
    let size = window_size(settings.pet_scale);
    let _ = w.set_size(tauri::Size::Logical(tauri::LogicalSize::new(size, size)));
    let (x, y) = resolve_position(&w, settings);
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    let _ = w.show();
    crate::shell::desk::apply_window_layer(app, "pet", settings.pet_desktop_only);
    let _ = w.emit(
        "pet-config",
        json!({
            "pet_kind": settings.pet_kind,
            "pet_scale": settings.pet_scale,
            "pet_wander": settings.pet_wander,
            "pet_name": settings.pet_name,
            "pet_body_color": settings.pet_body_color,
            "pet_accent_color": settings.pet_accent_color,
            "pet_accessory": settings.pet_accessory,
            "pet_image": settings.pet_image,
        }),
    );
}

fn work_area_of<R: Runtime>(w: &tauri::WebviewWindow<R>) -> (i32, i32, i32, i32, f64) {
    let monitor = w
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten());
    match &monitor {
        Some(m) => {
            let a = m.work_area();
            (
                a.position.x,
                a.position.y,
                a.size.width as i32,
                a.size.height as i32,
                m.scale_factor(),
            )
        }
        None => (0, 0, 1920, 1040, 1.0),
    }
}

/// Высота компактной панели заряда у панели задач (с запасом),
/// чтобы питомец не перекрывал её.
fn bar_reserve(settings: &AppSettings, scale: f64) -> i32 {
    if settings.battery_monitor_enabled && settings.battery_bar_enabled {
        (((settings.battery_bar_height.clamp(36, 140) as f64) + 10.0) * scale).round() as i32
    } else {
        0
    }
}

fn resolve_position<R: Runtime>(w: &tauri::WebviewWindow<R>, settings: &AppSettings) -> (i32, i32) {
    let (px, py, pw, ph, scale) = work_area_of(w);
    let size = w.outer_size().unwrap_or(tauri::PhysicalSize::new(190, 190));
    let ww = size.width as i32;
    let wh = size.height as i32;
    let min_x = px + 8;
    let max_x = (px + pw - ww - 8).max(min_x);
    let min_y = py + 8;
    let reserve = bar_reserve(settings, scale);
    let max_y = (py + ph - wh - 8 - reserve).max(min_y);
    if settings.pet_x >= 0 && settings.pet_y >= 0 {
        (settings.pet_x.clamp(min_x, max_x), settings.pet_y.clamp(min_y, max_y))
    } else {
        let margin = (26.0 * scale) as i32;
        (
            (px + pw - ww - margin).clamp(min_x, max_x),
            (py + ph - wh - margin).clamp(min_y, max_y),
        )
    }
}

/// Включает/выключает режим «только на рабочем столе» для питомца.
pub fn set_desktop_only<R: Runtime>(app: &AppHandle<R>, desktop_only: bool) -> bool {
    let Some(state) = app.try_state::<Arc<AppState>>().map(|s| s.inner().clone()) else { return desktop_only };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    s.pet_desktop_only = desktop_only;
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
    }
    apply(app, &s);
    let _ = app.emit("settings-updated", &s);
    s.pet_desktop_only
}

/// Переключение питомца из меню трея.
pub fn toggle<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<Arc<AppState>>().map(|s| s.inner().clone()) else { return };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    s.pet_enabled = !s.pet_enabled;
    s = s.sanitized();
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
    }
    apply(app, &s);
    let _ = app.emit("settings-updated", &s);
}

#[tauri::command]
pub fn cmd_pet_toggle(app: AppHandle) {
    toggle(&app);
}

/// Переместить окно питомца (используется для «гуляния»).
#[tauri::command]
pub fn cmd_pet_move(app: AppHandle, x: i32, y: i32) -> bool {
    if let Some(w) = app.get_webview_window("pet") {
        w.set_position(tauri::PhysicalPosition::new(x, y)).is_ok()
    } else {
        false
    }
}

/// Текущая позиция и размер окна питомца.
#[tauri::command]
pub fn cmd_pet_position(app: AppHandle) -> serde_json::Value {
    if let Some(w) = app.get_webview_window("pet") {
        let p = w.outer_position().unwrap_or_default();
        let s = w.outer_size().unwrap_or_default();
        serde_json::json!({ "x": p.x, "y": p.y, "width": s.width, "height": s.height })
    } else {
        serde_json::json!({})
    }
}

/// Рабочая область монитора, на котором находится питомец (без зоны панели заряда).
#[tauri::command]
pub fn cmd_pet_bounds(app: AppHandle) -> serde_json::Value {
    if let Some(w) = app.get_webview_window("pet") {
        let (px, py, pw, ph, scale) = work_area_of(&w);
        let reserve = app
            .try_state::<Arc<AppState>>()
            .map(|st| {
                let s = st.inner().settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
                bar_reserve(&s, scale)
            })
            .unwrap_or(0);
        return serde_json::json!({ "left": px, "top": py, "right": px + pw, "bottom": py + ph - reserve });
    }
    serde_json::json!({ "left": 0, "top": 0, "right": 1920, "bottom": 1040 })
}

/// Сохранить позицию питомца после перетаскивания.
#[tauri::command]
pub fn cmd_pet_save_position(app: AppHandle, x: i32, y: i32) -> bool {
    let Some(state) = app.try_state::<Arc<AppState>>().map(|s| s.inner().clone()) else { return false };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if s.pet_x == x && s.pet_y == y {
        return true;
    }
    s.pet_x = x;
    s.pet_y = y;
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s;
    }
    ok
}

/// Вернуть питомца в угол по умолчанию.
#[tauri::command]
pub fn cmd_pet_reset_position(app: AppHandle) {
    let Some(state) = app.try_state::<Arc<AppState>>().map(|s| s.inner().clone()) else { return };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    s.pet_x = -1;
    s.pet_y = -1;
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
        apply(&app, &s);
    }
    let _ = app.emit("settings-updated", &s);
}

/// Принимает от окна питомца маску непрозрачных пикселей (base64, по байту 0/1 на пиксель).
#[tauri::command]
pub fn cmd_pet_set_mask(width: u32, height: u32, data: String) -> Result<(), String> {
    use base64::Engine as _;
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || w > 512 || h > 512 {
        return Err("Некорректный размер маски".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|_| "Некорректная маска".to_string())?;
    if bytes.len() != w * h {
        return Err("Размер маски не совпадает с шириной и высотой".into());
    }
    let mut m = PET_MASK.lock().unwrap_or_else(|e| e.into_inner());
    m.w = w;
    m.h = h;
    m.solid = bytes.into_iter().map(|b| if b != 0 { 1 } else { 0 }).collect();
    Ok(())
}

/// Пока окно питомца перетаскивают, не отдаём его систему (клики остаются за питомцем).
#[tauri::command]
pub fn cmd_pet_set_dragging(window: tauri::WebviewWindow, dragging: bool) {
    PET_DRAGGING.store(dragging, Ordering::SeqCst);
    if dragging {
        let _ = window.set_ignore_cursor_events(false);
    }
}

/// Следит за курсором: прозрачные пиксели окна питомца пропускают клики,
/// хитбокс работает только по контуру питомца.
pub fn start_hit_test_watcher(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            let mut hwnd: isize = 0;
            let mut last_ignore: Option<bool> = None;
            loop {
                if hwnd == 0 {
                    hwnd = app
                        .get_webview_window("pet")
                        .and_then(|w| w.hwnd().ok())
                        .map(|h| h.0 as isize)
                        .unwrap_or(0);
                    if hwnd == 0 {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        continue;
                    }
                }
                if unsafe { win::IsWindowVisible(hwnd) } == 0 {
                    last_ignore = None;
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    continue;
                }
                let ignore = if PET_DRAGGING.load(Ordering::SeqCst) {
                    false
                } else {
                    let mut rect = win::Rect::default();
                    let mut pt = win::Point::default();
                    let ok_rect = unsafe { win::GetWindowRect(hwnd, &mut rect) } != 0;
                    let ok_pt = unsafe { win::GetCursorPos(&mut pt) } != 0;
                    if ok_rect && ok_pt && rect.right > rect.left && rect.bottom > rect.top {
                        let w = (rect.right - rect.left) as f64;
                        let h = (rect.bottom - rect.top) as f64;
                        let u = (pt.x - rect.left) as f64 / w;
                        let v = (pt.y - rect.top) as f64 / h;
                        let hit = {
                            let m = PET_MASK.lock().unwrap_or_else(|e| e.into_inner());
                            mask_hit(&m, u, v)
                        };
                        !hit
                    } else {
                        false
                    }
                };
                if last_ignore != Some(ignore) {
                    if let Some(w) = app.get_webview_window("pet") {
                        let _ = w.set_ignore_cursor_events(ignore);
                    }
                    last_ignore = Some(ignore);
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        }
        #[cfg(not(windows))]
        {
            let _ = app;
        }
    });
}

/// Сохранить загруженное пользователем изображение питомца (data URL)
/// в папку данных приложения и вернуть путь к файлу.
#[tauri::command]
pub fn cmd_pet_upload_image(app: AppHandle, data: String) -> Result<String, String> {
    use base64::Engine as _;
    let (meta, b64) = data
        .split_once(',')
        .ok_or_else(|| "Некорректный формат изображения".to_string())?;
    if !meta.starts_with("data:image/") {
        return Err("Можно загрузить только изображение".into());
    }
    let meta_l = meta.to_lowercase();
    let ext = if meta_l.contains("png") {
        "png"
    } else if meta_l.contains("jpeg") || meta_l.contains("jpg") {
        "jpg"
    } else if meta_l.contains("webp") {
        "webp"
    } else if meta_l.contains("gif") {
        "gif"
    } else if meta_l.contains("svg") {
        "svg"
    } else {
        "png"
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|_| "Не удалось прочитать изображение".to_string())?;
    if bytes.is_empty() {
        return Err("Пустой файл".into());
    }
    if bytes.len() > 6 * 1024 * 1024 {
        return Err("Изображение больше 6 МБ".into());
    }
    let state = app
        .try_state::<Arc<AppState>>()
        .map(|s| s.inner().clone())
        .ok_or_else(|| "Приложение не готово".to_string())?;
    let dir = std::path::Path::new(&state.paths.data_directory).join("pets");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = dir.join(format!("custom-{ts}.{ext}"));
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_hit_uses_contour_not_full_rect() {
        // 10x10: непрозрачен только центр (4..6, 4..6)
        let mut solid = vec![0u8; 100];
        for y in 4..6 {
            for x in 4..6 {
                solid[y * 10 + x] = 1;
            }
        }
        let m = PetMask { w: 10, h: 10, solid };
        assert!(mask_hit(&m, 0.5, 0.5));
        assert!(!mask_hit(&m, 0.05, 0.05));
        assert!(!mask_hit(&m, 0.95, 0.95));
        assert!(!mask_hit(&m, 1.0, 0.5));
        assert!(!mask_hit(&m, -0.1, 0.5));
    }

    #[test]
    fn empty_mask_keeps_whole_window_clickable() {
        let m = PetMask { w: 0, h: 0, solid: Vec::new() };
        assert!(mask_hit(&m, 0.1, 0.1));
        assert!(mask_hit(&m, 0.5, 0.5));
    }
}
