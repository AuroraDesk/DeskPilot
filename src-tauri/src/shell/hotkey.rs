/// Глобальный хоткей через tauri-plugin-global-shortcut.
use serde::Serialize;
use tauri::Runtime;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[derive(Serialize)]
#[allow(dead_code)]
pub struct HotkeyStatus {
    pub registered: bool,
    pub gesture: String,
}

const DEFAULT_GESTURE: &str = "Ctrl+Space";
const FALLBACK_GESTURE: &str = "Alt+Space";

/// Разбирает строку "Ctrl+Space" в Shortcut.
pub fn parse_gesture(gesture: &str) -> Option<Shortcut> {
    let parts: Vec<&str> = gesture.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();

    let mut modifiers = Modifiers::empty();
    let mut code: Option<Code> = None;

    for part in parts {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => modifiers.insert(Modifiers::CONTROL),
            "alt" => modifiers.insert(Modifiers::ALT),
            "shift" => modifiers.insert(Modifiers::SHIFT),
            "super" | "win" | "cmd" => modifiers.insert(Modifiers::SUPER),
            other => {
                code = parse_key_code(other);
            }
        }
    }

    let code = code?;
    Some(Shortcut::new(Some(modifiers), code))
}

fn parse_key_code(key: &str) -> Option<Code> {
    use Code::*;
    Some(match key.to_lowercase().as_str() {
        "space" => Space,
        "enter" | "return" => Enter,
        "tab" => Tab,
        "escape" | "esc" => Escape,
        "a" => KeyA,
        "b" => KeyB,
        "c" => KeyC,
        "d" => KeyD,
        "e" => KeyE,
        "f" => KeyF,
        "g" => KeyG,
        "h" => KeyH,
        "i" => KeyI,
        "j" => KeyJ,
        "k" => KeyK,
        "l" => KeyL,
        "m" => KeyM,
        "n" => KeyN,
        "o" => KeyO,
        "p" => KeyP,
        "q" => KeyQ,
        "r" => KeyR,
        "s" => KeyS,
        "t" => KeyT,
        "u" => KeyU,
        "v" => KeyV,
        "w" => KeyW,
        "x" => KeyX,
        "y" => KeyY,
        "z" => KeyZ,
        "0" => Digit0,
        "1" => Digit1,
        "2" => Digit2,
        "3" => Digit3,
        "4" => Digit4,
        "5" => Digit5,
        "6" => Digit6,
        "7" => Digit7,
        "8" => Digit8,
        "9" => Digit9,
        "f1" => F1,
        "f2" => F2,
        "f3" => F3,
        "f4" => F4,
        "f5" => F5,
        "f6" => F6,
        "f7" => F7,
        "f8" => F8,
        "f9" => F9,
        "f10" => F10,
        "f11" => F11,
        "f12" => F12,
        _ => return None,
    })
}

/// Регистрирует хоткей с запасным (если основной занят). Возвращает активный жест.
pub fn register_default<R: Runtime>(app: &tauri::App<R>) -> String {
    let result = register_with_fallback(app, DEFAULT_GESTURE, FALLBACK_GESTURE);
    result
}

/// Регистрирует предпочитаемый жест; если он занят — запасной.
pub fn register_with_fallback<R: Runtime>(
    app: &tauri::App<R>,
    preferred: &str,
    fallback: &str,
) -> String {
    if let Some(shortcut) = parse_gesture(preferred) {
        if app.global_shortcut().on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                show_palette(app);
            }
        }).is_ok() {
            return preferred.to_string();
        }
    }

    if let Some(shortcut) = parse_gesture(fallback) {
        if app.global_shortcut().on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                show_palette(app);
            }
        }).is_ok() {
            return fallback.to_string();
        }
    }

    preferred.to_string()
}

/// Показывает окно палитры (создаёт при необходимости).
pub fn show_palette<R: Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("palette") {
        let _ = w.show();
        let _ = w.set_focus();
    } else if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}