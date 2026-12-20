use serde::Serialize;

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
            let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
            std::path::Path::new(&local)
                .join("DeskPilot")
                .to_string_lossy()
                .to_string()
        };

        let _ = std::fs::create_dir_all(&data_dir);

        Self {
            application_directory: app_dir,
            data_directory: data_dir,
            is_portable,
        }
    }
}