/// Провайдер приложений меню «Пуск»: сканирует каталоги Start Menu пользователя и системы.
use std::path::{Path, PathBuf};

pub struct StartMenuItem {
    pub name: String,
    pub path: String,
}

/// Сканирует меню «Пуск» и возвращает ярлыки, чьё имя совпадает с запросом.
pub fn scan_start_menu(query: &str) -> Vec<StartMenuItem> {
    let dirs = start_menu_dirs();
    let mut items: Vec<(String, PathBuf)> = Vec::new();
    let mut seen: std::collections::HashSet<String> = Default::default();

    for dir in dirs {
        collect_lnk(&dir, &mut items, &mut seen);
    }

    let q = query.to_lowercase();
    items
        .into_iter()
        .filter(|(name, _)| name.to_lowercase().contains(&q))
        .map(|(name, path)| StartMenuItem {
            name,
            path: path.to_string_lossy().to_string(),
        })
        .collect()
}

fn start_menu_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    // Пользовательское меню «Пуск».
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    dirs.push(Path::new(&appdata).join("Microsoft").join("Windows").join("Start Menu").join("Programs"));

    // Общее для всех пользователей.
    let program_data = std::env::var("PROGRAMDATA").unwrap_or_else(|_| "C:\\ProgramData".into());
    dirs.push(Path::new(&program_data).join("Microsoft").join("Windows").join("Start Menu").join("Programs"));

    dirs.into_iter().filter(|d| d.is_dir()).collect()
}

fn collect_lnk(dir: &Path, items: &mut Vec<(String, PathBuf)>, seen: &mut std::collections::HashSet<String>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };

        if meta.is_dir() {
            collect_lnk(&path, items, seen);
        } else if meta.is_file() {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();

            // Учитываем .lnk, .exe, .url, .bat, .cmd.
            if matches!(ext.as_str(), "lnk" | "exe" | "url" | "bat" | "cmd") {
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if !name.is_empty() && seen.insert(name.to_lowercase()) {
                    items.push((name, path));
                }
            }
        }
    }
}