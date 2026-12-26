//! Пути к стандартным папкам пользователя Windows (с учётом переноса
//! «Рабочего стола», «Загрузок» и «Документов» в OneDrive/другой диск).
//! Используется поиском, умной сортировкой, проверкой загрузок и очисткой.

use std::path::{Path, PathBuf};

/// Раскрывает `%VAR%` в строках из реестра (REG_EXPAND_SZ).
pub fn expand_env(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|c| *c == '%') {
                let name: String = chars[i + 1..i + 1 + end].iter().collect();
                if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                    i += end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(windows)]
fn shell_folder(value_name: &str, fallback_rel: &str) -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders") {
        if let Ok(raw) = key.get_value::<String, _>(value_name) {
            let expanded = expand_env(raw.trim());
            if !expanded.trim().is_empty() {
                let p = PathBuf::from(expanded);
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }
    let home = std::env::var("USERPROFILE").ok()?;
    let p = Path::new(&home).join(fallback_rel);
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

#[cfg(not(windows))]
fn shell_folder(_value_name: &str, fallback_rel: &str) -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let p = Path::new(&home).join(fallback_rel);
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

/// «Рабочий стол» текущего пользователя (включая перенаправление в OneDrive).
pub fn desktop_dir() -> Option<PathBuf> {
    shell_folder("Desktop", "Desktop")
}

/// «Загрузки» текущего пользователя (известная папка Windows).
pub fn downloads_dir() -> Option<PathBuf> {
    // FOLDERID_Downloads {374DE290-123F-4565-9164-39C4925E467B}
    shell_folder("{374DE290-123F-4565-9164-39C4925E467B}", "Downloads")
}

/// «Документы» текущего пользователя.
pub fn documents_dir() -> Option<PathBuf> {
    shell_folder("Personal", "Documents")
}

/// Разрешает путь из настроек: раскрывает `%VAR%`, относительный путь
/// считает от профиля пользователя. Возвращает только существующую папку.
pub fn resolve_root(root: &str) -> Option<PathBuf> {
    let raw = root.trim();
    if raw.is_empty() {
        return None;
    }
    let expanded = expand_env(raw);
    let mut p = PathBuf::from(&expanded);
    if p.is_relative() {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .ok()?;
        p = Path::new(&home).join(p);
    }
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

/// Корни по умолчанию: Загрузки, Рабочий стол и Документы (только существующие).
/// Дополнительно включает общий рабочий стол Windows (ярлыки из него тоже
/// видны пользователю на рабочем столе).
pub fn default_user_roots() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let public_desktop = std::env::var("PUBLIC")
        .ok()
        .map(|p| Path::new(&p).join("Desktop"))
        .filter(|p| p.is_dir());
    for p in [downloads_dir(), desktop_dir(), documents_dir(), public_desktop].into_iter().flatten() {
        let p_key = p.to_string_lossy().to_lowercase();
        if p.is_dir() && !out.iter().any(|x| x.to_string_lossy().to_lowercase() == p_key) {
            out.push(p);
        }
    }
    out
}
