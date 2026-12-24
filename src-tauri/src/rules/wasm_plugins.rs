//! Интеграция WASM-плагинов в органайзер.
//!
//! Плагины — `.wasm`-файлы в каталоге `<data_dir>/plugins`. Они получают
//! события «файл найден» / «правило сработало» и могут пользоваться только
//! ограниченным host-API (метаданные, rename, move, log). Все файловые
//! операции проходят через `PathGuard` по разрешённым корням.

use std::path::PathBuf;

use deskpilot_wasm_plugins::{Limits, PluginEvent, PluginOps, WasmPlugin};

use crate::core::path_guard::PathGuard;
use crate::data::AppState;
use crate::rules::models::FileFacts;

struct AppOps {
    roots: Vec<String>,
}

impl PluginOps for AppOps {
    fn log(&mut self, message: &str) {
        eprintln!("[wasm-plugin] {message}");
    }

    fn read_metadata(&mut self, path: &str) -> Result<String, String> {
        let f = FileFacts::try_create(path).ok_or_else(|| "файл не найден".to_string())?;
        let v = serde_json::json!({
            "path": f.path,
            "name": f.name,
            "ext": f.ext,
            "size": f.size_bytes,
            "modified": f.modified_unix,
        });
        serde_json::to_string(&v).map_err(|e| e.to_string())
    }

    fn rename(&mut self, src: &str, dst: &str) -> Result<(), String> {
        guarded_move(&self.roots, src, dst)
    }

    fn move_item(&mut self, src: &str, dst: &str) -> Result<(), String> {
        guarded_move(&self.roots, src, dst)
    }
}

fn guarded_move(roots: &[String], src: &str, dst: &str) -> Result<(), String> {
    if !PathGuard::is_allowed(src, roots) || !PathGuard::is_allowed(dst, roots) {
        return Err("вне разрешённых корней".into());
    }
    if !std::path::Path::new(src).is_file() {
        return Err("источник не найден".into());
    }
    if std::path::Path::new(dst).exists() {
        return Err("назначение уже существует".into());
    }
    if let Some(parent) = std::path::Path::new(dst).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::rename(src, dst).map_err(|e| e.to_string())
}

/// Каталог WASM-плагинов: `<data_dir>/plugins`.
pub fn plugins_dir(state: &AppState) -> PathBuf {
    std::path::Path::new(&state.paths.data_directory).join("plugins")
}

fn plugin_files(state: &AppState) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(plugins_dir(state))
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .map(|x| x.eq_ignore_ascii_case("wasm"))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

/// Есть ли установленные .wasm-плагины.
pub fn has_plugins(state: &AppState) -> bool {
    !plugin_files(state).is_empty()
}

/// Рассылает события всем .wasm-плагинам. Возвращает число запущенных плагинов.
pub fn dispatch(state: &AppState, events: &[PluginEvent]) -> usize {
    if events.is_empty() {
        return 0;
    }
    let files = plugin_files(state);
    if files.is_empty() {
        return 0;
    }

    let roots: Vec<String> = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .roots
        .clone();

    let mut ran = 0usize;
    for file in files {
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        let plugin = match WasmPlugin::new(&bytes, Limits::default()) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("[wasm-plugin] {}: {e}", file.display());
                continue;
            }
        };

        for ev in events {
            let ops = AppOps {
                roots: roots.clone(),
            };
            match plugin.run_event(ev, ops) {
                Ok((0, _)) => {}
                Ok((code, _)) => {
                    eprintln!("[wasm-plugin] {}: on_event вернул {code}", file.display())
                }
                Err(e) => eprintln!("[wasm-plugin] {}: {e}", file.display()),
            }
        }
        ran += 1;
    }
    ran
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarded_move_respects_path_guard() {
        let base = std::env::temp_dir().join("deskpilot_wasm_guard_test");
        let _ = std::fs::create_dir_all(&base);
        let inside_src = base.join("a.txt");
        let inside_dst = base.join("sub").join("b.txt");
        std::fs::write(&inside_src, "x").unwrap();

        let roots = vec![base.to_string_lossy().to_string()];

        // Внутри корня — разрешено.
        assert!(guarded_move(
            &roots,
            &inside_src.to_string_lossy(),
            &inside_dst.to_string_lossy()
        )
        .is_ok());
        assert!(inside_dst.exists());

        // За пределами корня — запрещено.
        let outside = std::env::temp_dir().join("deskpilot_wasm_guard_outside.txt");
        assert!(guarded_move(
            &roots,
            &outside.to_string_lossy(),
            &inside_dst.to_string_lossy()
        )
        .is_err());

        let _ = std::fs::remove_file(&inside_dst);
        let _ = std::fs::remove_dir_all(&base);
    }
}
