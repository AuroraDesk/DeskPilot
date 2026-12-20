/// Автозапуск через HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
use serde::Serialize;
use winreg::enums::*;
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "DeskPilot";

#[derive(Serialize)]
pub struct AutoStartStatus {
    pub enabled: bool,
}

/// Командная строка автозапуска (с флагом --portable при необходимости).
pub fn build_command_line(is_portable: bool) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.to_string_lossy().to_string();
    if is_portable {
        Some(format!("\"{exe}\" --portable"))
    } else {
        Some(format!("\"{exe}\""))
    }
}

/// Включает/выключает автозапуск. Возвращает true при успехе.
pub fn set_enabled(enabled: bool, is_portable: bool) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let run_key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_WRITE | KEY_READ) {
        Ok(k) => k,
        Err(_) => hkcu.create_subkey(RUN_KEY).map(|(k, _)| k).unwrap_or(hkcu),
    };

    let result = if enabled {
        match build_command_line(is_portable) {
            Some(cmd) => run_key.set_value(VALUE_NAME, &cmd),
            None => return false,
        }
    } else {
        run_key.delete_value(VALUE_NAME)
    };

    result.is_ok()
}

/// Проверяет, включён ли автозапуск.
pub fn is_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        Ok(k) => k.get_value::<String, _>(VALUE_NAME).is_ok(),
        Err(_) => false,
    }
}

#[tauri::command]
pub fn cmd_autostart_get() -> AutoStartStatus {
    AutoStartStatus {
        enabled: is_enabled(),
    }
}

#[tauri::command]
pub fn cmd_autostart_set(enabled: bool, is_portable: bool) -> AutoStartStatus {
    let ok = set_enabled(enabled, is_portable);
    AutoStartStatus {
        enabled: ok && is_enabled(),
    }
}