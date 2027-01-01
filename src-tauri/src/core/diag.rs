//! Диагностика приложения: отчёт о версии, окружении и последних ошибках
//! интерфейса. Используется на странице «Настройки → Система» и для
//! обращения в поддержку. Секреты (пароли, токены, ключи) в отчёт не попадают.

use serde::Serialize;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

use crate::data::AppState;

/// Встроенный список изменений (CHANGELOG.md на момент сборки).
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

#[derive(Serialize)]
pub struct DiagnosticsInfo {
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub portable: bool,
    pub db_size_bytes: u64,
    pub items: i64,
    pub rules: i64,
    pub clipboard: i64,
    pub journal: i64,
    pub webview2: String,
    pub ui_log_path: String,
    pub ui_log_tail: Vec<String>,
    pub generated_at: String,
    pub report: String,
}

fn count(conn: &rusqlite::Connection, table: &str) -> i64 {
    // table — только фиксированные имена из кода (не пользовательский ввод).
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap_or(0)
}

fn data_dir(state: &AppState) -> std::path::PathBuf {
    std::path::PathBuf::from(&state.paths.data_directory)
}

fn ui_log_path(state: &AppState) -> std::path::PathBuf {
    // Основной путь — рядом с данными приложения (как пишет cmd_client_log).
    let local = std::env::var("LOCALAPPDATA").ok().map(|l| std::path::Path::new(&l).join("DeskPilot"));
    local
        .filter(|p| p.join("ui-errors.log").exists())
        .or_else(|| {
            if let Ok(dir) = std::env::var("LOCALAPPDATA") {
                Some(std::path::Path::new(&dir).join("DeskPilot"))
            } else {
                None
            }
        })
        .unwrap_or_else(|| data_dir(state))
        .join("ui-errors.log")
}

fn read_tail(path: &std::path::Path, max_lines: usize) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut lines: Vec<String> = text.lines().map(|l| l.trim_end().to_string()).collect();
    if lines.len() > max_lines {
        lines = lines.split_off(lines.len() - max_lines);
    }
    lines
}

/// Версия WebView2 из реестра (только Windows). Пустая строка — не определена.
#[cfg(windows)]
fn webview2_version() -> String {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    for (sub, view) in [
        (r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}", true),
        (r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}", false),
    ] {
        let mut flags = KEY_READ;
        if view {
            flags |= winreg::enums::KEY_WOW64_32KEY;
        } else {
            flags |= winreg::enums::KEY_WOW64_64KEY;
        }
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(sub, flags) {
            if let Ok(pv) = key.get_value::<String, _>("pv") {
                if !pv.trim().is_empty() {
                    return pv.trim().to_string();
                }
            }
        }
    }
    String::new()
}

#[cfg(not(windows))]
fn webview2_version() -> String {
    String::new()
}

fn build_info(state: &AppState) -> DiagnosticsInfo {
    let dir = data_dir(state);
    let db_path = dir.join("deskpilot.db");
    let db_size_bytes = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    let (items, rules, clipboard, journal) = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        (
            count(&conn, "items"),
            count(&conn, "rules"),
            count(&conn, "clipboard"),
            count(&conn, "journal"),
        )
    };
    let log_path = ui_log_path(state);
    let ui_log_tail = read_tail(&log_path, 30);
    let webview2 = webview2_version();
    let now_secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let generated_at = format!("{now_secs}");

    let mut report = String::new();
    report.push_str("DeskPilot — диагностический отчёт\n");
    report.push_str("====================================\n");
    report.push_str(&format!("Версия: {}\n", env!("CARGO_PKG_VERSION")));
    report.push_str(&format!("ОС: {} / {}\n", std::env::consts::OS, std::env::consts::ARCH));
    report.push_str(&format!("Портативный режим: {}\n", state.paths.is_portable));
    report.push_str(&format!("Папка данных: {}\n", dir.display()));
    report.push_str(&format!("База данных: {} байт\n", db_size_bytes));
    report.push_str(&format!("Индекс файлов: {} записей\n", items));
    report.push_str(&format!("Правил: {}\n", rules));
    report.push_str(&format!("Буфер: {} записей\n", clipboard));
    report.push_str(&format!("Журнал: {} записей\n", journal));
    if !webview2.is_empty() {
        report.push_str(&format!("WebView2: {}\n", webview2));
    }
    report.push_str(&format!("Лог ошибок UI: {}\n", log_path.display()));
    report.push_str(&format!("Время (Unix): {}\n", generated_at));
    report.push_str("\nПоследние ошибки интерфейса:\n");
    if ui_log_tail.is_empty() {
        report.push_str("(нет записей)\n");
    } else {
        for l in &ui_log_tail {
            report.push_str(l);
            report.push('\n');
        }
    }
    report.push_str("\nПароли, ключи и токены в отчёт не включаются.\n");

    DiagnosticsInfo {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: dir.to_string_lossy().to_string(),
        portable: state.paths.is_portable,
        db_size_bytes,
        items,
        rules,
        clipboard,
        journal,
        webview2,
        ui_log_path: log_path.to_string_lossy().to_string(),
        ui_log_tail,
        generated_at,
        report,
    }
}

/// Собирает диагностический отчёт.
#[tauri::command]
pub fn cmd_diagnostics_info(state: State<'_, Arc<AppState>>) -> DiagnosticsInfo {
    build_info(&state)
}

/// Сохраняет отчёт в «Документы\\DeskPilot-diagnostics.txt» и возвращает путь.
#[tauri::command]
pub fn cmd_diagnostics_export(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let info = build_info(&state);
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    let docs = std::path::Path::new(&home).join("Documents");
    let _ = std::fs::create_dir_all(&docs);
    let path = docs.join("DeskPilot-diagnostics.txt");
    std::fs::write(&path, info.report.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

/// Встроенный список изменений (CHANGELOG.md).
#[tauri::command]
pub fn cmd_changelog() -> String {
    CHANGELOG.to_string()
}
