use serde::Serialize;

/// Каталог данных приложения по умолчанию для текущей ОС:
/// Windows — `%LOCALAPPDATA%\DeskPilot`, Linux — `$XDG_DATA_HOME/DeskPilot` (или `~/.local/share/DeskPilot`),
/// macOS — `~/Library/Application Support/DeskPilot`.
pub fn default_data_dir() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
        std::path::Path::new(&local).join("DeskPilot")
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        std::path::Path::new(&home)
            .join("Library")
            .join("Application Support")
            .join("DeskPilot")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.trim().is_empty() {
                return std::path::Path::new(&xdg).join("DeskPilot");
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        std::path::Path::new(&home)
            .join(".local")
            .join("share")
            .join("DeskPilot")
    }
}

/// Расположение данных приложения: portable (рядом с exe) или installed (%LocalAppData%).
#[derive(Serialize)]
pub struct AppPaths {
    pub application_directory: String,
    pub data_directory: String,
    pub is_portable: bool,
}

impl AppPaths {
    pub fn resolve(portable_flag: bool) -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());

        let portable_marker = exe_dir.join("portable.flag");
        let is_portable = portable_flag || portable_marker.exists();

        let app_dir = exe_dir.to_string_lossy().to_string();
        let data_dir = if is_portable {
            exe_dir.join("data").to_string_lossy().to_string()
        } else {
            default_data_dir().to_string_lossy().to_string()
        };

        let _ = std::fs::create_dir_all(&data_dir);

        Self {
            application_directory: app_dir,
            data_directory: data_dir,
            is_portable,
        }
    }
}