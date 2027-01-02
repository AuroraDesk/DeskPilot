/// Глобальные хоткеи через tauri-plugin-global-shortcut: каждое действие настраивается отдельно.
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::core::config::AppSettings;
use crate::data::AppState;

#[derive(Clone, Serialize)]
pub struct HotkeyStatus {
    pub id: String,
    pub gesture: String,
    pub active: String,
    pub ok: bool,
    pub message: String,
}

static REGISTERED: Mutex<Vec<Shortcut>> = Mutex::new(Vec::new());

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
        "backspace" => Backspace,
        "delete" | "del" => Delete,
        "insert" | "ins" => Insert,
        "home" => Home,
        "end" => End,
        "pageup" | "pgup" => PageUp,
        "pagedown" | "pgdn" => PageDown,
        "up" | "arrowup" => ArrowUp,
        "down" | "arrowdown" => ArrowDown,
        "left" | "arrowleft" => ArrowLeft,
        "right" | "arrowright" => ArrowRight,
        "a" => KeyA, "b" => KeyB, "c" => KeyC, "d" => KeyD, "e" => KeyE, "f" => KeyF,
        "g" => KeyG, "h" => KeyH, "i" => KeyI, "j" => KeyJ, "k" => KeyK, "l" => KeyL,
        "m" => KeyM, "n" => KeyN, "o" => KeyO, "p" => KeyP, "q" => KeyQ, "r" => KeyR,
        "s" => KeyS, "t" => KeyT, "u" => KeyU, "v" => KeyV, "w" => KeyW, "x" => KeyX,
        "y" => KeyY, "z" => KeyZ,
        "0" => Digit0, "1" => Digit1, "2" => Digit2, "3" => Digit3, "4" => Digit4,
        "5" => Digit5, "6" => Digit6, "7" => Digit7, "8" => Digit8, "9" => Digit9,
        "numpad0" => Numpad0, "numpad1" => Numpad1, "numpad2" => Numpad2, "numpad3" => Numpad3,
        "numpad4" => Numpad4, "numpad5" => Numpad5, "numpad6" => Numpad6, "numpad7" => Numpad7,
        "numpad8" => Numpad8, "numpad9" => Numpad9,
        "minus" | "-" => Minus,
        "equal" | "=" => Equal,
        "bracketleft" | "[" => BracketLeft,
        "bracketright" | "]" => BracketRight,
        "backslash" | "\\" => Backslash,
        "semicolon" | ";" => Semicolon,
        "quote" | "'" => Quote,
        "backquote" | "`" => Backquote,
        "comma" | "," => Comma,
        "period" | "." => Period,
        "slash" | "/" => Slash,
        "f1" => F1, "f2" => F2, "f3" => F3, "f4" => F4, "f5" => F5, "f6" => F6,
        "f7" => F7, "f8" => F8, "f9" => F9, "f10" => F10, "f11" => F11, "f12" => F12,
        _ => return None,
    })
}

/// Каноническая запись сочетания для сравнения конфликтов:
/// модификаторы в порядке ctrl+alt+shift+super, затем клавиша.
pub fn normalize_gesture(gesture: &str) -> Option<String> {
    let parts: Vec<&str> = gesture
        .split('+')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut sup = false;
    let mut code: Option<Code> = None;
    for part in parts {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            "super" | "win" | "cmd" | "meta" => sup = true,
            other => {
                if code.is_some() {
                    return None;
                }
                code = Some(parse_key_code(other)?);
            }
        }
    }
    let code = code?;
    let mut out: Vec<&str> = Vec::new();
    if ctrl { out.push("ctrl"); }
    if alt { out.push("alt"); }
    if shift { out.push("shift"); }
    if sup { out.push("super"); }
    let key = format!("{:?}", code).to_lowercase();
    out.push(&key);
    Some(out.join("+"))
}

fn action_label(id: &str) -> &'static str {
    match id {
        "palette" => "Палитра поиска",
        "clipboard" => "История буфера",
        "passwords" => "Быстрая вставка пароля",
        "minipanel" => "Мини-панель",
        "topmost" => "Закрепить окно поверх",
        "screenshot" => "Скриншот + OCR",
        "macro_record" => "Макрос: запись",
        "macro_play" => "Макрос: воспроизвести",
        "macro_stop" => "Макрос: стоп",
        "quicktools" => "Быстрые инструменты",
        "voice" => "Голосовой режим",
        "shazam" => "Шазам: распознать музыку",
        "voicefx" => "Изменить голос",
        "win_v" => "Win+V",
        _ => "Другое действие",
    }
}

fn clear_registered<R: Runtime>(app: &AppHandle<R>) {
    let list: Vec<Shortcut> = {
        let mut g = REGISTERED.lock().unwrap_or_else(|e| e.into_inner());
        g.drain(..).collect()
    };
    let gs = app.global_shortcut();
    for sc in list {
        let _ = gs.unregister(sc);
    }
}

fn register_action<R: Runtime, F>(
    app: &AppHandle<R>,
    id: &str,
    gesture: &str,
    enabled: bool,
    action: F,
) -> HotkeyStatus
where
    F: Fn(&AppHandle<R>) + Send + Sync + 'static,
{
    let g = gesture.trim();
    if g.is_empty() || !enabled {
        return HotkeyStatus {
            id: id.into(),
            gesture: g.into(),
            active: String::new(),
            ok: true,
            message: "отключено".into(),
        };
    }
    let Some(sc) = parse_gesture(g) else {
        return HotkeyStatus {
            id: id.into(),
            gesture: g.into(),
            active: String::new(),
            ok: false,
            message: "неверный формат сочетания".into(),
        };
    };
    let gs = app.global_shortcut();
    match gs.on_shortcut(sc, move |app, _s, event| {
        if event.state == ShortcutState::Pressed {
            action(app);
        }
    }) {
        Ok(_) => {
            REGISTERED.lock().unwrap_or_else(|e| e.into_inner()).push(sc);
            HotkeyStatus {
                id: id.into(),
                gesture: g.into(),
                active: g.into(),
                ok: true,
                message: "активно".into(),
            }
        }
        Err(_) => HotkeyStatus {
            id: id.into(),
            gesture: g.into(),
            active: String::new(),
            ok: false,
            message: "сочетание занято другой программой или системой".into(),
        },
    }
}

/// Снимает старые и регистрирует все хоткеи из настроек. Возвращает статус каждого.
/// Дубликаты сочетаний между действиями не регистрируются — оба действия получают
/// статус «конфликт», чтобы пользователь видел причину в настройках.
pub fn apply_all<R: Runtime>(app: &AppHandle<R>, settings: &AppSettings) -> Vec<HotkeyStatus> {
    clear_registered(app);

    let items: Vec<(&str, &str, bool)> = vec![
        ("palette", settings.hotkey.as_str(), true),
        ("clipboard", settings.hotkey_clipboard.as_str(), true),
        ("passwords", settings.hotkey_passwords.as_str(), true),
        ("minipanel", settings.hotkey_minipanel.as_str(), true),
        ("topmost", settings.hotkey_topmost.as_str(), true),
        ("screenshot", settings.hotkey_screenshot.as_str(), true),
        ("quicktools", settings.hotkey_quick_tools.as_str(), true),
        ("voice", settings.hotkey_voice.as_str(), true),
        ("shazam", settings.hotkey_shazam.as_str(), true),
        ("voicefx", settings.hotkey_voicefx.as_str(), true),
        ("macro_record", settings.hotkey_macro_record.as_str(), true),
        ("macro_play", settings.hotkey_macro_play.as_str(), true),
        ("macro_stop", settings.hotkey_macro_stop.as_str(), true),
        ("win_v", settings.hotkey_win_v.as_str(), settings.win_v_clipboard),
    ];

    // Поиск конфликтов среди включённых действий.
    let mut conflict_with: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut seen: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (id, gesture, enabled) in &items {
        let g = gesture.trim();
        if g.is_empty() || !*enabled {
            continue;
        }
        if let Some(norm) = normalize_gesture(g) {
            if let Some(prev) = seen.get(&norm) {
                conflict_with.insert((*id).to_string(), action_label(prev).to_string());
                conflict_with.insert(prev.clone(), action_label(id).to_string());
            } else {
                seen.insert(norm, (*id).to_string());
            }
        }
    }

    let mut out = Vec::new();
    for (id, gesture, enabled) in &items {
        if let Some(other) = conflict_with.get(*id) {
            out.push(HotkeyStatus {
                id: (*id).into(),
                gesture: gesture.trim().into(),
                active: String::new(),
                ok: false,
                message: format!("конфликт с действием «{other}»"),
            });
            continue;
        }
        let stat = match *id {
            "palette" => {
                let mut pal = register_action(app, "palette", gesture, *enabled, |app| show_palette(app));
                // Если основное сочетание занято системой/другой программой, пробуем Alt+Space.
                let g = gesture.trim();
                if !pal.ok && !g.is_empty() {
                    let fb_norm = normalize_gesture("Alt+Space");
                    let fb_busy = fb_norm
                        .as_ref()
                        .map(|n| {
                            items.iter().any(|(oid, og, oe)| {
                                *oid != "palette" && *oe && !og.trim().is_empty()
                                    && normalize_gesture(og).as_deref() == Some(n.as_str())
                            })
                        })
                        .unwrap_or(true);
                    if !fb_busy {
                        let fb = register_action(app, "palette", "Alt+Space", true, |app| show_palette(app));
                        if fb.ok {
                            pal = HotkeyStatus {
                                id: "palette".into(),
                                gesture: g.to_string(),
                                active: "Alt+Space".into(),
                                ok: true,
                                message: "основное занято, используется Alt+Space".into(),
                            };
                        }
                    }
                }
                pal
            }
            "clipboard" => register_action(app, "clipboard", gesture, *enabled, |app| show_palette_clip(app)),
            "passwords" => register_action(app, "passwords", gesture, *enabled, |app| show_palette_passwords(app)),
            "minipanel" => register_action(app, "minipanel", gesture, *enabled, |app| {
                crate::shell::panel::toggle(app, None);
            }),
            "topmost" => register_action(app, "topmost", gesture, *enabled, |app| {
                let _ = crate::shell::commands::run(app, "pinwindow");
            }),
            "screenshot" => register_action(app, "screenshot", gesture, *enabled, |app| {
                let _ = crate::shell::commands::run(app, "screenshot");
            }),
            "quicktools" => register_action(app, "quicktools", gesture, *enabled, |app| {
                crate::shell::radial::toggle_quick_tools(app);
            }),
            "voice" => register_action(app, "voice", gesture, *enabled, |app| {
                crate::shell::voice::open(app, true);
            }),
            "shazam" => register_action(app, "shazam", gesture, *enabled, |app| {
                crate::shell::music::shazam_open(app);
            }),
            "voicefx" => register_action(app, "voicefx", gesture, *enabled, |app| {
                crate::shell::voicefx::open(app);
            }),
            "macro_record" => register_action(app, "macro_record", gesture, *enabled, |app| {
                crate::shell::macros::hotkey_toggle_record(app);
            }),
            "macro_play" => register_action(app, "macro_play", gesture, *enabled, |app| {
                crate::shell::macros::hotkey_play_recent(app);
            }),
            "macro_stop" => register_action(app, "macro_stop", gesture, *enabled, |app| {
                crate::shell::macros::hotkey_stop(app);
            }),
            _ => register_action(app, "win_v", gesture, *enabled, |app| show_palette_clip(app)),
        };
        out.push(stat);
    }
    let state = app.state::<Arc<AppState>>().inner().clone();
    for (mid, gesture) in crate::shell::macros::macro_hotkeys(&state) {
        let stat = register_action(app, &format!("macro_exec_{mid}"), &gesture, true, move |app| {
            crate::shell::macros::play_macro_by_id(app, mid);
        });
        out.push(stat);
    }
    out
}

#[tauri::command]
pub fn cmd_hotkeys_apply(app: tauri::AppHandle, state: State<'_, Arc<AppState>>) -> Vec<HotkeyStatus> {
    let s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    apply_all(&app, &s)
}

/// Показывает окно палитры (режим поиска).
pub fn show_palette<R: Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("palette") {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.eval("window.dpPaletteMode && window.dpPaletteMode('search')");
    } else if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Показывает палитру в режиме истории буфера обмена.
pub fn show_palette_clip<R: Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("palette") {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.eval("window.dpPaletteMode && window.dpPaletteMode('clip')");
    } else {
        show_palette(app);
    }
}

/// Показывает палитру в режиме быстрой вставки сохранённого пароля.
pub fn show_palette_passwords<R: Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("palette") {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.eval("window.dpPaletteMode && window.dpPaletteMode('passwords')");
    } else {
        show_palette(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gesture_normalization_detects_conflicts() {
        assert_eq!(normalize_gesture("Ctrl+Shift+V").as_deref(), Some("ctrl+shift+keyv"));
        assert_eq!(normalize_gesture("shift+ctrl+v").as_deref(), Some("ctrl+shift+keyv"));
        assert_eq!(normalize_gesture("Win+V").as_deref(), Some("super+keyv"));
        assert_eq!(normalize_gesture("Super+v").as_deref(), Some("super+keyv"));
        assert!(normalize_gesture("Ctrl+Shift+").is_none());
    }

    #[test]
    fn extended_keys_parse() {
        assert!(parse_gesture("Ctrl+Alt+BracketLeft").is_some());
        assert!(parse_gesture("Ctrl+Shift+ArrowUp").is_some());
        assert!(parse_gesture("Alt+Minus").is_some());
    }
}
