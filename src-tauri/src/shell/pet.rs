//! Питомцы рабочего стола: отдельное прозрачное окно поверх всех окон,
//! выбор персонажа, масштаб, перетаскивание и «гуляние» по экрану.

use std::sync::Arc;

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::core::config::AppSettings;
use crate::data::AppState;

const PET_BASE: f64 = 190.0;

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
    let _ = w.set_always_on_top(true);
    let _ = w.show();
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
