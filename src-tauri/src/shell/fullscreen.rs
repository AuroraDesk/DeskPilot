//! Скрывает плавающие окна DeskPilot (питомец и панель заряда), когда
//! на переднем плане находится полноэкранное чужое окно: игры, видео,
//! YouTube в полноэкранном режиме, полноэкранный браузер и т. п.
//! Когда пользователь выходит из полноэкранного режима, окна возвращаются
//! согласно сохранённым настройкам.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::data::AppState;

static FULLSCREEN_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Активен ли сейчас полноэкранный режим чужого приложения.
pub fn is_active() -> bool {
    FULLSCREEN_ACTIVE.load(Ordering::Relaxed)
}

#[cfg(windows)]
fn detect_fullscreen() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_STYLE, WS_CAPTION,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return false;
        }
        // Окна самого DeskPilot полноэкранными не считаем.
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return false;
        }
        // Рабочий стол, панель задач и оболочка Windows — не полноэкранные приложения.
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut cls);
        if n > 0 {
            let name = String::from_utf16_lossy(&cls[..n as usize]);
            if matches!(
                name.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
            ) {
                return false;
            }
        }
        // У обычного развёрнутого окна остаётся заголовок; полноэкранные окна
        // браузеров, плееров и игр — безрамочные (WS_CAPTION отсутствует).
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if (style & WS_CAPTION.0) == WS_CAPTION.0 {
            return false;
        }
        let mut wr = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return false;
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            rcWork: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            dwFlags: 0,
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return false;
        }
        let mon = mi.rcMonitor;
        wr.left <= mon.left + 2
            && wr.top <= mon.top + 2
            && wr.right >= mon.right - 2
            && wr.bottom >= mon.bottom - 2
    }
}

#[cfg(not(windows))]
fn detect_fullscreen() -> bool {
    false
}

/// Запускает фоновое отслеживание полноэкранного режима.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        // 800 мс вместо 400: вдвое меньше опросов окон, реакция остаётся незаметной.
        std::thread::sleep(Duration::from_millis(800));
        let active = detect_fullscreen();
        let prev = FULLSCREEN_ACTIVE.swap(active, Ordering::Relaxed);
        if active == prev {
            continue;
        }
        if active {
            for label in ["pet", "batterybar"] {
                if let Some(w) = app.get_webview_window(label) {
                    let _ = w.hide();
                }
            }
        } else {
            let settings = app.try_state::<Arc<AppState>>().map(|st| {
                st.inner()
                    .settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone()
            });
            if let Some(s) = settings {
                crate::shell::battery::apply_bar(&app, &s);
                crate::shell::pet::apply(&app, &s);
            }
        }
    });
}
