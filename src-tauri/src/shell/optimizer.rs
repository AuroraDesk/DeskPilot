//! Модуль «Оптимизация ПК»: автозагрузка, расширенная очистка, анализ диска,
//! дубликаты, процессы, задачи/службы, здоровье диска, время загрузки, питание,
//! установленные программы и плановое обслуживание.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

use crate::core::config::AppSettings;
use crate::data::AppState;

fn now_unix() -> i64 {
    crate::core::license::now_unix()
}

#[cfg(windows)]
fn hide_window(cmd: &mut Command) {
    crate::shell::hide_console(cmd);
}

#[cfg(not(windows))]
fn hide_window(_cmd: &mut Command) {}

fn ps_script(script: &str) -> Result<String, String> {
    let full = format!(
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $ErrorActionPreference='SilentlyContinue'; {script}"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &full]);
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| format!("Не удалось запустить PowerShell: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() && stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Ошибка PowerShell: {}", err.trim()));
    }
    Ok(stdout)
}

fn ps_json(script: &str) -> Result<Value, String> {
    let out = ps_script(&format!("& {{ {script} }} | ConvertTo-Json -Depth 6 -Compress"))?;
    if out.trim().is_empty() || out.trim() == "null" {
        return Ok(Value::Null);
    }
    serde_json::from_str(&out).map_err(|e| format!("Некорректный ответ PowerShell: {e}"))
}

fn as_array(v: Value) -> Value {
    match v {
        Value::Null => json!([]),
        Value::Array(a) => Value::Array(a),
        other => json!([other]),
    }
}

// ================= Автозагрузка =================

#[derive(Clone, Serialize, Deserialize)]
struct StartupBackup {
    id: String,
    name: String,
    command: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    backup_path: String,
}

#[derive(Serialize)]
struct StartupItem {
    id: String,
    name: String,
    command: String,
    location: String,
    enabled: bool,
    managed: bool,
}

fn startup_backup_path(state: &AppState) -> PathBuf {
    PathBuf::from(&state.paths.data_directory).join("startup_backup.json")
}

fn load_startup_backup(state: &AppState) -> Vec<StartupBackup> {
    std::fs::read_to_string(startup_backup_path(state))
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<StartupBackup>>(&s).ok())
        .unwrap_or_default()
}

fn save_startup_backup(state: &AppState, list: &[StartupBackup]) -> Result<(), String> {
    let p = startup_backup_path(state);
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let s = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(&p, s).map_err(|e| format!("Не удалось сохранить резервную копию автозагрузки: {e}"))
}

#[cfg(windows)]
fn reg_startup_read(root_is_hkcu: bool, wow64: u32, subkey: &str) -> Vec<(String, String)> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;
    let mut out = Vec::new();
    let root = if root_is_hkcu { RegKey::predef(HKEY_CURRENT_USER) } else { RegKey::predef(HKEY_LOCAL_MACHINE) };
    if let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ | wow64) {
        for (name, val) in key.enum_values().flatten() {
            let s = val.to_string();
            if !s.is_empty() {
                out.push((name, s));
            }
        }
    }
    out
}

#[cfg(windows)]
fn reg_startup_delete(root_is_hkcu: bool, wow64: u32, subkey: &str, name: &str) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
    use winreg::RegKey;
    let root = if root_is_hkcu { RegKey::predef(HKEY_CURRENT_USER) } else { RegKey::predef(HKEY_LOCAL_MACHINE) };
    let key = root
        .open_subkey_with_flags(subkey, KEY_SET_VALUE | wow64)
        .map_err(|e| format!("Нет доступа к разделу автозагрузки (нужны права администратора?): {e}"))?;
    key.delete_value(name).map_err(|e| format!("Не удалось отключить «{name}»: {e}"))
}

#[cfg(windows)]
fn reg_startup_set(root_is_hkcu: bool, wow64: u32, subkey: &str, name: &str, value: &str) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
    use winreg::RegKey;
    let root = if root_is_hkcu { RegKey::predef(HKEY_CURRENT_USER) } else { RegKey::predef(HKEY_LOCAL_MACHINE) };
    let key = root
        .open_subkey_with_flags(subkey, KEY_SET_VALUE | wow64)
        .or_else(|_| root.create_subkey(subkey).map(|(k, _)| k))
        .map_err(|e| format!("Нет доступа к разделу автозагрузки: {e}"))?;
    key.set_value(name, &value.to_string())
        .map_err(|e| format!("Не удалось включить «{name}»: {e}"))
}

#[tauri::command]
pub fn cmd_opt_startup_list(state: State<'_, Arc<AppState>>) -> Value {
    let mut items: Vec<StartupItem> = Vec::new();
    let backup = load_startup_backup(&state);
    let backup_ids: std::collections::HashSet<String> = backup.iter().map(|b| b.id.clone()).collect();

    #[cfg(windows)]
    {
        use winreg::enums::{KEY_WOW64_32KEY, KEY_WOW64_64KEY};
        let run_key = r"Software\Microsoft\Windows\CurrentVersion\Run";
        let once_key = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
        let sources: [(bool, u32, &str, &str); 6] = [
            (true, 0, run_key, "HKCU\\Run"),
            (true, 0, once_key, "HKCU\\RunOnce"),
            (false, KEY_WOW64_64KEY, run_key, "HKLM\\Run"),
            (false, KEY_WOW64_64KEY, once_key, "HKLM\\RunOnce"),
            (false, KEY_WOW64_32KEY, run_key, "HKLM\\Run (32)"),
            (false, KEY_WOW64_32KEY, once_key, "HKLM\\RunOnce (32)"),
        ];
        for (hkcu, wow, subkey, label) in sources {
            for (name, command) in reg_startup_read(hkcu, wow, subkey) {
                let kind = if subkey.ends_with("RunOnce") { "RunOnce" } else { "Run" };
                let root_name = if hkcu { "HKCU" } else if wow == KEY_WOW64_32KEY { "HKLM32" } else { "HKLM" };
                let id = format!("reg:{root_name}:{kind}:{name}");
                if backup_ids.contains(&id) {
                    continue;
                }
                items.push(StartupItem {
                    id,
                    name,
                    command,
                    location: label.to_string(),
                    enabled: true,
                    managed: hkcu,
                });
            }
        }
    }

    // Папки автозапуска
    let folders = [
        std::env::var("APPDATA").ok().map(|p| Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs\Startup")),
        std::env::var("PROGRAMDATA").ok().map(|p| Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs\Startup")),
    ];
    let labels = ["Папка автозапуска (пользователь)", "Папка автозапуска (общая)"];
    for (idx, folder) in folders.iter().enumerate() {
        if let Some(dir) = folder {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if !p.is_file() {
                        continue;
                    }
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.eq_ignore_ascii_case("desktop.ini") {
                        continue;
                    }
                    let id = format!("file:{}:{}", idx, name);
                    if backup_ids.contains(&id) {
                        continue;
                    }
                    items.push(StartupItem {
                        id,
                        name,
                        command: p.to_string_lossy().to_string(),
                        location: labels[idx].to_string(),
                        enabled: true,
                        managed: idx == 0,
                    });
                }
            }
        }
    }

    for b in backup {
        items.push(StartupItem {
            id: b.id,
            name: b.name,
            command: b.command,
            location: "Отключено через DeskPilot".into(),
            enabled: false,
            managed: true,
        });
    }
    json!(items)
}

#[tauri::command]
pub fn cmd_opt_startup_set(state: State<'_, Arc<AppState>>, id: String, enabled: bool) -> Result<Value, String> {
    let mut backup = load_startup_backup(&state);
    if enabled {
        let Some(pos) = backup.iter().position(|b| b.id == id) else {
            return Err("Запись автозагрузки не найдена".into());
        };
        let entry = backup.remove(pos);
        #[cfg(windows)]
        {
            if entry.id.starts_with("file:") {
                let src = PathBuf::from(&entry.backup_path);
                let dst = PathBuf::from(&entry.command);
                if src.exists() {
                    if let Some(parent) = dst.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    std::fs::rename(&src, &dst).map_err(|e| format!("Не удалось вернуть файл автозагрузки: {e}"))?;
                }
            } else if entry.source == "HKCU" {
                if let Some(rest) = entry.id.strip_prefix("reg:HKCU:") {
                    let parts: Vec<&str> = rest.splitn(3, ':').collect();
                    if parts.len() != 3 {
                        return Err("Повреждённая запись автозагрузки".into());
                    }
                    let real_subkey = if parts[0] == "RunOnce" { r"Software\Microsoft\Windows\CurrentVersion\RunOnce" } else { r"Software\Microsoft\Windows\CurrentVersion\Run" };
                    reg_startup_set(true, 0, real_subkey, parts[1], &entry.command)?;
                }
            } else {
                return Err("Для включения записи HKLM нужны права администратора".into());
            }
        }
        save_startup_backup(&state, &backup)?;
    } else {
        if backup.iter().any(|b| b.id == id) {
            return Err("Запись уже отключена".into());
        }
        #[cfg(windows)]
        {
            if let Some(rest) = id.strip_prefix("reg:") {
                let parts: Vec<&str> = rest.splitn(3, ':').collect();
                if parts.len() != 3 {
                    return Err("Некорректный идентификатор записи".into());
                }
                let root = parts[0];
                let is_once = parts[1] == "RunOnce";
                let name = parts[2].to_string();
                let subkey = if is_once { r"Software\Microsoft\Windows\CurrentVersion\RunOnce" } else { r"Software\Microsoft\Windows\CurrentVersion\Run" };
                let hkcu = root == "HKCU";
                let wow = if root == "HKLM32" { winreg::enums::KEY_WOW64_32KEY } else { winreg::enums::KEY_WOW64_64KEY };
                let entries = reg_startup_read(hkcu, if hkcu { 0 } else { wow }, subkey);
                let Some((_, command)) = entries.into_iter().find(|(n, _)| *n == name) else {
                    return Err("Запись автозагрузки не найдена".into());
                };
                reg_startup_delete(hkcu, if hkcu { 0 } else { wow }, subkey, &name)?;
                backup.push(StartupBackup {
                    id: id.clone(),
                    name,
                    command,
                    source: root.to_string(),
                    backup_path: String::new(),
                });
            } else if let Some(rest) = id.strip_prefix("file:") {
                let parts: Vec<&str> = rest.splitn(2, ':').collect();
                if parts.len() != 2 {
                    return Err("Некорректный идентификатор файла".into());
                }
                let idx: usize = parts[0].parse().unwrap_or(1);
                let folder = if idx == 0 {
                    std::env::var("APPDATA").ok().map(|p| Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
                } else {
                    std::env::var("PROGRAMDATA").ok().map(|p| Path::new(&p).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
                };
                let Some(folder) = folder else { return Err("Папка автозапуска не найдена".into()) };
                let src = folder.join(parts[1]);
                if !src.is_file() {
                    return Err("Файл автозагрузки не найден".into());
                }
                let backup_dir = PathBuf::from(&state.paths.data_directory).join("startup_disabled");
                std::fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
                let dst = backup_dir.join(format!("{}_{}", idx, parts[1]));
                std::fs::rename(&src, &dst).map_err(|e| format!("Не удалось отключить файл автозагрузки: {e}"))?;
                backup.push(StartupBackup {
                    id: id.clone(),
                    name: parts[1].to_string(),
                    command: src.to_string_lossy().to_string(),
                    source: "file".into(),
                    backup_path: dst.to_string_lossy().to_string(),
                });
            } else {
                return Err("Неизвестный тип записи автозагрузки".into());
            }
        }
        save_startup_backup(&state, &backup)?;
    }
    Ok(cmd_opt_startup_list(state))
}

#[cfg(windows)]
fn pick_startup_app() -> Result<String, String> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; $d.Title='Выберите приложение для автозагрузки'; $d.Filter='Приложения (*.exe;*.lnk)|*.exe;*.lnk|Все файлы (*.*)|*.*'; if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){[Console]::Out.Write($d.FileName)}";
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-STA", "-Command", script]);
    hide_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось открыть диалог выбора: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        Err("Выбор отменён".into())
    } else {
        Ok(text)
    }
}

#[tauri::command]
pub async fn cmd_opt_startup_pick() -> Result<String, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(pick_startup_app)
            .await
            .map_err(|e| format!("Ошибка диалога выбора: {e}"))?
    }
    #[cfg(not(windows))]
    {
        Err("Выбор приложения поддерживается только в Windows".into())
    }
}

/// Добавляет пользовательское приложение в автозагрузку текущего пользователя:
/// `.exe` — через HKCU\...\Run, ярлык `.lnk` — копией в папку автозапуска.
#[tauri::command]
pub fn cmd_opt_startup_add(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<Value, String> {
    let raw = path.trim().trim_matches('"').trim();
    if raw.is_empty() {
        return Err("Укажите путь к приложению (.exe или .lnk)".into());
    }
    let p = PathBuf::from(raw);
    if !p.is_file() {
        return Err(format!("Файл не найден: {}", p.display()));
    }
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    #[cfg(windows)]
    {
        if ext == "lnk" {
            let folder = std::env::var("APPDATA")
                .ok()
                .map(|d| Path::new(&d).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
                .ok_or_else(|| "Не найдена папка автозапуска пользователя".to_string())?;
            std::fs::create_dir_all(&folder)
                .map_err(|e| format!("Не удалось открыть папку автозапуска: {e}"))?;
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| "Некорректное имя ярлыка".to_string())?
                .to_string();
            let dst = folder.join(&name);
            if dst.exists() {
                return Err(format!(
                    "В автозагрузке уже есть файл «{name}». Удалите или переименуйте его."
                ));
            }
            std::fs::copy(&p, &dst)
                .map_err(|e| format!("Не удалось скопировать ярлык в автозагрузку: {e}"))?;
            return Ok(cmd_opt_startup_list(state));
        }
        if ext != "exe" {
            return Err("Выберите приложение .exe или ярлык .lnk".into());
        }

        let run_key = r"Software\Microsoft\Windows\CurrentVersion\Run";
        let existing = reg_startup_read(true, 0, run_key);
        let target = p.to_string_lossy().trim().trim_matches('"').to_string();
        for (n, cmd) in &existing {
            let c = cmd.trim().trim_matches('"');
            if c.eq_ignore_ascii_case(&target) {
                return Err(format!("Это приложение уже есть в автозагрузке («{n}»)."));
            }
        }

        let mut name = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Приложение")
            .trim()
            .to_string();
        if name.is_empty() {
            name = "Приложение".into();
        }
        let names_lower: std::collections::HashSet<String> =
            existing.iter().map(|(n, _)| n.to_lowercase()).collect();
        if names_lower.contains(&name.to_lowercase()) {
            let mut i = 2usize;
            loop {
                let cand = format!("{name} ({i})");
                if !names_lower.contains(&cand.to_lowercase()) {
                    name = cand;
                    break;
                }
                i += 1;
            }
        }
        let command = format!("\"{target}\"");
        reg_startup_set(true, 0, run_key, &name, &command)?;
        Ok(cmd_opt_startup_list(state))
    }
    #[cfg(not(windows))]
    {
        let _ = ext;
        Err("Автозагрузка поддерживается только в Windows".into())
    }
}

// ================= Очистка =================

struct CleanCat {
    id: &'static str,
    name: &'static str,
    paths: Vec<PathBuf>,
    prefix: Option<&'static str>,
    recursive: bool,
}

fn push_env_path(paths: &mut Vec<PathBuf>, var: &str, suffix: &str) {
    if let Ok(base) = std::env::var(var) {
        let p = Path::new(&base).join(suffix);
        if p.exists() && !paths.contains(&p) {
            paths.push(p);
        }
    }
}

fn push_existing(paths: &mut Vec<PathBuf>, p: PathBuf) {
    if p.is_dir() && !paths.iter().any(|x| x == &p) {
        paths.push(p);
    }
}

/// Добавляет кэши Chromium-браузера (Edge, Chrome, Яндекс, Brave, Vivaldi, Opera):
/// все профили (`Default`, `Profile N`, …), а не только Default.
fn push_chromium_caches(paths: &mut Vec<PathBuf>, base: &Path) {
    let cache_dirs = [
        "Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache",
        "DawnWebGPUCache", "GrShaderCache", "ShaderCache",
    ];
    let mut profiles: Vec<PathBuf> = Vec::new();
    push_existing(&mut profiles, base.join("Default"));
    if let Ok(rd) = std::fs::read_dir(base) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("Profile ") || n == "Guest Profile" || n == "System Profile" {
                push_existing(&mut profiles, e.path());
            }
        }
    }
    for prof in profiles {
        for c in cache_dirs {
            push_existing(paths, prof.join(c));
        }
        push_existing(paths, prof.join("Service Worker").join("CacheStorage"));
    }
    // Opera и подобные хранят кэш прямо в корне профиля.
    for c in cache_dirs {
        push_existing(paths, base.join(c));
    }
}

fn cleanup_categories() -> Vec<CleanCat> {
    let mut temp_paths = Vec::new();
    push_env_path(&mut temp_paths, "TEMP", "");
    push_env_path(&mut temp_paths, "TMP", "");
    push_env_path(&mut temp_paths, "LOCALAPPDATA", "Temp");
    if let Ok(home) = std::env::var("USERPROFILE") {
        push_existing(&mut temp_paths, Path::new(&home).join(r"AppData\Local\Temp"));
    }

    let mut crash = Vec::new();
    push_env_path(&mut crash, "LOCALAPPDATA", r"CrashDumps");

    let mut wer = Vec::new();
    push_env_path(&mut wer, "LOCALAPPDATA", r"Microsoft\Windows\WER\ReportArchive");
    push_env_path(&mut wer, "LOCALAPPDATA", r"Microsoft\Windows\WER\ReportQueue");

    let mut thumbs = Vec::new();
    push_env_path(&mut thumbs, "LOCALAPPDATA", r"Microsoft\Windows\Explorer");

    let mut browser = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let base = Path::new(&local);
        push_chromium_caches(&mut browser, &base.join(r"Microsoft\Edge\User Data"));
        push_chromium_caches(&mut browser, &base.join(r"Google\Chrome\User Data"));
        push_chromium_caches(&mut browser, &base.join(r"Yandex\YandexBrowser\User Data"));
        push_chromium_caches(&mut browser, &base.join(r"BraveSoftware\Brave-Browser\User Data"));
        push_chromium_caches(&mut browser, &base.join(r"Vivaldi\User Data"));
        push_chromium_caches(&mut browser, &base.join(r"Chromium\User Data"));
        push_chromium_caches(&mut browser, &base.join(r"Opera Software\Opera Stable"));
        // Firefox: кэш каждого профиля в LocalAppData\Mozilla\Firefox\Profiles\*\cache2
        let ff_profiles = base.join(r"Mozilla\Firefox\Profiles");
        if let Ok(rd) = std::fs::read_dir(&ff_profiles) {
            for e in rd.flatten() {
                push_existing(&mut browser, e.path().join("cache2"));
                push_existing(&mut browser, e.path().join("startupCache"));
            }
        }
    }

    let mut win = Vec::new();
    for p in [r"C:\Windows\Temp", r"C:\Windows\SoftwareDistribution\Download"] {
        let pb = PathBuf::from(p);
        if pb.exists() {
            win.push(pb);
        }
    }

    vec![
        CleanCat { id: "temp", name: "Временные файлы пользователя", paths: temp_paths, prefix: None, recursive: true },
        CleanCat { id: "crash", name: "Дампы ошибок", paths: crash, prefix: None, recursive: true },
        CleanCat { id: "wer", name: "Отчёты об ошибках Windows", paths: wer, prefix: None, recursive: true },
        CleanCat { id: "thumbs", name: "Кэш миниатюр", paths: thumbs, prefix: Some("thumbcache_"), recursive: false },
        CleanCat { id: "browser", name: "Кэш браузеров (Edge, Chrome, Яндекс и др.)", paths: browser, prefix: None, recursive: true },
        CleanCat { id: "win", name: "Временные файлы Windows / Windows Update (нужны права)", paths: win, prefix: None, recursive: true },
    ]
}

fn scan_path_files(p: &Path, prefix: Option<&str>, recursive: bool, count: &mut u64, bytes: &mut u64) {
    let Ok(meta) = std::fs::symlink_metadata(p) else { return };
    if meta.file_type().is_symlink() {
        return;
    }
    if meta.is_file() {
        if let Some(pre) = prefix {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !name.starts_with(pre) {
                return;
            }
        }
        *count += 1;
        *bytes += meta.len();
        return;
    }
    if !meta.is_dir() {
        return;
    }
    // Для категории с префиксом (кэш миниатюр) просматриваем файлы прямо в папке.
    if !recursive && prefix.is_none() {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let cp = e.path();
            let Ok(cm) = std::fs::symlink_metadata(&cp) else { continue };
            if cm.file_type().is_symlink() {
                continue;
            }
            if cm.is_dir() {
                if recursive {
                    scan_path_files(&cp, prefix, true, count, bytes);
                }
            } else if cm.is_file() {
                scan_path_files(&cp, prefix, false, count, bytes);
            }
        }
    }
}

fn remove_file_force(p: &Path) -> bool {
    if std::fs::remove_file(p).is_ok() {
        return true;
    }
    if let Ok(meta) = std::fs::metadata(p) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(p, perms);
        }
    }
    std::fs::remove_file(p).is_ok()
}

fn delete_path_files(p: &Path, prefix: Option<&str>, recursive: bool, removed: &mut u64, freed: &mut u64, skipped: &mut u64) {
    let Ok(meta) = std::fs::symlink_metadata(p) else { return };
    if meta.file_type().is_symlink() {
        *skipped += 1;
        return;
    }
    if meta.is_file() {
        if let Some(pre) = prefix {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !name.starts_with(pre) {
                return;
            }
        }
        if remove_file_force(p) {
            *removed += 1;
            *freed += meta.len();
        } else {
            *skipped += 1;
        }
        return;
    }
    if !meta.is_dir() {
        return;
    }
    if !recursive && prefix.is_none() {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let cp = e.path();
            let Ok(cm) = std::fs::symlink_metadata(&cp) else { continue };
            if cm.file_type().is_symlink() {
                *skipped += 1;
                continue;
            }
            if cm.is_dir() {
                if recursive {
                    delete_path_files(&cp, prefix, true, removed, freed, skipped);
                    let _ = std::fs::remove_dir(&cp);
                }
            } else if cm.is_file() {
                delete_path_files(&cp, prefix, false, removed, freed, skipped);
            }
        }
    }
}

fn recycle_bin_info() -> (u64, u64) {
    let script = r#"$shell = New-Object -ComObject Shell.Application; $bin = $shell.Namespace(10); $c = 0; $s = 0; if ($bin) { foreach ($i in $bin.Items()) { $c++; try { $s += $i.Size } catch {} } }; [pscustomobject]@{Count=$c; Size=$s}"#;
    let Ok(v) = ps_json(script) else { return (0, 0) };
    (
        v.get("Size").and_then(|x| x.as_u64()).unwrap_or(0),
        v.get("Count").and_then(|x| x.as_u64()).unwrap_or(0),
    )
}

fn cleanup_scan_blocking() -> Value {
    let mut out = Vec::new();
    for cat in cleanup_categories() {
        let mut files = 0u64;
        let mut bytes = 0u64;
        for p in &cat.paths {
            scan_path_files(p, cat.prefix, cat.recursive, &mut files, &mut bytes);
        }
        if files > 0 || !cat.paths.is_empty() {
            out.push(json!({
                "id": cat.id, "name": cat.name, "bytes": bytes, "files": files,
                "paths": cat.paths.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>()
            }));
        }
    }
    let (rb_bytes, rb_files) = recycle_bin_info();
    out.push(json!({ "id": "recycle", "name": "Корзина", "bytes": rb_bytes, "files": rb_files, "paths": [] }));
    json!(out)
}

#[tauri::command]
pub async fn cmd_opt_cleanup_scan() -> Value {
    tauri::async_runtime::spawn_blocking(cleanup_scan_blocking)
        .await
        .unwrap_or_else(|_| json!([]))
}

fn cleanup_apply_blocking(categories: Vec<String>) -> Value {
    let cats = cleanup_categories();
    let mut removed = 0u64;
    let mut freed = 0u64;
    let mut skipped = 0u64;
    let mut done_cleanup = Vec::new();
    let mut errors = Vec::new();
    for id in &categories {
        if id == "recycle" {
            match ps_script("Clear-RecycleBin -Force -Confirm:$false -ErrorAction SilentlyContinue") {
                Ok(_) => done_cleanup.push("recycle".to_string()),
                Err(e) => errors.push(e),
            }
            continue;
        }
        let Some(cat) = cats.iter().find(|c| c.id == id.as_str()) else { continue };
        for p in &cat.paths {
            delete_path_files(p, cat.prefix, cat.recursive, &mut removed, &mut freed, &mut skipped);
        }
        done_cleanup.push(cat.id.to_string());
    }
    json!({ "removed": removed, "freed_bytes": freed, "skipped": skipped, "categories": done_cleanup, "errors": errors })
}

#[tauri::command]
pub async fn cmd_opt_cleanup_apply(categories: Vec<String>) -> Value {
    tauri::async_runtime::spawn_blocking(move || cleanup_apply_blocking(categories))
        .await
        .unwrap_or_else(|e| json!({ "removed": 0, "freed_bytes": 0, "skipped": 0, "categories": [], "errors": [e.to_string()] }))
}

// ================= Анализ диска =================

fn disk_scan_dir(root: &Path, depth: usize, max_depth: usize, total: &mut u64, files: &mut Vec<(u64, String)>, child_sizes: &mut HashMap<String, u64>, top_children: bool) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if depth < max_depth {
                let before = *total;
                disk_scan_dir(&e.path(), depth + 1, max_depth, total, files, child_sizes, false);
                if top_children {
                    let delta = *total - before;
                    *child_sizes.entry(e.file_name().to_string_lossy().to_string()).or_insert(0) += delta;
                }
            }
        } else if meta.is_file() {
            let len = meta.len();
            *total += len;
            files.push((len, e.path().to_string_lossy().to_string()));
            if top_children {
                *child_sizes.entry(e.path().parent().and_then(|p| p.strip_prefix(root).ok()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default()).or_insert(0) += len;
            }
        }
    }
}

#[tauri::command]
pub async fn cmd_opt_disk_scan(root: Option<String>) -> Result<Value, String> {
    let root = root.unwrap_or_else(|| "C:\\".to_string());
    let root_path = PathBuf::from(root.trim());
    if !root_path.is_dir() {
        return Err("Папка или диск не найдены".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut total = 0u64;
        let mut files: Vec<(u64, String)> = Vec::new();
        let mut children: HashMap<String, u64> = HashMap::new();
        disk_scan_dir(&root_path, 0, 12, &mut total, &mut files, &mut children, true);
        files.sort_by(|a, b| b.0.cmp(&a.0));
        let mut top_children: Vec<(String, u64)> = children.into_iter().collect();
        top_children.sort_by(|a, b| b.1.cmp(&a.1));
        json!({
            "root": root_path.to_string_lossy().to_string(),
            "total_bytes": total,
            "top_folders": top_children.into_iter().take(12).map(|(n, s)| json!({"name": n, "bytes": s})).collect::<Vec<_>>(),
            "largest_files": files.into_iter().take(25).map(|(s, p)| json!({"size": s, "path": p})).collect::<Vec<_>>(),
        })
    })
    .await
    .map_err(|e| format!("Ошибка сканирования: {e}"))
}

#[tauri::command]
pub fn cmd_opt_drives() -> Value {
    let mut drives = Vec::new();
    for letter in b'C'..=b'Z' {
        let p = format!("{}:\\", letter as char);
        let path = PathBuf::from(&p);
        if path.exists() {
            drives.push(p);
        }
    }
    if drives.is_empty() {
        drives.push("C:\\".into());
    }
    json!(drives)
}

// ================= Дубликаты =================

fn sha256_file(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn collect_files_for_dupes(dir: &Path, min_size: u64, out: &mut HashMap<u64, Vec<PathBuf>>, limit: usize) {
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0usize;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if !matches!(name.as_str(), "$recycle.bin" | "windows" | "program files" | "program files (x86)" | "appdata" | "node_modules" | ".git") {
                    stack.push(e.path());
                }
            } else if meta.is_file() && meta.len() >= min_size {
                seen += 1;
                if seen > limit {
                    return;
                }
                out.entry(meta.len()).or_default().push(e.path());
            }
        }
    }
}

#[tauri::command]
pub async fn cmd_opt_duplicates_scan(root: Option<String>, min_kb: Option<u64>) -> Result<Value, String> {
    let root = root.unwrap_or_else(|| {
        std::env::var("USERPROFILE").map(|p| Path::new(&p).join("Downloads").to_string_lossy().to_string()).unwrap_or_else(|_| "C:\\".into())
    });
    let min_size = min_kb.unwrap_or(100).max(1) * 1024;
    let root_path = PathBuf::from(root.trim());
    if !root_path.is_dir() {
        return Err("Папка для поиска дубликатов не найдена".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        collect_files_for_dupes(&root_path, min_size, &mut by_size, 80_000);
        let mut by_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for (_size, paths) in by_size.into_iter().filter(|(_, v)| v.len() > 1) {
            for p in paths {
                if let Some(h) = sha256_file(&p) {
                    by_hash.entry(h).or_default().push(p);
                }
            }
        }
        let mut groups: Vec<(u64, String, Vec<String>)> = by_hash
            .into_iter()
            .filter(|(_, v)| v.len() > 1)
            .map(|(h, paths)| {
                let size = paths.first().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0);
                (size, h, paths.into_iter().map(|p| p.to_string_lossy().to_string()).collect())
            })
            .collect();
        groups.sort_by(|a, b| (b.0 * (b.2.len() as u64 - 1)).cmp(&(a.0 * (a.2.len() as u64 - 1))));
        let wasted: u64 = groups.iter().map(|g| g.0 * (g.2.len() as u64 - 1)).sum();
        json!({
            "root": root_path.to_string_lossy().to_string(),
            "total_wasted": wasted,
            "groups": groups.into_iter().take(60).map(|(size, hash, files)| json!({"size": size, "hash": hash, "files": files})).collect::<Vec<_>>(),
        })
    })
    .await
    .map_err(|e| format!("Ошибка поиска дубликатов: {e}"))
}

#[tauri::command]
pub fn cmd_opt_duplicates_delete(paths: Vec<String>) -> Value {
    let items: Vec<String> = paths
        .into_iter()
        .filter(|p| Path::new(p).is_file())
        .take(2000)
        .map(|p| format!("'{}'", p.replace('\'', "''")))
        .collect();
    if items.is_empty() {
        return json!({ "deleted": 0, "errors": ["Нет файлов для удаления"] });
    }
    let script = format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; $ok=0; $err=@(); foreach($p in @({})) {{ try {{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($p,'OnlyErrorDialogs','SendToRecycleBin'); $ok++ }} catch {{ $err += $p }} }}; [pscustomobject]@{{Deleted=$ok; Errors=$err.Count}}",
        items.join(",")
    );
    match ps_json(&script) {
        Ok(v) => json!({ "deleted": v.get("Deleted").and_then(|x| x.as_u64()).unwrap_or(0), "errors": [] }),
        Err(e) => json!({ "deleted": 0, "errors": [e] }),
    }
}

// ================= Процессы, задачи, службы, диск, загрузка, питание =================

#[tauri::command]
pub async fn cmd_opt_processes() -> Result<Value, String> {
    let v = tauri::async_runtime::spawn_blocking(|| {
        ps_json("Get-Process | Sort-Object CPU -Descending | Select-Object -First 40 Id,ProcessName,@{n='CpuSec';e={[math]::Round($_.CPU,1)}},@{n='WorkingSetMB';e={[math]::Round($_.WorkingSet64/1MB,1)}}")
    })
    .await
    .map_err(|e| format!("Ошибка монитора процессов: {e}"))??;
    Ok(as_array(v))
}

#[tauri::command]
pub fn cmd_opt_process_kill(pid: u32) -> Result<Value, String> {
    if pid <= 4 {
        return Err("Системный процесс защищён".into());
    }
    if pid == std::process::id() {
        return Err("Нельзя завершить само приложение DeskPilot".into());
    }
    let mut cmd = Command::new("taskkill.exe");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
    hide_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить taskkill: {e}"))?;
    if out.status.success() {
        return Ok(json!({ "ok": true }));
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let msg = if !err.is_empty() { err } else { stdout };
    Err(format!(
        "Не удалось завершить процесс {pid}: {}",
        if msg.is_empty() { "возможно, нужны права администратора".to_string() } else { msg }
    ))
}

#[tauri::command]
pub fn cmd_opt_autostart_analysis() -> Value {
    let tasks = ps_json("Get-ScheduledTask | Where-Object { $_.State -ne 'Disabled' -and $_.TaskPath -notlike '\\Microsoft\\*' } | Select-Object -First 80 TaskName,TaskPath,State").map(as_array).unwrap_or(json!([]));
    let services = ps_json("Get-CimInstance Win32_Service | Where-Object { $_.StartMode -eq 'Auto' -and $_.PathName -and $_.PathName -notlike '*\\Windows\\System32*' } | Select-Object -First 80 Name,DisplayName,State").map(as_array).unwrap_or(json!([]));
    json!({ "tasks": tasks, "services": services })
}

#[tauri::command]
pub fn cmd_opt_disk_health() -> Value {
    let v = ps_json(r#"
$vols = @(Get-Volume | Where-Object DriveLetter | ForEach-Object { [pscustomobject]@{ Drive=$_.DriveLetter; Label=$_.FileSystemLabel; FS=$_.FileSystem; SizeGB=[math]::Round($_.Size/1GB,1); FreeGB=[math]::Round($_.SizeRemaining/1GB,1); Health=$_.HealthStatus } });
$disks = @(Get-PhysicalDisk | ForEach-Object { [pscustomobject]@{ Name=$_.FriendlyName; Media=$_.MediaType; SizeGB=[math]::Round($_.Size/1GB,1); Health=$_.HealthStatus; Status=$_.OperationalStatus } });
$pf = @(Get-CimInstance Win32_PageFileUsage | ForEach-Object { [pscustomobject]@{ Name=$_.Name; AllocatedMB=$_.AllocatedBaseSize; CurrentMB=$_.CurrentUsage } });
$trim = (& fsutil behavior query DisableDeleteNotify) -join "`n";
[pscustomobject]@{ Volumes=$vols; Disks=$disks; PageFile=$pf; Trim=$trim }
"#).unwrap_or(Value::Null);
    json!({
        "volumes": as_array(v.get("Volumes").cloned().unwrap_or(Value::Null)),
        "disks": as_array(v.get("Disks").cloned().unwrap_or(Value::Null)),
        "pagefile": as_array(v.get("PageFile").cloned().unwrap_or(Value::Null)),
        "trim": v.get("Trim").cloned().unwrap_or(json!("")),
    })
}

#[tauri::command]
pub fn cmd_opt_boot_report() -> Value {
    let v = ps_json(r#"
$os = Get-CimInstance Win32_OperatingSystem;
$events = @();
try { $events = @(Get-WinEvent -FilterHashtable @{LogName='Microsoft-Windows-Diagnostics-Performance/Operational'; Id=100} -MaxEvents 5 -ErrorAction Stop | ForEach-Object { [pscustomobject]@{ Time=$_.TimeCreated; Message=($_.Message -replace "`r?`n", ' ') } }) } catch {}
[pscustomobject]@{ LastBoot=$os.LastBootUpTime; UptimeMinutes=[math]::Round(((Get-Date)-$os.LastBootUpTime).TotalMinutes); Events=$events }
"#).unwrap_or(Value::Null);
    json!({
        "last_boot": v.get("LastBoot").cloned().unwrap_or(Value::Null),
        "uptime_minutes": v.get("UptimeMinutes").cloned().unwrap_or(Value::Null),
        "events": as_array(v.get("Events").cloned().unwrap_or(Value::Null)),
    })
}

/// Список схем питания Windows: (GUID, имя, активна).
fn power_plans_list() -> Vec<(String, String, bool)> {
    let arr = ps_json(r#"
@(Get-CimInstance -Namespace root\cimv2\power -ClassName Win32_PowerPlan | ForEach-Object {
  $guid = '';
  if ($_.InstanceID -match '\{([0-9a-fA-F-]+)\}') { $guid = $Matches[1] }
  [pscustomobject]@{ Guid=$guid; Name=$_.ElementName; Active=[bool]$_.IsActive }
})
"#).map(as_array).unwrap_or(json!([]));
    let mut out = Vec::new();
    if let Some(list) = arr.as_array() {
        for v in list {
            let guid = v.get("Guid").and_then(|g| g.as_str()).unwrap_or("").to_string();
            let name = v.get("Name").and_then(|g| g.as_str()).unwrap_or("").to_string();
            let active = v.get("Active").and_then(|g| g.as_bool()).unwrap_or(false);
            if !guid.is_empty() {
                out.push((guid, name, active));
            }
        }
    }
    out
}

fn read_visual_state() -> (bool, bool) {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let animations = hkcu.open_subkey_with_flags(r"Control Panel\Desktop\WindowMetrics", KEY_READ).ok()
            .and_then(|key| key.get_value::<String, _>("MinAnimate").ok())
            .map(|v| v.trim() != "0").unwrap_or(true);
        let transparency = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", KEY_READ).ok()
            .and_then(|key| key.get_value::<u32, _>("EnableTransparency").ok())
            .map(|v| v != 0).unwrap_or(true);
        (animations, transparency)
    }
    #[cfg(not(windows))]
    {
        (true, true)
    }
}

fn write_visual_state(animations: Option<bool>, transparency: Option<bool>) {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Some(a) = animations {
            if let Ok(key) = hkcu.open_subkey_with_flags(r"Control Panel\Desktop\WindowMetrics", KEY_WRITE) {
                let v = if a { "1" } else { "0" };
                let _ = key.set_value("MinAnimate", &v.to_string());
            }
            if let Ok(key) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects", KEY_WRITE) {
                let fx: u32 = if a { 3 } else { 2 };
                let _ = key.set_value("VisualFXSetting", &fx);
            }
        }
        if let Some(t) = transparency {
            if let Ok(key) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", KEY_WRITE) {
                let _ = key.set_value("EnableTransparency", &(if t { 1u32 } else { 0u32 }));
            }
        }
        let mut cmd = Command::new("rundll32.exe");
        cmd.args(["user32.dll,UpdatePerUserSystemParameters"]);
        hide_window(&mut cmd);
        let _ = cmd.spawn();
    }
    #[cfg(not(windows))]
    let _ = (animations, transparency);
}

fn apply_power_plan_guid(guid: &str) -> Result<(), String> {
    let g = guid.trim().trim_matches(['{', '}']);
    if g.len() != 36 || !g.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err("Некорректный идентификатор схемы питания".into());
    }
    let mut cmd = Command::new("powercfg");
    cmd.args(["/setactive", g]);
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| format!("Не удалось переключить схему питания: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn cmd_opt_power_info() -> Value {
    let plans: Vec<Value> = power_plans_list()
        .into_iter()
        .map(|(guid, name, active)| json!({ "Guid": guid, "Name": name, "Active": active }))
        .collect();
    let (animations, transparency) = read_visual_state();
    json!({ "plans": plans, "animations": animations, "transparency": transparency })
}

#[tauri::command]
pub fn cmd_opt_power_set(guid: String) -> Result<Value, String> {
    apply_power_plan_guid(&guid)?;
    Ok(json!({ "ok": true }))
}

#[tauri::command]
pub fn cmd_opt_visual_set(animations: Option<bool>, transparency: Option<bool>) -> Result<Value, String> {
    write_visual_state(animations, transparency);
    Ok(json!({ "ok": true }))
}

// ================= Профили оптимизации =================

#[derive(Clone, Serialize, Deserialize)]
struct ProfileBackup {
    /// Какой профиль применён последним (game | eco | balanced).
    applied: String,
    saved_at: i64,
    /// Состояние до первого применения профиля — для отката.
    power_guid: String,
    power_name: String,
    animations: bool,
    transparency: bool,
}

fn profile_backup_path(state: &AppState) -> PathBuf {
    PathBuf::from(&state.paths.data_directory).join("optimization_profile_backup.json")
}

fn load_profile_backup(state: &AppState) -> Option<ProfileBackup> {
    std::fs::read_to_string(profile_backup_path(state))
        .ok()
        .and_then(|t| serde_json::from_str::<ProfileBackup>(&t).ok())
}

fn save_profile_backup(state: &AppState, b: &ProfileBackup) -> Result<(), String> {
    let text = serde_json::to_string_pretty(b).map_err(|e| e.to_string())?;
    std::fs::write(profile_backup_path(state), text).map_err(|e| format!("Не удалось сохранить резервную копию профиля: {e}"))
}

fn profile_label(id: &str) -> &'static str {
    match id {
        "game" => "Игровой",
        "eco" => "Энергосбережение",
        "balanced" => "Сбалансированный",
        _ => "",
    }
}

fn pick_plan_for_profile(plans: &[(String, String, bool)], profile: &str) -> Option<(String, String)> {
    let keys: &[&str] = match profile {
        "game" => &["high performance", "высокая производительность", "ultimate", "максимальная производительность"],
        "eco" => &["power saver", "энергосбережение"],
        "balanced" => &["balanced", "сбалансирован"],
        _ => return None,
    };
    for (g, n, _) in plans {
        let ln = n.to_lowercase();
        if keys.iter().any(|k| ln.contains(k)) {
            return Some((g.clone(), n.clone()));
        }
    }
    // Стандартные GUID схем Windows, если имя локализовано нестандартно.
    let fallback = match profile {
        "game" => "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
        "eco" => "a1841308-3541-4fab-bc81-f71556f20b4a",
        "balanced" => "381b4222-f694-41f0-9685-ff5bb260df2e",
        _ => "",
    };
    plans
        .iter()
        .find(|(g, _, _)| g.eq_ignore_ascii_case(fallback))
        .map(|(g, n, _)| (g.clone(), n.clone()))
}

fn profile_status(state: &AppState) -> Value {
    let plans = power_plans_list();
    let active = plans.iter().find(|(_, _, a)| *a).cloned();
    let (animations, transparency) = read_visual_state();
    let backup = load_profile_backup(state);
    json!({
        "applied": backup.as_ref().map(|b| b.applied.clone()).unwrap_or_default(),
        "applied_label": backup.as_ref().map(|b| profile_label(&b.applied).to_string()).unwrap_or_default(),
        "can_rollback": backup.is_some(),
        "saved_at": backup.as_ref().map(|b| b.saved_at).unwrap_or(0),
        "saved_power_name": backup.as_ref().map(|b| b.power_name.clone()).unwrap_or_default(),
        "saved_animations": backup.as_ref().map(|b| b.animations).unwrap_or(animations),
        "saved_transparency": backup.as_ref().map(|b| b.transparency).unwrap_or(transparency),
        "current_power_name": active.as_ref().map(|(_, n, _)| n.clone()).unwrap_or_default(),
        "current_power_guid": active.as_ref().map(|(g, _, _)| g.clone()).unwrap_or_default(),
        "animations": animations,
        "transparency": transparency,
    })
}

#[tauri::command]
pub fn cmd_opt_profile_status(state: State<'_, Arc<AppState>>) -> Value {
    profile_status(state.inner())
}

#[tauri::command]
pub fn cmd_opt_profile_apply(state: State<'_, Arc<AppState>>, profile: String) -> Result<Value, String> {
    let st = state.inner();
    let profile = profile.trim().to_lowercase();
    if !matches!(profile.as_str(), "game" | "eco" | "balanced") {
        return Err("Неизвестный профиль оптимизации".into());
    }
    let plans = power_plans_list();
    let (guid, name) = pick_plan_for_profile(&plans, &profile)
        .ok_or_else(|| "Подходящая схема питания не найдена в системе".to_string())?;
    // Снимок исходного состояния сохраняем один раз — до первого применения профиля.
    let backup = match load_profile_backup(st) {
        Some(b) => ProfileBackup { applied: profile.clone(), ..b },
        None => {
            let (animations, transparency) = read_visual_state();
            let (cur_guid, cur_name) = plans
                .iter()
                .find(|(_, _, a)| *a)
                .map(|(g, n, _)| (g.clone(), n.clone()))
                .unwrap_or_else(|| (guid.clone(), name.clone()));
            ProfileBackup {
                applied: profile.clone(),
                saved_at: now_unix(),
                power_guid: cur_guid,
                power_name: cur_name,
                animations,
                transparency,
            }
        }
    };
    apply_power_plan_guid(&guid)?;
    match profile.as_str() {
        "game" | "eco" => write_visual_state(Some(false), Some(false)),
        _ => write_visual_state(Some(true), Some(true)),
    }
    save_profile_backup(st, &backup)?;
    Ok(profile_status(st))
}

#[tauri::command]
pub fn cmd_opt_profile_rollback(state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    let st = state.inner();
    let backup = load_profile_backup(st).ok_or_else(|| "Нет сохранённого состояния для отката".to_string())?;
    let mut errors: Vec<String> = Vec::new();
    if !backup.power_guid.is_empty() {
        if let Err(e) = apply_power_plan_guid(&backup.power_guid) {
            errors.push(format!("схема питания: {e}"));
        }
    }
    write_visual_state(Some(backup.animations), Some(backup.transparency));
    if errors.is_empty() {
        let _ = std::fs::remove_file(profile_backup_path(st));
        Ok(profile_status(st))
    } else {
        Err(format!("Откат выполнен частично: {}", errors.join("; ")))
    }
}

// ================= Программы =================

#[tauri::command]
pub fn cmd_opt_programs_list() -> Value {
    let v = ps_json(r#"
$paths = @(
  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
@(Get-ItemProperty $paths -ErrorAction SilentlyContinue |
  Where-Object { $_.DisplayName -and $_.SystemComponent -ne 1 } |
  Sort-Object DisplayName |
  Select-Object DisplayName, DisplayVersion, Publisher, InstallDate, UninstallString, EstimatedSize)
"#).map(as_array).unwrap_or(json!([]));
    v
}

/// Разбирает командную строку на аргументы с учётом кавычек Windows.
fn split_windows_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => in_quotes = !in_quotes,
            '\\' => {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    cur.push('\\');
                }
            }
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Разбирает UninstallString из реестра. Учитывает пробелы в пути даже без
/// кавычек и превращает MsiExec /I{GUID} в /X{GUID} для прямого удаления.
fn parse_uninstall_command(raw: &str) -> Result<(String, Vec<String>), String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 2000 {
        return Err("Не задана команда удаления".into());
    }
    let (exe, rest) = if let Some(after) = s.strip_prefix('"') {
        if let Some(end) = after.find('"') {
            (after[..end].to_string(), after[end + 1..].trim().to_string())
        } else {
            return Err("Некорректная команда удаления (незакрытая кавычка)".into());
        }
    } else {
        // Путь без кавычек с пробелами: ищем самый длинный существующий файл-префикс.
        let mut found: Option<(usize, String)> = None;
        for (idx, ch) in s.char_indices() {
            if ch == ' ' {
                let pref = s[..idx].trim();
                if Path::new(pref).is_file() {
                    found = Some((idx, pref.to_string()));
                }
            }
        }
        if let Some((idx, pref)) = found {
            (pref, s[idx..].trim().to_string())
        } else {
            let mut it = s.splitn(2, char::is_whitespace);
            (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").trim().to_string())
        }
    };
    let exe = exe.trim().trim_matches('"').to_string();
    if exe.is_empty() {
        return Err("Не задан путь к деинсталлятору".into());
    }
    let mut args = split_windows_args(&rest);
    let low = exe.to_lowercase();
    if low == "msiexec" || low == "msiexec.exe" || low.ends_with("\\msiexec.exe") {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let msiexec = Path::new(&sys).join("System32").join("msiexec.exe");
        for a in args.iter_mut() {
            let l = a.to_ascii_lowercase();
            if (l.starts_with("/i") || l.starts_with("-i")) && a.len() >= 2 {
                let mut na = String::from("/X");
                na.push_str(&a[2..]);
                *a = na;
            }
        }
        return Ok((msiexec.to_string_lossy().to_string(), args));
    }
    if low.ends_with(".bat") || low.ends_with(".cmd") {
        return Ok((
            "cmd.exe".into(),
            vec!["/S".into(), "/C".into(), format!("\"{s}\"")],
        ));
    }
    Ok((exe, args))
}

#[tauri::command]
pub fn cmd_opt_program_uninstall(command: String) -> Result<Value, String> {
    let (exe, args) = parse_uninstall_command(&command)?;
    let mut cmd = Command::new(&exe);
    cmd.args(&args);
    hide_window(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("Не удалось запустить деинсталлятор «{exe}»: {e}. Возможно, требуются права администратора."))?;
    Ok(json!({ "ok": true, "exe": exe }))
}

#[tauri::command]
pub fn cmd_opt_program_leftovers(name: String) -> Value {
    let token = name
        .split(|c: char| !c.is_alphanumeric() && c != ' ')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if token.len() < 3 {
        return json!({ "paths": [] });
    }
    let mut paths = Vec::new();
    let mut roots = Vec::new();
    if let Ok(pf) = std::env::var("ProgramFiles") { roots.push(PathBuf::from(pf)); }
    if let Ok(pf) = std::env::var("ProgramFiles(x86)") { roots.push(PathBuf::from(pf)); }
    if let Ok(la) = std::env::var("LOCALAPPDATA") { roots.push(PathBuf::from(la)); }
    if let Ok(ap) = std::env::var("APPDATA") { roots.push(PathBuf::from(ap)); }
    if let Ok(pd) = std::env::var("ProgramData") { roots.push(PathBuf::from(pd)); }
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n.contains(&token) && e.path().is_dir() {
                paths.push(e.path().to_string_lossy().to_string());
            }
        }
    }
    json!({ "paths": paths })
}

// ================= Плановое обслуживание =================

fn save_settings(state: &AppState, mutate: impl FnOnce(&mut AppSettings)) -> Result<AppSettings, String> {
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    mutate(&mut s);
    let s = s.sanitized();
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    crate::data::repos::save_settings(&conn, &s).map_err(|e| format!("Не удалось сохранить настройки: {e}"))?;
    drop(conn);
    *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
    Ok(s)
}

#[tauri::command]
pub fn cmd_opt_maintenance_info(state: State<'_, Arc<AppState>>) -> Value {
    let s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    json!({
        "enabled": s.maintenance_enabled,
        "interval_days": s.maintenance_interval_days,
        "last_run": s.maintenance_last_run,
    })
}

#[tauri::command]
pub fn cmd_opt_maintenance_set(state: State<'_, Arc<AppState>>, enabled: bool, days: u32) -> Result<Value, String> {
    let s = save_settings(&state, |s| {
        s.maintenance_enabled = enabled;
        s.maintenance_interval_days = days.clamp(1, 90);
    })?;
    Ok(json!({ "enabled": s.maintenance_enabled, "interval_days": s.maintenance_interval_days, "last_run": s.maintenance_last_run }))
}

fn safe_cleanup_run() -> Value {
    let cats = ["temp", "crash", "wer", "thumbs", "browser"];
    cleanup_apply_blocking(cats.iter().map(|s| s.to_string()).collect())
}

#[tauri::command]
pub async fn cmd_opt_maintenance_run(state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<Value, String> {
        let res = safe_cleanup_run();
        let now = now_unix();
        save_settings(&st, |s| s.maintenance_last_run = now)?;
        let report = json!({ "time": now, "result": res });
        let p = PathBuf::from(&st.paths.data_directory).join("maintenance_report.json");
        let _ = std::fs::write(&p, serde_json::to_string_pretty(&report).unwrap_or_default());
        Ok(report)
    })
    .await
    .map_err(|e| format!("Ошибка обслуживания: {e}"))?
}

pub fn start_maintenance_scheduler(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(60));
        let state = app.state::<Arc<AppState>>().inner().clone();
        let (enabled, days, last) = {
            let s = state.settings.lock().unwrap_or_else(|e| e.into_inner());
            (s.maintenance_enabled, s.maintenance_interval_days as i64, s.maintenance_last_run)
        };
        if !enabled || days <= 0 {
            continue;
        }
        let now = now_unix();
        if last == 0 || now - last >= days * 86400 {
            let res = safe_cleanup_run();
            let _ = save_settings(&state, |s| s.maintenance_last_run = now);
            let p = PathBuf::from(&state.paths.data_directory).join("maintenance_report.json");
            let report = json!({ "time": now, "result": res });
            let _ = std::fs::write(&p, serde_json::to_string_pretty(&report).unwrap_or_default());
            eprintln!("[maintenance] плановое обслуживание выполнено");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_uninstall_msi_converts_to_remove() {
        let (exe, args) = parse_uninstall_command(r#"MsiExec.exe /I{12345678-1234-1234-1234-1234567890AB}"#).unwrap();
        assert!(exe.to_lowercase().ends_with("msiexec.exe"));
        assert_eq!(args, vec!["/X{12345678-1234-1234-1234-1234567890AB}".to_string()]);
    }

    #[test]
    fn parse_uninstall_quoted_path_with_spaces() {
        let exe_path = std::env::current_exe().unwrap();
        let cmd = format!("\"{}\" /SILENT", exe_path.to_string_lossy());
        let (exe, args) = parse_uninstall_command(&cmd).unwrap();
        assert_eq!(exe, exe_path.to_string_lossy());
        assert_eq!(args, vec!["/SILENT".to_string()]);
    }

    #[test]
    fn cleanup_respects_prefix_and_removes_nested_files() {
        let root = std::env::temp_dir().join(format!("deskpilot-opt-test-{}", std::process::id()));
        let sub = root.join("nested");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(root.join("thumbcache_1.db"), b"thumb").unwrap();
        std::fs::write(root.join("plain.log"), b"plain").unwrap();
        std::fs::write(sub.join("deep.log"), b"deep").unwrap();

        let mut files = 0u64;
        let mut bytes = 0u64;
        scan_path_files(&root, Some("thumbcache_"), false, &mut files, &mut bytes);
        assert_eq!(files, 1);

        let mut removed = 0u64;
        let mut freed = 0u64;
        let mut skipped = 0u64;
        delete_path_files(&root, Some("thumbcache_"), false, &mut removed, &mut freed, &mut skipped);
        assert_eq!(removed, 1);
        assert!(!root.join("thumbcache_1.db").exists());
        assert!(root.join("plain.log").exists());

        let mut files2 = 0u64;
        let mut bytes2 = 0u64;
        scan_path_files(&root, None, true, &mut files2, &mut bytes2);
        assert_eq!(files2, 2);

        let mut removed2 = 0u64;
        let mut freed2 = 0u64;
        let mut skipped2 = 0u64;
        delete_path_files(&root, None, true, &mut removed2, &mut freed2, &mut skipped2);
        assert_eq!(removed2, 2);
        assert!(!root.join("plain.log").exists());
        assert!(!sub.join("deep.log").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
