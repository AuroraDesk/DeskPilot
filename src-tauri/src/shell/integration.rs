/// Интеграция с Windows: контекстное меню, URL-протокол deskpilot://, App Paths, SendTo.
/// Всё пишется под HKCU — без прав администратора.
use serde::Serialize;
use winreg::enums::*;
use winreg::RegKey;

const CLASSES: &str = r"Software\Classes";

#[derive(Serialize)]
pub struct IntegrationStatus {
    pub installed: bool,
}

/// Путь к исполняемому файлу текущего процесса.
fn exe_path() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.to_string_lossy().to_string())
}

/// True, когда URL-протокол и оба пункта контекстного меню присутствуют.
pub fn is_installed() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let check = |path: &str| -> bool {
        hkcu.open_subkey_with_flags(format!("{CLASSES}\\{path}"), KEY_READ)
            .is_ok()
    };

    check(r"deskpilot\shell\open\command")
        && check(r"*\shell\DeskPilot")
        && check(r"Directory\shell\DeskPilot")
}

/// Устанавливает интеграцию (URL-протокол, контекстное меню, App Paths, SendTo).
pub fn install() -> bool {
    let Some(exe) = exe_path() else { return false };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let write = |path: &str, value: &str| -> bool {
        match hkcu.open_subkey_with_flags(format!("{CLASSES}\\{path}"), KEY_WRITE | KEY_READ) {
            Ok(k) => k.set_value("", &value).is_ok(),
            Err(_) => match hkcu.create_subkey(format!("{CLASSES}\\{path}")) {
                Ok((k, _)) => k.set_value("", &value).is_ok(),
                Err(_) => false,
            },
        }
    };
    let write_raw = |path: &str, name: &str, value: &str| -> bool {
        match hkcu.open_subkey_with_flags(format!("{CLASSES}\\{path}"), KEY_WRITE | KEY_READ) {
            Ok(k) => k.set_value(name, &value).is_ok(),
            Err(_) => match hkcu.create_subkey(format!("{CLASSES}\\{path}")) {
                Ok((k, _)) => k.set_value(name, &value).is_ok(),
                Err(_) => false,
            },
        }
    };

    // URL-протокол.
    let _ = write_raw(r"deskpilot", "", "DeskPilot");
    let _ = write(&r"deskpilot\DefaultIcon", &format!("\"{exe}\",0"));
    let _ = write(&r"deskpilot\shell\open\command", &format!("\"{exe}\" --url \"%1\""));

    // Контекстное меню: файлы.
    let _ = write_raw(r"*\shell\DeskPilot", "", "Скопировать путь с DeskPilot");
    let _ = write(&r"*\shell\DeskPilot\command", &format!("\"{exe}\" --copy-path \"%1\""));

    // Контекстное меню: папки.
    let _ = write_raw(r"Directory\shell\DeskPilot", "", "Скопировать путь с DeskPilot");
    let _ = write(&r"Directory\shell\DeskPilot\command", &format!("\"{exe}\" --copy-path \"%1\""));

    // Фон папки: открыть палитру.
    let _ = write_raw(r"Directory\Background\shell\DeskPilot", "", "DeskPilot — открыть палитру");
    let _ = write(&r"Directory\Background\shell\DeskPilot\command", &format!("\"{exe}\" --url deskpilot://"));

    // App Paths.
    let _ = write(&r"Applications\DeskPilot.exe\shell\open\command", &format!("\"{exe}\" \"%1\""));

    // SendTo: ярлык.
    let _ = create_sendto_shortcut(&exe);

    // COM shell-расширение (IExplorerCommand) — если DLL лежит рядом с exe.
    let _ = install_shell_ext(&exe);

    is_installed()
}

/// CLSID COM-расширения (совпадает с crates/deskpilot-shell-ext).
const SHELL_EXT_CLSID: &str = "{8F2E7C31-51A4-4B0D-9D3E-2B6A7C1F4E90}";
const SHELL_EXT_DLL: &str = "deskpilot_shell_ext.dll";

/// Регистрирует COM shell-расширение (IExplorerCommand) и путь к exe для него.
fn install_shell_ext(exe: &str) -> bool {
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    else {
        return false;
    };
    let dll = dir.join(SHELL_EXT_DLL);
    if !dll.is_file() {
        return false;
    }
    let dll = dll.to_string_lossy().to_string();

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // Путь к exe, который читает расширение при Invoke.
    if let Ok((k, _)) = hkcu.create_subkey(r"Software\DeskPilot") {
        let _ = k.set_value("ExePath", &exe);
    }

    // CLSID: InprocServer32.
    let inproc = format!(r"{CLASSES}\CLSID\{SHELL_EXT_CLSID}\InprocServer32");
    match hkcu.create_subkey(&inproc) {
        Ok((k, _)) => {
            let _ = k.set_value("", &dll);
            let _ = k.set_value("ThreadingModel", &"Apartment");
        }
        Err(_) => return false,
    }

    // Пункт меню для файлов и папок (IExplorerCommand).
    for target in ["*", "Directory"] {
        let path = format!(r"{CLASSES}\{target}\shellex\ContextMenuHandlers\DeskPilot");
        if let Ok((k, _)) = hkcu.create_subkey(&path) {
            let _ = k.set_value("", &SHELL_EXT_CLSID);
        }
    }

    true
}

/// Удаляет регистрацию COM shell-расширения.
fn uninstall_shell_ext() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(format!(r"{CLASSES}\CLSID\{SHELL_EXT_CLSID}"));
    for target in ["*", "Directory"] {
        let _ = hkcu.delete_subkey_all(format!(
            r"{CLASSES}\{target}\shellex\ContextMenuHandlers\DeskPilot"
        ));
    }
}

/// Удаляет все записи интеграции.
pub fn uninstall() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let paths = [
        r"deskpilot",
        r"*\shell\DeskPilot",
        r"Directory\shell\DeskPilot",
        r"Directory\Background\shell\DeskPilot",
        r"Applications\DeskPilot.exe",
    ];
    for p in paths {
        let _ = hkcu.delete_subkey_all(format!("{CLASSES}\\{p}"));
    }

    remove_sendto_shortcut();
    uninstall_shell_ext();
}

/// Ярлык в папке SendTo (через COM ShellLink — реализация упрощённая: .url вместо .lnk).
fn create_sendto_shortcut(exe: &str) -> bool {
    let send_to = match std::env::var_os("APPDATA") {
        Some(app_data) => {
            let base = std::path::PathBuf::from(&app_data);
            base.join("Microsoft").join("Windows").join("SendTo")
        }
        None => return false,
    };

    // Используем .url (проще COM): открывает execute и передаёт %1.
    let url_path = send_to.join("DeskPilot.url");
    let content = format!(
        "[InternetShortcut]\r\nURL=file:///{exe}\r\nIconFile={exe}\r\nIconIndex=0\r\n"
    );
    std::fs::create_dir_all(&send_to).ok();
    if std::fs::write(&url_path, content).is_ok() { true } else { false }
}

fn remove_sendto_shortcut() {
    if let Some(app_data) = std::env::var_os("APPDATA") {
        let base = std::path::PathBuf::from(&app_data);
        let url_path = base.join("Microsoft").join("Windows").join("SendTo").join("DeskPilot.url");
        let _ = std::fs::remove_file(url_path);
    }
}

#[tauri::command]
pub fn cmd_integration_get() -> IntegrationStatus {
    IntegrationStatus {
        installed: is_installed(),
    }
}

#[tauri::command]
pub fn cmd_integration_set(enabled: bool) -> IntegrationStatus {
    if enabled {
        let ok = install();
        IntegrationStatus { installed: ok }
    } else {
        uninstall();
        IntegrationStatus { installed: false }
    }
}

/// Обработчик команд из CLI/URL, переданных через single-instance: copy-path, search, organize.
#[allow(dead_code)]
pub fn handle_command(kind: &str, payload: Option<&str>) {
    match kind {
        "copy-path" => {
            if let Some(path) = payload {
                // Копирование в буфер обмена выполняется на стороне фронтенда (команда cmd_copy_path).
                let _ = path;
            }
        }
        "search" => {
            let _ = payload;
        }
        "organize" => {
            let _ = payload;
        }
        _ => {}
    }
}

/// Команда, вызываемая фронтендом для копирования пути в буфер обмена.
#[tauri::command]
pub fn cmd_copy_path(path: String) -> Result<(), String> {
    clipboard_write(&path).map_err(|e| e.to_string())
}

/// Пишет текст в буфер обмена Windows через минимальный P/Invoke (OLE clipboard).
fn clipboard_write(text: &str) -> std::io::Result<()> {
    // Простым способом: через `set clipboard` командой PowerShell (не перегружая FFI).
    use std::process::Command;
    let encoded = base64_simple(text);
    let ps = format!(
        "$bytes=[Convert]::FromBase64String('{encoded}');[System.Text.Encoding]::UTF8.GetString($bytes)|Set-Clipboard"
    );
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &ps]);
    crate::shell::hide_console(&mut cmd);
    cmd.output()?;
    Ok(())
}

/// Мини-Base64 для передачи строки в PowerShell.
fn base64_simple(text: &str) -> String {
    use std::fmt::Write;
    let bytes = text.as_bytes();
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let _ = write!(
            out,
            "{}{}{}{}",
            CHARS[(n >> 18 & 63) as usize] as char,
            CHARS[(n >> 12 & 63) as usize] as char,
            if chunk.len() > 1 { CHARS[(n >> 6 & 63) as usize] as char } else { '=' },
            if chunk.len() > 2 { CHARS[(n & 63) as usize] as char } else { '=' },
        );
    }
    out
}