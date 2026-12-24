//! Умная сортировка рабочего стола: файлы верхнего уровня раскладываются по папкам-категориям.
//! Сначала предпросмотр, затем перенос; последнюю сортировку можно отменить.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize)]
pub struct SortMove {
    pub from: String,
    pub to: String,
    pub name: String,
    pub category: String,
}

#[derive(Clone, Serialize)]
pub struct SortPreview {
    pub desktop: String,
    pub moves: Vec<SortMove>,
}

#[derive(Clone, Serialize)]
pub struct SortApplyResult {
    pub moved: usize,
    pub failed: Vec<String>,
}

#[derive(Clone, Serialize, serde::Deserialize)]
struct UndoPair {
    from: String,
    to: String,
}

fn desktop_dir() -> Option<PathBuf> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let d = Path::new(&profile).join("Desktop");
    if d.is_dir() { Some(d) } else { None }
}

fn undo_path() -> PathBuf {
    crate::core::paths::default_data_dir().join("desktop_sort_undo.json")
}

pub fn category_for(name: &str) -> &'static str {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "doc" | "docx" | "pdf" | "txt" | "md" | "rtf" | "odt" | "xls" | "xlsx" | "ppt" | "pptx"
        | "csv" | "json" | "xml" | "epub" => "Документы",
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "tif" | "tiff" | "heic" => "Изображения",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" => "Видео",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" => "Музыка",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" => "Архивы",
        "exe" | "msi" | "msix" | "appx" | "bat" | "cmd" | "com" => "Установщики",
        "lnk" | "url" => "Ярлыки",
        _ => "Прочее",
    }
}

#[cfg(windows)]
fn is_hidden_or_system(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    match std::fs::metadata(path) {
        Ok(m) => {
            let attrs = m.file_attributes();
            attrs & 0x2 != 0 || attrs & 0x4 != 0
        }
        Err(_) => true,
    }
}

#[cfg(not(windows))]
fn is_hidden_or_system(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with('.')).unwrap_or(false)
}

fn unique_dest(dir: &Path, name: &str, planned: &mut Vec<PathBuf>) -> PathBuf {
    let exists = |p: &Path| p.exists() || planned.iter().any(|x| x == p);
    let first = dir.join(name);
    if !exists(&first) {
        planned.push(first.clone());
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let ext = p.extension().and_then(|s| s.to_str());
    for n in 2..1000 {
        let fname = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({n}).{e}"),
            _ => format!("{stem} ({n})"),
        };
        let cand = dir.join(fname);
        if !exists(&cand) {
            planned.push(cand.clone());
            return cand;
        }
    }
    let cand = dir.join(format!("{stem}-{}.dat", std::process::id()));
    planned.push(cand.clone());
    cand
}

pub fn build_preview() -> Result<SortPreview, String> {
    let desktop = desktop_dir().ok_or_else(|| "Рабочий стол не найден".to_string())?;
    let mut planned: Vec<PathBuf> = Vec::new();
    let mut moves: Vec<SortMove> = Vec::new();
    let rd = std::fs::read_dir(&desktop).map_err(|e| format!("Не удалось прочитать рабочий стол: {e}"))?;
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || is_hidden_or_system(&path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let cat = category_for(name);
        let target_dir = desktop.join(cat);
        let target = unique_dest(&target_dir, name, &mut planned);
        moves.push(SortMove {
            from: path.to_string_lossy().to_string(),
            to: target.to_string_lossy().to_string(),
            name: name.to_string(),
            category: cat.to_string(),
        });
    }
    moves.sort_by(|a, b| a.category.cmp(&b.category).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(SortPreview { desktop: desktop.to_string_lossy().to_string(), moves })
}

#[tauri::command]
pub fn cmd_desktop_sort_preview() -> Result<SortPreview, String> {
    build_preview()
}

#[tauri::command]
pub fn cmd_desktop_sort_apply() -> Result<SortApplyResult, String> {
    let preview = build_preview()?;
    let mut moved = 0usize;
    let mut failed: Vec<String> = Vec::new();
    let mut undo: Vec<UndoPair> = Vec::new();
    for m in &preview.moves {
        let from = Path::new(&m.from);
        let to = Path::new(&m.to);
        if let Some(parent) = to.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                failed.push(format!("{}: {e}", m.name));
                continue;
            }
        }
        match std::fs::rename(from, to) {
            Ok(_) => {
                moved += 1;
                undo.push(UndoPair { from: m.from.clone(), to: m.to.clone() });
            }
            Err(e) => failed.push(format!("{}: {e}", m.name)),
        }
    }
    if !undo.is_empty() {
        let p = undo_path();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string(&undo) {
            let _ = std::fs::write(&p, s);
        }
    }
    Ok(SortApplyResult { moved, failed })
}

#[tauri::command]
pub fn cmd_desktop_sort_undo() -> Result<usize, String> {
    let p = undo_path();
    let s = std::fs::read_to_string(&p).map_err(|_| "Нет данных для отмены сортировки".to_string())?;
    let pairs: Vec<UndoPair> = serde_json::from_str(&s).map_err(|_| "Файл отмены повреждён".to_string())?;
    let mut restored = 0usize;
    for pair in pairs.iter().rev() {
        let from = Path::new(&pair.from);
        let to = Path::new(&pair.to);
        if !to.is_file() {
            continue;
        }
        if let Some(parent) = from.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let target = if from.exists() {
            let name = from.file_name().and_then(|n| n.to_str()).unwrap_or("file");
            let parent = from.parent().unwrap_or_else(|| Path::new("."));
            let mut planned = Vec::new();
            unique_dest(parent, name, &mut planned)
        } else {
            from.to_path_buf()
        };
        if std::fs::rename(to, &target).is_ok() {
            restored += 1;
        }
    }
    let _ = std::fs::remove_file(&p);
    Ok(restored)
}
