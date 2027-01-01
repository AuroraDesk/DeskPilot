//! Радиальное меню вокруг питомца и оверлей «Quick Tools» (быстрые инструменты).

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow};

/// Позиция окна w×h с центром в точке (cx, cy), прижатая к рабочей области.
/// (wx, wy, ww, wh) — рабочая область монитора в физических пикселях.
pub fn centered_in_work(
    cx: i32,
    cy: i32,
    w: i32,
    h: i32,
    wx: i32,
    wy: i32,
    ww: i32,
    wh: i32,
) -> (i32, i32) {
    let max_x = (wx + ww - w).max(wx);
    let max_y = (wy + wh - h).max(wy);
    (
        (cx - w / 2).clamp(wx, max_x),
        (cy - h / 2).clamp(wy, max_y),
    )
}

#[cfg(windows)]
fn cursor_screen_pos() -> (i32, i32) {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetCursorPos(pt: *mut Point) -> i32;
    }
    let mut p = Point { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut p) } != 0 {
        (p.x, p.y)
    } else {
        (0, 0)
    }
}

#[cfg(not(windows))]
fn cursor_screen_pos() -> (i32, i32) {
    (0, 0)
}

/// Рабочая область монитора, на котором находится точка (x, y).
fn work_area_at<R: Runtime>(w: &WebviewWindow<R>, x: i32, y: i32) -> (i32, i32, i32, i32) {
    if let Ok(list) = w.available_monitors() {
        for m in list {
            let p = m.position();
            let s = m.size();
            if x >= p.x && x < p.x + s.width as i32 && y >= p.y && y < p.y + s.height as i32 {
                let a = m.work_area();
                return (
                    a.position.x,
                    a.position.y,
                    a.size.width as i32,
                    a.size.height as i32,
                );
            }
        }
    }
    if let Ok(Some(m)) = w.primary_monitor() {
        let a = m.work_area();
        return (
            a.position.x,
            a.position.y,
            a.size.width as i32,
            a.size.height as i32,
        );
    }
    (0, 0, 1920, 1040)
}

/// Центр окна питомца, если оно видимо; иначе None (меню откроется у курсора).
fn pet_center<R: Runtime>(app: &AppHandle<R>) -> Option<(i32, i32)> {
    let pet = app.get_webview_window("pet")?;
    if !pet.is_visible().unwrap_or(false) {
        return None;
    }
    let p = pet.outer_position().ok()?;
    let s = pet.outer_size().ok()?;
    if s.width == 0 || s.height == 0 {
        return None;
    }
    Some((p.x + s.width as i32 / 2, p.y + s.height as i32 / 2))
}

fn window_size<R: Runtime>(w: &WebviewWindow<R>, def_w: u32, def_h: u32) -> (i32, i32) {
    match w.outer_size() {
        Ok(s) if s.width > 0 && s.height > 0 => (s.width as i32, s.height as i32),
        _ => (def_w as i32, def_h as i32),
    }
}

/// Открыть радиальное меню: по центру питомца (если он видим), иначе у курсора.
pub fn open_radial<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window("radial") else {
        return;
    };
    let (cx, cy) = pet_center(app).unwrap_or_else(cursor_screen_pos);
    let (sw, sh) = window_size(&w, 380, 380);
    let (wx, wy, ww, wh) = work_area_at(&w, cx, cy);
    let (x, y) = centered_in_work(cx, cy, sw, sh, wx, wy, ww, wh);
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    let _ = w.show();
    let _ = w.set_focus();
    let _ = w.emit("radial-open", json!({}));
}

/// Скрыть радиальное меню.
pub fn close_radial<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("radial") {
        let _ = w.hide();
    }
}

/// Показать оверлей быстрых инструментов по центру монитора с курсором.
pub fn show_quick_tools<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window("quicktools") else {
        return;
    };
    let (cx, cy) = cursor_screen_pos();
    let (sw, sh) = window_size(&w, 560, 470);
    let (wx, wy, ww, wh) = work_area_at(&w, cx, cy);
    let (x, y) = centered_in_work(wx + ww / 2, wy + wh / 2, sw, sh, wx, wy, ww, wh);
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    let _ = w.show();
    let _ = w.set_focus();
    let _ = w.emit("quicktools-open", json!({}));
}

/// Показать окно по центру монитора, на котором находится курсор (для оверлеев).
pub fn show_centered<R: Runtime>(app: &AppHandle<R>, label: &str, def_w: u32, def_h: u32) -> bool {
    let Some(w) = app.get_webview_window(label) else {
        return false;
    };
    let (cx, cy) = cursor_screen_pos();
    let (sw, sh) = window_size(&w, def_w, def_h);
    let (wx, wy, ww, wh) = work_area_at(&w, cx, cy);
    let (x, y) = centered_in_work(wx + ww / 2, wy + wh / 2, sw, sh, wx, wy, ww, wh);
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    let _ = w.show();
    let _ = w.set_focus();
    true
}

/// Скрыть оверлей быстрых инструментов.
pub fn close_quick_tools<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("quicktools") {
        let _ = w.hide();
    }
}

/// Переключить оверлей быстрых инструментов (хоткей или меню трея).
pub fn toggle_quick_tools<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("quicktools") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show_quick_tools(app);
        }
    }
}

/// Пока радиальное меню открыто, оно переезжает вслед за питомцем
/// (при «гулянии» и перетаскивании). Если питомец скрылся — меню закрывается.
pub fn start_follow_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last: Option<(i32, i32)> = None;
        loop {
            let Some(rad) = app.get_webview_window("radial") else {
                std::thread::sleep(std::time::Duration::from_millis(400));
                continue;
            };
            if !rad.is_visible().unwrap_or(false) {
                last = None;
                std::thread::sleep(std::time::Duration::from_millis(120));
                continue;
            }
            let Some((cx, cy)) = pet_center(&app) else {
                close_radial(&app);
                last = None;
                std::thread::sleep(std::time::Duration::from_millis(120));
                continue;
            };
            let (sw, sh) = window_size(&rad, 380, 380);
            let (wx, wy, ww, wh) = work_area_at(&rad, cx, cy);
            let (x, y) = centered_in_work(cx, cy, sw, sh, wx, wy, ww, wh);
            if last != Some((x, y)) {
                let _ = rad.set_position(tauri::PhysicalPosition::new(x, y));
                last = Some((x, y));
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    });
}

/// Открыть главное окно на нужной вкладке.
fn open_main_tab<R: Runtime>(app: &AppHandle<R>, tab: &str) {
    if let Some(m) = app.get_webview_window("main") {
        let script = format!(
            "try{{var i=document.querySelector('[data-tab=\"{}\"]');if(i)i.click();}}catch(e){{}}",
            tab
        );
        let _ = m.eval(&script);
        let _ = m.unminimize();
        let _ = m.show();
        let _ = m.set_focus();
    }
}

#[tauri::command]
pub fn cmd_radial_open(app: AppHandle) {
    open_radial(&app);
}

#[tauri::command]
pub fn cmd_radial_close(app: AppHandle) {
    close_radial(&app);
}

#[tauri::command]
pub fn cmd_quick_tools_open(app: AppHandle) {
    show_quick_tools(&app);
}

#[tauri::command]
pub fn cmd_quick_tools_close(app: AppHandle) {
    close_quick_tools(&app);
}

#[tauri::command]
pub fn cmd_quick_tools_toggle(app: AppHandle) {
    toggle_quick_tools(&app);
}

/// Быстрое действие из радиального меню и оверлея Quick Tools.
#[tauri::command]
pub fn cmd_quick_action(app: AppHandle, action: String) -> Result<(), String> {
    match action.as_str() {
        "search" => super::hotkey::show_palette(&app),
        "clipboard" => super::hotkey::show_palette_clip(&app),
        "passwords" => super::hotkey::show_palette_passwords(&app),
        "screenshot" => super::commands::run(&app, "screenshot")?,
        "macro_record" => super::macros::hotkey_toggle_record(&app),
        "macro_play" => super::macros::hotkey_play_recent(&app),
        "macro_stop" => super::macros::hotkey_stop(&app),
        "pet" => open_main_tab(&app, "desktop"),
        "tools" => open_main_tab(&app, "tools"),
        "settings" => open_main_tab(&app, "settings"),
        "voice" => super::voice::open(&app, true),
        _ => return Err(format!("Неизвестное действие: {action}")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_in_work_keeps_menu_on_screen() {
        // Центр монитора 1920×1040, окно 380×380.
        assert_eq!(
            centered_in_work(960, 520, 380, 380, 0, 0, 1920, 1040),
            (770, 330)
        );
        // У верхнего левого края — прижимается к рабочей области.
        assert_eq!(
            centered_in_work(0, 0, 380, 380, 0, 0, 1920, 1040),
            (0, 0)
        );
        // У правого нижнего края.
        assert_eq!(
            centered_in_work(1920, 1040, 380, 380, 0, 0, 1920, 1040),
            (1540, 660)
        );
        // Второй монитор с отрицательными координатами.
        assert_eq!(
            centered_in_work(-1820, 500, 380, 380, -1920, 0, 1920, 1040),
            (-1920, 310)
        );
        // Слишком маленькая рабочая область — остаётся в её начале.
        assert_eq!(
            centered_in_work(50, 50, 380, 380, 10, 20, 200, 200),
            (10, 20)
        );
    }
}
