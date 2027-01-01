pub mod config;
pub mod diag;
pub mod folders;
pub mod license;
pub mod paths;
pub mod path_guard;
pub mod score;
pub mod translit;
pub mod url;

use serde::Serialize;

#[derive(Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
}

/// Базовая информация о приложении для фронтенда.
#[tauri::command]
pub fn cmd_app_info() -> AppInfo {
    AppInfo {
        name: "DeskPilot",
        version: env!("CARGO_PKG_VERSION"),
    }
}