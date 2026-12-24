//! Выпадающая мини-панель для иконки в трее (аналог OneDrive).
//!
//! Отдельный модуль: не ломает существующие трей и хоткеи. Использует окно
//! `minipanel` (главный UI-стек, без декораций, вне панели задач, поверх).
//!
//! - `toggle` — левый клик по иконке трея: показать/скрыть панель.
//! - `show` / `hide` — управление видимостью.
//! - Позиция: прямоугольник иконки из `TrayIconEvent::Click.rect` (физические
//!   пиксели) → вычисляем координаты с учётом монитора и рабочей области.
//! - Скрытие: потеря фокуса (`WindowEvent::Focused(false)` в `lib.rs`) и Esc
//!   (обработчик на стороне фронтенда).
//! - Оформление: скруглённые углы и Mica/Acrylic через `DwmSetWindowAttribute`,
//!   системная тема через `DwmGetWindowAttribute`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::tray::TrayIconEvent;
use tauri::{AppHandle, Manager, PhysicalPosition, Runtime, WebviewWindow};

pub const PANEL_WINDOW: &str = "minipanel";

/// Момент последнего скрытия панели по потере фокуса (мс с эпохи).
/// Нужен, чтобы клик по иконке трея, вызвавший этот blur, считался закрытием.
static LAST_BLUR_HIDE_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

const DWMWA_WINDOW_CORNER_PREFERENCE: i32 = 33;
const DWMWA_BORDER_COLOR: i32 = 34;
const DWMWA_SYSTEMBACKDROP_TYPE: i32 = 38;

const DWMWCP_ROUND: u32 = 2;
const DWMSBT_TRANSIENTWINDOW: u32 = 3; // Acrylic
/// DWMWA_COLOR_NONE: «нет цвета рамки» (Windows 11 22000+).
const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;

/// Геометрия иконки трея (физические пиксели).
#[derive(Clone, Copy, Debug)]
pub struct TrayRect {
    pub x: f64,
    pub y: f64,
    pub w: u32,
    pub h: u32,
}

impl TrayRect {
    /// Прямоугольник иконки из события трея (физические или логические
    /// координаты `tauri::Rect` приводятся к физическим пикселям).
    pub fn from_tauri(rect: &tauri::Rect) -> TrayRect {
        let (x, y) = match rect.position {
            tauri::Position::Physical(p) => (p.x as f64, p.y as f64),
            tauri::Position::Logical(p) => (p.x, p.y),
        };
        let (w, h) = match rect.size {
            tauri::Size::Physical(s) => (s.width, s.height),
            tauri::Size::Logical(s) => (s.width.round() as u32, s.height.round() as u32),
        };
        TrayRect { x, y, w, h }
    }

    /// Прямоугольник иконки из любого события `TrayIconEvent`.
    #[allow(dead_code)]
    pub fn from_event(event: &TrayIconEvent) -> Option<TrayRect> {
        match event {
            TrayIconEvent::Click { rect, .. }
            | TrayIconEvent::DoubleClick { rect, .. }
            | TrayIconEvent::Enter { rect, .. }
            | TrayIconEvent::Move { rect, .. }
            | TrayIconEvent::Leave { rect, .. } => Some(TrayRect::from_tauri(rect)),
            _ => None,
        }
    }
}

/// Левый клик по иконке трея: показать/скрыть панель.
pub fn toggle<R: Runtime>(app: &AppHandle<R>, rect: Option<TrayRect>) {
    let Some(panel) = app.get_webview_window(PANEL_WINDOW) else {
        return;
    };
    if panel.is_visible().unwrap_or(false) {
        let _ = panel.hide();
        return;
    }

    // Клик по иконке трея, который только что снял фокус с панели (blur → hide),
    // считаем закрытием: не открываем панель заново в пределах окна времени.
    let last = LAST_BLUR_HIDE_MS.load(Ordering::Relaxed);
    if last != 0 && now_ms().saturating_sub(last) < 400 {
        LAST_BLUR_HIDE_MS.store(0, Ordering::Relaxed);
        return;
    }

    show(app, &panel, rect);
}

/// Панель потеряла фокус (клик вне панели) — скрываем и запоминаем момент.
pub fn on_focus_lost<R: Runtime>(app: &AppHandle<R>) {
    if let Some(panel) = app.get_webview_window(PANEL_WINDOW) {
        if panel.is_visible().unwrap_or(false) {
            let _ = panel.hide();
            LAST_BLUR_HIDE_MS.store(now_ms(), Ordering::Relaxed);
        }
    }
}

/// Показывает панель, позиционируя её от иконки трея.
pub fn show<R: Runtime>(app: &AppHandle<R>, panel: &WebviewWindow<R>, rect: Option<TrayRect>) {
    LAST_BLUR_HIDE_MS.store(0, Ordering::Relaxed);
    apply_appearance(panel);
    position_panel(app, panel, rect);

    let _ = panel.show();
    let _ = panel.set_focus();
    // Даём фронтенду сигнал сфокусировать поле поиска.
    let _ = panel.eval("window.dispatchEvent(new Event('panel-shown'))");
}

/// Скрывает панель.
pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    if let Some(panel) = app.get_webview_window(PANEL_WINDOW) {
        let _ = panel.hide();
    }
}

/// Пересчитывает позицию панели: над иконкой трея, в пределах рабочей области
/// её монитора; у правого края — выравнивание по правому краю иконки.
fn position_panel<R: Runtime>(app: &AppHandle<R>, panel: &WebviewWindow<R>, rect: Option<TrayRect>) {
    let size = panel.outer_size().unwrap_or_default();
    let panel_w = size.width as i32;
    let panel_h = size.height as i32;

    // Прямоугольник иконки: из события, иначе — запрос у трея в любой момент.
    let rect = rect.or_else(|| {
        app.tray_by_id("deskpilot-tray")
            .and_then(|t| t.rect().ok().flatten())
            .map(|r| TrayRect::from_tauri(&r))
    });

    // Монитор: тот, где находится иконка трея; иначе — основной.
    let monitor = rect
        .and_then(|r| {
            app.monitor_from_point(r.x + r.w as f64 / 2.0, r.y + r.h as f64 / 2.0)
                .ok()
                .flatten()
        })
        .or_else(|| app.primary_monitor().ok().flatten());

    let (work_pos, work_size, scale) = match &monitor {
        Some(m) => (m.work_area().position, m.work_area().size, m.scale_factor()),
        None => (PhysicalPosition::new(0, 0), tauri::PhysicalSize::new(1920, 1040), 1.0),
    };

    let wx = work_pos.x;
    let wy = work_pos.y;
    let ww = work_size.width as i32;
    let wh = work_size.height as i32;

    let gap = (8.0 * scale) as i32;
    let margin = (8.0 * scale) as i32;

    let (mut x, mut y) = match rect {
        Some(r) => {
            let rx = r.x as i32;
            let ry = r.y as i32;
            let rw = r.w as i32;
            let rh = r.h as i32;

            // Позиция задаётся настройкой (auto/above/below); в auto: иконка в
            // нижней половине экрана — панель над ней, иначе — под ней.
            let mode = app
                .state::<std::sync::Arc<crate::data::AppState>>()
                .inner()
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .panel_position
                .clone();
            let taskbar_at_bottom = match mode.as_str() {
                "above" => true,
                "below" => false,
                _ => ry + rh / 2 > wy + wh / 2,
            };
            let x = (rx + rw / 2 - panel_w / 2).clamp(wx + margin, wx + ww - panel_w - margin);
            let y = if taskbar_at_bottom {
                ry - panel_h - gap
            } else {
                ry + rh + gap
            }
            .clamp(wy + margin, wy + wh - panel_h - margin);
            (x, y)
        }
        None => {
            // Без прямоугольника — правый край над панелью задач.
            (
                wx + ww - panel_w - margin,
                wy + wh - panel_h - margin,
            )
        }
    };

    // Страховка: панель никогда не должна вылезать за рабочую область.
    x = x.clamp(wx + margin, (wx + ww - panel_w - margin).max(wx + margin));
    y = y.clamp(wy + margin, (wy + wh - panel_h - margin).max(wy + margin));

    let _ = panel.set_position(PhysicalPosition::new(x, y));
}

// ---------------------------------------------------------------------------
// Оформление окон: Windows 11 (DWM: скругление углов + Mica/Acrylic) и
// Windows 10 (Acrylic через SetWindowCompositionAttribute + скругление
// регионом окна GDI).
// ---------------------------------------------------------------------------

/// Радиус скругления главного окна на Windows 10 (логические пиксели).
pub const MAIN_RADIUS: f64 = 10.0;
/// Радиус скругления мини-панели на Windows 10.
pub const PANEL_RADIUS: f64 = 14.0;

/// Номер сборки Windows из реестра (0 — если определить не удалось).
pub fn windows_build() -> u32 {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()
        .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber").ok())
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0)
}

/// Windows 11 (сборка 22000 и выше).
pub fn is_windows11() -> bool {
    windows_build() >= 22000
}

#[cfg(windows)]
fn window_hwnd<R: Runtime>(window: &WebviewWindow<R>) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;

    let handle = window.window_handle().ok()?;
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return None;
    };
    Some(HWND(win32.hwnd.get() as *mut c_void))
}

#[cfg(windows)]
mod win10 {
    //! Скругление окна регионом GDI по границе клиентской области.
    //! Регион отсекает скрытые поля окна (тень/рамку DWM), из-за которых
    //! на Windows 10 вокруг окна оставалась светлая полоса.

    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        CreateRoundRectRgn, DeleteObject, MapWindowPoints, SetWindowRgn, HGDIOBJ,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect};

    /// Скругляет окно по клиентской области (radius_px <= 0 — снять скругление).
    pub fn set_round_region(hwnd: HWND, radius_px: i32) {
        unsafe {
            if radius_px <= 0 {
                let _ = SetWindowRgn(hwnd, None, true);
                return;
            }
            let mut wr = RECT::default();
            let mut cr = RECT::default();
            if GetWindowRect(hwnd, &mut wr).is_err() || GetClientRect(hwnd, &mut cr).is_err() {
                return;
            }
            // Смещение клиентской области относительно окна (скрытые поля тени).
            let mut origin = POINT { x: 0, y: 0 };
            let _ = MapWindowPoints(Some(hwnd), None, std::slice::from_mut(&mut origin));
            let left = origin.x - wr.left;
            let top = origin.y - wr.top;
            let cw = cr.right - cr.left;
            let ch = cr.bottom - cr.top;
            if cw <= 0 || ch <= 0 {
                return;
            }
            let rgn = CreateRoundRectRgn(
                left,
                top,
                left + cw + 1,
                top + ch + 1,
                radius_px * 2,
                radius_px * 2,
            );
            if rgn.0.is_null() {
                return;
            }
            if SetWindowRgn(hwnd, Some(rgn), true) == 0 {
                let _ = DeleteObject(HGDIOBJ(rgn.0));
            }
        }
    }
}

/// Скругление окна на Windows 10 (на Windows 11 окно скругляет DWM сам).
/// `radius_logical` — радиус в логических пикселях; 0 — снять скругление.
pub fn apply_window_rounding<R: Runtime>(window: &WebviewWindow<R>, radius_logical: f64) {
    #[cfg(windows)]
    {
        if is_windows11() {
            return;
        }
        let Some(hwnd) = window_hwnd(window) else {
            return;
        };
        let scale = window.scale_factor().unwrap_or(1.0);
        win10::set_round_region(hwnd, (radius_logical * scale).round() as i32);
    }
    #[cfg(not(windows))]
    {
        let _ = (window, radius_logical);
    }
}

/// Оформление мини-панели.
/// Windows 11: скруглённые углы DWM, Acrylic-подложка и без рамки.
/// Windows 10: без размытия (оно заметно тормозит окно) — только скругление
/// регионом по клиентской области.
pub fn apply_appearance<R: Runtime>(panel: &WebviewWindow<R>) {
    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};

        let Some(hwnd) = window_hwnd(panel) else {
            return;
        };

        if is_windows11() {
            unsafe {
                let corners: u32 = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWINDOWATTRIBUTE(DWMWA_WINDOW_CORNER_PREFERENCE),
                    &corners as *const u32 as *const c_void,
                    4,
                );
                let backdrop: u32 = DWMSBT_TRANSIENTWINDOW;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWINDOWATTRIBUTE(DWMWA_SYSTEMBACKDROP_TYPE),
                    &backdrop as *const u32 as *const c_void,
                    4,
                );
                // Убираем тонкую рамку окна (Windows 11 22000+).
                let none: u32 = DWMWA_COLOR_NONE;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWINDOWATTRIBUTE(DWMWA_BORDER_COLOR),
                    &none as *const u32 as *const c_void,
                    4,
                );
            }
        } else {
            let scale = panel.scale_factor().unwrap_or(1.0);
            win10::set_round_region(hwnd, (PANEL_RADIUS * scale).round() as i32);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = panel;
    }
}

/// Скругление окна без декораций (главное окно, палитра):
/// Windows 11 — DWM-углы и без рамки, Windows 10 — регион по клиентской области.
pub fn apply_round_window<R: Runtime>(window: &WebviewWindow<R>, radius_logical: f64) {
    #[cfg(windows)]
    {
        if is_windows11() {
            use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
            if let Some(hwnd) = window_hwnd(window) {
                unsafe {
                    let corners: u32 = DWMWCP_ROUND;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWINDOWATTRIBUTE(DWMWA_WINDOW_CORNER_PREFERENCE),
                        &corners as *const u32 as *const c_void,
                        4,
                    );
                    let none: u32 = DWMWA_COLOR_NONE;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWINDOWATTRIBUTE(DWMWA_BORDER_COLOR),
                        &none as *const u32 as *const c_void,
                        4,
                    );
                }
            }
        } else {
            apply_window_rounding(window, radius_logical);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, radius_logical);
    }
}

/// Оформление главного окна без стандартной рамки: скруглённые углы.
pub fn apply_main_chrome<R: Runtime>(window: &WebviewWindow<R>) {
    apply_round_window(window, MAIN_RADIUS);
}

/// Фон окна (Mica/Acrylic) для главного окна — только Windows 11 (DWM).
/// На Windows 10 эффект недоступен: возвращает true только для "off".
pub fn set_backdrop<R: Runtime>(window: &WebviewWindow<R>, mode: &str) -> bool {
    #[cfg(windows)]
    {
        if !is_windows11() {
            return mode == "off";
        }
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};

        let Some(hwnd) = window_hwnd(window) else {
            return false;
        };
        // DWMSBT_NONE=1, DWMSBT_MAINWINDOW (Mica)=2, DWMSBT_TRANSIENTWINDOW (Acrylic)=3, Tabbed=4.
        let value: u32 = match mode {
            "mica" => 2,
            "acrylic" => 3,
            "tabbed" => 4,
            _ => 1,
        };
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(DWMWA_SYSTEMBACKDROP_TYPE),
                &value as *const u32 as *const c_void,
                4,
            )
            .is_ok()
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, mode);
        false
    }
}

/// Применяет сохранённый размер мини-панели (меняется в настройках).
pub fn apply_panel_size<R: Runtime>(app: &AppHandle<R>, settings: &crate::core::config::AppSettings) {
    if let Some(panel) = app.get_webview_window(PANEL_WINDOW) {
        let w = settings.panel_width.clamp(340, 560) as f64;
        let h = settings.panel_height.clamp(420, 820) as f64;
        let _ = panel.set_size(tauri::LogicalSize::new(w, h));
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    /// Проверка геометрии (без окна): координаты панели относительно иконки.
    fn compute(
        panel_w: i32,
        panel_h: i32,
        rect: (i32, i32, i32, i32),
        work: (i32, i32, i32, i32),
    ) -> (i32, i32) {
        let (wx, wy, ww, wh) = work;
        let (rx, ry, rw, rh) = rect;
        let margin = 8;
        let gap = 8;
        let taskbar_at_bottom = ry + rh / 2 > wy + wh / 2;
        let x = (rx + rw / 2 - panel_w / 2).clamp(wx + margin, wx + ww - panel_w - margin);
        let y = if taskbar_at_bottom {
            ry - panel_h - gap
        } else {
            ry + rh + gap
        }
        .clamp(wy + margin, wy + wh - panel_h - margin);
        (x, y)
    }

    #[test]
    fn panel_opens_above_bottom_taskbar_icon() {
        let (x, y) = compute(356, 480, (1800, 1040, 24, 24), (0, 0, 1920, 1040));
        assert_eq!(x, 1920 - 356 - 8);
        assert_eq!(y, 1040 - 480 - 8);
    }

    #[test]
    fn panel_opens_below_top_icon_and_stays_in_work_area() {
        let (x, y) = compute(356, 480, (1900, 4, 24, 24), (0, 0, 1920, 1040));
        assert!(x <= 1920 - 356 - 8);
        assert_eq!(y, 4 + 24 + 8);
    }

    #[test]
    fn panel_never_leaves_secondary_monitor_work_area() {
        // Второй монитор справа: рабочая область 1920..3840.
        let (x, y) = compute(356, 480, (3820, 30, 24, 24), (1920, 0, 1920, 1040));
        assert!(x >= 1920 + 8 && x + 356 <= 3840 - 8, "x={x}");
        assert!(y >= 8 && y + 480 <= 1040 - 8, "y={y}");
    }
}
