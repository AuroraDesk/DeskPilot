/// Провайдер приложений меню «Пуск»: сканирует каталоги Start Menu пользователя и системы.
/// Список ярлыков кэшируется в памяти (TTL 60 с), чтобы поиск не читал диск на каждый ввод.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub struct StartMenuItem {
    pub name: String,
    pub path: String,
}

struct AppsCache {
    at: Option<Instant>,
    items: Vec<(String, String)>, // (name, name_lower)
    paths: Vec<String>,
}

static CACHE: OnceLock<Mutex<AppsCache>> = OnceLock::new();

const CACHE_TTL: Duration = Duration::from_secs(60);

/// Сканирует меню «Пуск» и возвращает ярлыки, чьё имя совпадает с запросом.
pub fn scan_start_menu(query: &str) -> Vec<StartMenuItem> {
    let q = query.to_lowercase();
    let cache = CACHE.get_or_init(|| {
        Mutex::new(AppsCache {
            at: None,
            items: Vec::new(),
            paths: Vec::new(),
        })
    });
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    let stale = guard
        .at
        .map(|t| t.elapsed() > CACHE_TTL)
        .unwrap_or(true);
    if stale {
        let (items, paths) = collect_start_menu();
        guard.items = items;
        guard.paths = paths;
        guard.at = Some(Instant::now());
    }

    guard
        .items
        .iter()
        .enumerate()
        .filter(|(_, (_, name_lower))| name_lower.contains(&q))
        .map(|(i, (name, _))| StartMenuItem {
            name: name.clone(),
            path: guard.paths[i].clone(),
        })
        .collect()
}

fn collect_start_menu() -> (Vec<(String, String)>, Vec<String>) {
    let dirs = start_menu_dirs();
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    let mut seen: std::collections::HashSet<String> = Default::default();

    for dir in dirs {
        collect_lnk(&dir, &mut found, &mut seen);
    }

    let mut items = Vec::with_capacity(found.len());
    let mut paths = Vec::with_capacity(found.len());
    for (name, path) in found {
        let lower = name.to_lowercase();
        items.push((name, lower));
        paths.push(path.to_string_lossy().to_string());
    }
    (items, paths)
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
