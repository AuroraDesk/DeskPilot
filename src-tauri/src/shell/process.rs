/// Открытие файлов/папок через системный обработчик (ShellExecute).
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

/// Открывает путь (файл, папку, документ) через систему.
pub fn open_path<R: Runtime>(app: &AppHandle<R>, path: &str) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("Не удалось открыть: {e}"))
}

/// Открывает папку, содержащую файл (через Explorer).
pub fn open_containing_folder<R: Runtime>(app: &AppHandle<R>, path: &str) -> Result<(), String> {
    let std_path = std::path::Path::new(path);
    let folder = if std_path.is_dir() {
        path.to_string()
    } else {
        std_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    };

    if folder.is_empty() || !std::path::Path::new(&folder).exists() {
        return Err("Папка не найдена".into());
    }

    open_path(app, &folder)
}