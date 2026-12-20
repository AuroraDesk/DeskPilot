use serde::{Deserialize, Serialize};

/// Цветовая схема окон.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

/// Пользовательские настройки.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub hotkey: String,
    pub theme: AppTheme,
    pub roots: Vec<String>,
    pub file_extensions: Vec<String>,
    pub rule_interval_hours: u32,
    pub backup_interval_days: u32,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            hotkey: "Ctrl+Space".into(),
            theme: AppTheme::Dark,
            roots: vec!["Downloads".into(), "Desktop".into(), "Documents".into()],
            file_extensions: vec![
                ".exe", ".lnk", ".bat", ".cmd", ".msc",
                ".txt", ".md", ".csv", ".json", ".xml",
                ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".pdf",
                ".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".svg",
                ".zip", ".7z", ".rar",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            rule_interval_hours: 1,
            backup_interval_days: 1,
        }
    }
}

#[tauri::command]
pub fn cmd_settings() -> AppSettings {
    AppSettings::default()
}