//! Безопасная очистка временных файлов пользователя (%TEMP%).
//! Удаляются только файлы верхнего уровня временного каталога; занятые и
//! вложенные каталоги не трогаются.

use std::path::Path;

/// Итог очистки.
#[derive(Default, Clone, Copy)]
pub struct CleanResult {
    pub removed: usize,
    pub freed_bytes: u64,
    pub skipped: usize,
}

/// Удаляет незанятые файлы верхнего уровня из %TEMP% пользователя.
pub fn clean_user_temp() -> CleanResult {
    let mut res = CleanResult::default();

    let Some(temp) = std::env::var_os("TEMP").map(|v| std::path::PathBuf::from(v)) else {
        return res;
    };
    if !temp.is_dir() {
        return res;
    }
    let temp_str = temp.to_string_lossy().to_string();

    let Ok(entries) = std::fs::read_dir(&temp) else {
        return res;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        // Только внутри %TEMP% (защита от симлинков наружу).
        if !crate::core::path_guard::PathGuard::is_allowed(
            &path.to_string_lossy(),
            std::slice::from_ref(&temp_str),
        ) {
            res.skipped += 1;
            continue;
        }

        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            res.skipped += 1;
            continue;
        };
        if meta.file_type().is_symlink() {
            res.skipped += 1;
            continue;
        }
        if !meta.is_file() {
            // Каталоги не трогаем.
            continue;
        }

        let size = meta.len();
        match std::fs::remove_file(Path::new(&path)) {
            Ok(()) => {
                res.removed += 1;
                res.freed_bytes += size;
            }
            Err(_) => res.skipped += 1,
        }
    }

    res
}

/// Человекочитаемая сводка.
pub fn format_result(r: &CleanResult) -> String {
    format!(
        "Удалено файлов: {}, освобождено: {} КБ, пропущено (заняты): {}",
        r.removed,
        r.freed_bytes / 1024,
        r.skipped
    )
}
