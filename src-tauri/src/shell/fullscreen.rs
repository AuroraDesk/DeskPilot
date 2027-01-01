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

const WS_CAPTION_BITS: u32 = 0x00C0_0000; // WS_BORDER | WS_DLGFRAME
const WS_POPUP_BIT: u32 = 0x8000_0000;

/// Полноэкранное ли окно: занимает весь монитор и либо без заголовка, либо
/// безрамочное всплывающее (WS_POPUP), либо перекрывает область панели задач.
/// Игры вроде Dota 2 держат полноэкранное окно SDL_app с битом WS_CAPTION,
/// поэтому одной проверки на отсутствие заголовка недостаточно; обычное
/// развёрнутое окно с заголовком не имеет WS_POPUP и не заходит на панель задач.
fn is_fullscreen_window(
    style: u32,
    wr: (i32, i32, i32, i32),
    mon: (i32, i32, i32, i32),
    work: (i32, i32, i32, i32),
) -> bool {
    let covers_monitor =
        wr.0 <= mon.0 + 2 && wr.1 <= mon.1 + 2 && wr.2 >= mon.2 - 2 && wr.3 >= mon.3 - 2;
    if !covers_monitor {
        return false;
    }
    let has_caption = (style & WS_CAPTION_BITS) == WS_CAPTION_BITS;
    let is_popup = (style & WS_POPUP_BIT) != 0;
    let covers_taskbar = wr.3 > work.3 + 2 || wr.2 > work.2 + 2 || wr.0 < work.0 - 2 || wr.1 < work.1 - 2;
    !has_caption || is_popup || covers_taskbar
}

#[cfg(windows)]
fn detect_fullscreen() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_STYLE,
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
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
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
        is_fullscreen_window(
            style,
            (wr.left, wr.top, wr.right, wr.bottom),
            (mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom),
            (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom),
        )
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

#[cfg(test)]
mod tests {
    use super::*;

    // Dota 2: класс SDL_app, окно 0,0-1920x1080, стиль 0x96CA0000 (WS_POPUP + WS_CAPTION).
    const DOTA_STYLE: u32 = 0x96CA_0000;
    const MON: (i32, i32, i32, i32) = (0, 0, 1920, 1080);
    const WORK: (i32, i32, i32, i32) = (0, 0, 1920, 1040);

    #[test]
    fn detects_fullscreen_game_window_with_caption_and_popup() {
        assert!(is_fullscreen_window(DOTA_STYLE, (0, 0, 1920, 1080), MON, WORK));
    }

    #[test]
    fn borderless_fullscreen_without_caption_detected() {
        let style = 0x9000_0000u32; // WS_POPUP | WS_VISIBLE, без заголовка
        assert!(is_fullscreen_window(style, (0, 0, 1920, 1080), MON, WORK));
        assert!(is_fullscreen_window(0, (-1, -1, 1921, 1081), MON, WORK));
    }

    #[test]
    fn maximized_normal_window_is_not_fullscreen() {
        let style = 0x16CF_0000u32; // WS_OVERLAPPEDWINDOW | WS_MAXIMIZE
        assert!(!is_fullscreen_window(style, (-8, -8, 1928, 1032), MON, WORK));
        assert!(!is_fullscreen_window(0x00CF_0000, (0, 0, 1920, 1040), MON, WORK));
    }

    #[test]
    fn small_or_windowed_windows_are_not_fullscreen() {
        assert!(!is_fullscreen_window(DOTA_STYLE, (100, 100, 900, 700), MON, WORK));
        assert!(!is_fullscreen_window(0x00CF_0000, (0, 0, 1280, 720), MON, WORK));
    }

    #[test]
    fn caption_window_covering_taskbar_is_fullscreen() {
        assert!(is_fullscreen_window(0x00CF_0000, (0, 0, 1920, 1080), MON, WORK));
    }
}
