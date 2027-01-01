//! Журнал безопасности: входы в менеджер паролей и сейф, копирование паролей,
//! очистка буфера, карантин загрузок. Хранится локально в `security.log`
//! (по строке JSON) рядом с остальными данными приложения.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Serialize, Deserialize)]
pub struct SecLogEntry {
    pub ts: i64,
    pub kind: String,
    pub text: String,
}

fn log_path() -> PathBuf {
    crate::core::paths::default_data_dir().join("security.log")
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Добавляет событие в журнал безопасности.
pub fn log(kind: &str, text: &str) {
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let entry = SecLogEntry {
        ts: now_unix(),
        kind: kind.to_string(),
        text: text.to_string(),
    };
    let Ok(line) = serde_json::to_string(&entry) else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{line}");
    }
    // Не даём файлу разрастаться: при превышении ~512 КБ оставляем последние 400 строк.
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 512 * 1024 {
            if let Ok(content) = std::fs::read_to_string(&path) {
                let lines: Vec<&str> = content.lines().collect();
                let start = lines.len().saturating_sub(400);
                let _ = std::fs::write(&path, lines[start..].join("\n") + "\n");
            }
        }
    }
}

/// Последние записи журнала (новые первыми).
#[tauri::command]
pub fn cmd_seclog_list(limit: Option<usize>) -> Vec<SecLogEntry> {
    let lim = limit.unwrap_or(150).clamp(1, 500);
    let Ok(content) = std::fs::read_to_string(log_path()) else {
        return Vec::new();
    };
    let mut out: Vec<SecLogEntry> = content
        .lines()
        .filter_map(|l| serde_json::from_str::<SecLogEntry>(l).ok())
        .collect();
    out.reverse();
    out.truncate(lim);
    out
}

/// Очищает журнал безопасности.
#[tauri::command]
pub fn cmd_seclog_clear() -> bool {
    let path = log_path();
    if path.exists() {
        std::fs::write(&path, b"").is_ok()
    } else {
        true
    }
}
