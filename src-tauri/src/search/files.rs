/// Провайдер файлов: сканирует профиль и общие папки, индексирует имена и
/// содержимое текстовых файлов в SQLite, ищет по имени и содержанию.
use std::path::{Path, PathBuf};

use crate::data::AppState;

pub struct IndexedItem {
    pub name: String,
    pub path: String,
}

/// Расширения текстовых файлов, содержимое которых индексируем.
const TEXT_EXTS: &[&str] = &[
    "txt", "md", "csv", "log", "ini", "cfg", "conf", "yml", "yaml", "tsv", "json",
];

/// Максимальный размер текстового файла для индексации содержимого (1 МБ).
const MAX_TEXT_SIZE: u64 = 1 * 1024 * 1024;

/// Максимум символов содержимого одного файла в индексе (100 КБ).
const MAX_CONTENT_CHARS: usize = 100_000;

/// Корни по умолчанию: «Загрузки», «Рабочий стол» и «Документы» текущего
/// пользователя (с учётом перенаправления в OneDrive). Служебные каталоги
/// (AppData, Windows и т.п.) отсекаются в scan_tree.
fn default_roots() -> Vec<PathBuf> {
    let mut roots = crate::core::folders::default_user_roots();
    if roots.is_empty() {
        if let Ok(p) = std::env::var("USERPROFILE") {
            let d = PathBuf::from(&p);
            if d.is_dir() {
                roots.push(d);
            }
        }
        let public = std::env::var("PUBLIC").unwrap_or_else(|_| "C:\\Users\\Public".into());
        let pubd = PathBuf::from(public);
        if pubd.is_dir() {
            roots.push(pubd);
        }
    }
    roots
}

/// Возвращает абсолютные существующие корни для сканирования.
/// Относительные имена из старых настроек («Desktop», «Downloads», …)
/// разрешаются от профиля пользователя, а не молча отбрасываются.
pub fn scan_roots(state: &AppState) -> Vec<String> {
    let roots: Vec<String> = state.settings.lock().unwrap_or_else(|e| e.into_inner()).roots.clone();
    let mut out: Vec<String> = Vec::new();
    for r in &roots {
        if let Some(p) = crate::core::folders::resolve_root(r) {
            let s = p.to_string_lossy().to_string();
            if !out.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
                out.push(s);
            }
        }
    }
    if out.is_empty() {
        out = default_roots().into_iter().map(|p| p.to_string_lossy().to_string()).collect();
    }
    out
}

/// Ищет по имени (name_lower) и по содержимому (file_text.content в нижнем регистре).
/// Использует отдельное читающее соединение: поиск не ждёт фоновую индексацию.
pub fn scan_indexed_files(state: &AppState, query: &str) -> Vec<IndexedItem> {
    let conn = state.reader.lock().unwrap_or_else(|e| e.into_inner());
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }

    let tokens: Vec<String> = q.split_whitespace().map(|t| t.to_lowercase()).collect();
    let mut items: Vec<IndexedItem> = Vec::new();
    let mut seen: std::collections::HashSet<String> = Default::default();

    // 1. По имени файла (в нижнем регистре): каждое слово запроса должно встретиться (AND).
    if !tokens.is_empty() {
        let mut sql = String::from("SELECT path, name FROM items WHERE ");
        let mut params: Vec<String> = Vec::new();
        for (i, tok) in tokens.iter().enumerate() {
            if i > 0 {
                sql.push_str(" AND ");
            }
            sql.push_str("instr(name_lower, ?) > 0");
            params.push(tok.clone());
        }
        sql.push_str(" ORDER BY name_lower LIMIT 300");

        collect_rows(&conn, &sql, &params, &mut items, &mut seen);
    }

    // 1b. Нечёткий fallback по имени: подпоследовательность символов ("rdme" → "README.md").
    // Шаблон состоит только из букв/цифр и '%', поэтому экранирование не нужно.
    let fuzzy = fuzzy_like_pattern(q);
    if let Some(pattern) = fuzzy {
        collect_rows(
            &conn,
            "SELECT path, name FROM items WHERE name_lower LIKE ?1 ORDER BY name_lower LIMIT 150",
            &[pattern],
            &mut items,
            &mut seen,
        );
    }

    // 2. По содержимому (низкий приоритет): все слова запроса в тексте.
    if !tokens.is_empty() && q.chars().count() >= 3 {
        let mut sql = String::from(
            "SELECT ft.path, i.name FROM file_text ft JOIN items i ON i.path = ft.path WHERE ",
        );
        let mut params: Vec<String> = Vec::new();
        for (i, tok) in tokens.iter().enumerate() {
            if i > 0 {
                sql.push_str(" AND ");
            }
            sql.push_str("instr(ft.content, ?) > 0");
            params.push(tok.clone());
        }
        sql.push_str(" ORDER BY ft.path LIMIT 150");

        collect_rows(&conn, &sql, &params, &mut items, &mut seen);
    }

    items.retain(|i| !crate::shell::safe::path_is_safe(state, &i.path));
    items
}

/// Выполняет запрос (path, name) и добавляет результаты, отсекая дубли по пути.
fn collect_rows(
    conn: &rusqlite::Connection,
    sql: &str,
    params: &[String],
    items: &mut Vec<IndexedItem>,
    seen: &mut std::collections::HashSet<String>,
) {
    let Ok(mut stmt) = conn.prepare(sql) else {
        return;
    };
    let refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
    let Ok(rows) = stmt.query_map(refs.as_slice(), |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    }) else {
        return;
    };
    for row in rows.flatten() {
        if seen.insert(row.0.clone()) {
            items.push(IndexedItem { name: row.1, path: row.0 });
        }
    }
}

/// LIKE-шаблон для нечёткого совпадения: "%r%d%m%e%".
/// None — если запрос короче 3 символов или содержит не-буквенно-цифровые символы.
pub fn fuzzy_like_pattern(query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    let chars: Vec<char> = q.chars().filter(|c| c.is_alphanumeric()).collect();
    if chars.len() < 3 {
        return None;
    }
    let mut out = String::from("%");
    for c in chars {
        out.push(c);
        out.push('%');
    }
    Some(out)
}

/// Заполняет/обновляет индекс из корней. Возвращает число проиндексированных файлов.
pub fn rebuild_index(state: &AppState) -> usize {
    rebuild_index_inner(state, true, true)
}

/// Быстрая переиндексация без VACUUM и без перечитывания содержимого уже
/// известных текстовых файлов — для наблюдателя за ФС (ReadDirectoryChangesW).
pub fn rebuild_index_quick(state: &AppState) -> usize {
    rebuild_index_inner(state, false, false)
}

fn rebuild_index_inner(state: &AppState, vacuum: bool, refresh_text: bool) -> usize {
    let roots = scan_roots(state);

    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let safe_root = crate::shell::safe::safe_root(state);
    let safe_prefix = format!("{}\\", safe_root.to_string_lossy().to_lowercase().trim_end_matches('\\'));
    let _ = conn.execute_batch("BEGIN");
    if refresh_text {
        // Полная переиндексация: пересобираем содержимое начисто.
        let _ = conn.execute_batch("DELETE FROM file_text");
    }
    // Файлы сейфа полностью исключены из индекса — чистим и возможные старые записи.
    let _ = conn.execute(
        "DELETE FROM items WHERE substr(path,1,length(?1)) = ?1",
        rusqlite::params![safe_prefix],
    );
    let _ = conn.execute(
        "DELETE FROM file_text WHERE substr(path,1,length(?1)) = ?1",
        rusqlite::params![safe_prefix],
    );

    let mut count = 0usize;

    for root in &roots {
        if !Path::new(root).is_dir() {
            continue;
        }
        count += scan_tree(&conn, Path::new(root), refresh_text, &safe_prefix);
    }

    let _ = conn.execute_batch("COMMIT");

    // Индекс изменился — сбрасываем кэш результатов поиска.
    state
        .search_cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();

    if vacuum {
        // Сжимаем базу, если она разрослась (после очистки file_text).
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = conn.execute_batch("VACUUM");
    }

    count
}

fn scan_tree(conn: &rusqlite::Connection, start: &Path, refresh_text: bool, safe_prefix: &str) -> usize {
    let start_lower = start.to_string_lossy().to_lowercase();
    if !safe_prefix.is_empty() && (start_lower.starts_with(safe_prefix) || start_lower == safe_prefix.trim_end_matches('\\')) {
        return 0;
    }
    let mut count = 0usize;
    let mut stack: Vec<(PathBuf, usize)> = vec![(start.to_path_buf(), 0)];
    let max_entries = 300_000usize;
    let max_depth = 22usize;

    while let Some((dir, depth)) = stack.pop() {
        if count > max_entries {
            break;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };

        for entry in entries.flatten() {
            // file_type() не следует по симлинкам/джанкшенам (Application Data и т.п.).
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();
            let lower = path.to_string_lossy().to_lowercase();
            if !safe_prefix.is_empty() && (lower.starts_with(safe_prefix) || lower == safe_prefix.trim_end_matches('\\')) {
                continue;
            }

            // Пропускаем служебные каталоги внутри профиля, но обычные папки
            // (в том числе папки рабочего стола) тоже добавляем в индекс.
            if ft.is_dir() {
                if depth >= max_depth {
                    continue;
                }
                let n = entry.file_name().to_string_lossy().to_lowercase();
                if SKIP_DIRS.contains(&n.as_str()) {
                    continue;
                }
                let dir_name = entry.file_name().to_string_lossy().to_string();
                let dir_parent = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                let now = crate::data::repos::now_iso();
                let _ = conn.execute(
                    "INSERT INTO items (path, name, name_lower, kind, parent_dir, last_used_utc, use_count, indexed_at_utc)
                     VALUES (?1, ?2, ?3, 'folder', ?4, NULL, 0, ?5)
                     ON CONFLICT(path) DO UPDATE SET
                        name = excluded.name,
                        name_lower = excluded.name_lower,
                        kind = 'folder',
                        parent_dir = excluded.parent_dir,
                        indexed_at_utc = excluded.indexed_at_utc",
                    rusqlite::params![lower, dir_name, n, dir_parent, now],
                );
                stack.push((path.clone(), depth + 1));
                continue;
            }

            if !ft.is_file() {
                continue;
            }

            let Ok(meta) = entry.metadata() else { continue };

            // Только известные расширения.
            let Some(ext) = path.extension().map(|e| e.to_string_lossy().to_lowercase()) else {
                continue;
            };

            let is_text = TEXT_EXTS.contains(&ext.as_str());
            let is_known = is_text || known_binary_ext(&ext);

            if !is_known {
                continue;
            }

            let name = entry.file_name().to_string_lossy().to_string();
            let name_lower = name.to_lowercase();
            let parent = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let now = crate::data::repos::now_iso();

            let kind = if ext == "lnk" || ext == "exe" { "app" } else { "file" };

            // Обновляем имя/путь, но НЕ затираем счётчик использования.
            let _ = conn.execute(
                "INSERT INTO items (path, name, name_lower, kind, parent_dir, last_used_utc, use_count, indexed_at_utc)
                 VALUES (?1, ?2, ?3, ?4, ?5, NULL, 0, ?6)
                 ON CONFLICT(path) DO UPDATE SET
                    name = excluded.name,
                    name_lower = excluded.name_lower,
                    kind = excluded.kind,
                    parent_dir = excluded.parent_dir,
                    indexed_at_utc = excluded.indexed_at_utc",
                rusqlite::params![lower, name, name_lower, kind, parent, now],
            );

            // Содержимое текстовых файлов.
            if is_text && meta.len() <= MAX_TEXT_SIZE {
                index_text_content(conn, &path, &lower, meta.len(), refresh_text);
            }

            count += 1;
        }
    }

    count
}

fn index_text_content(
    conn: &rusqlite::Connection,
    path: &Path,
    lower_path: &str,
    size: u64,
    refresh: bool,
) {
    if size == 0 {
        return;
    }
    if !refresh {
        // Быстрая переиндексация: уже известные текстовые файлы не перечитываем.
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM file_text WHERE path = ?1)",
                rusqlite::params![lower_path],
                |r| r.get::<_, i64>(0),
            )
            .map(|v| v != 0)
            .unwrap_or(false);
        if exists {
            return;
        }
    }
    let content = std::fs::read_to_string(path).unwrap_or_default();
    if content.is_empty() {
        return;
    }
    // Обрезаем по границе символа (без паники на кириллице).
    let content: &str = match content.char_indices().nth(MAX_CONTENT_CHARS) {
        Some((idx, _)) => &content[..idx],
        None => &content,
    };
    // Храним текст в нижнем регистре: поиск по содержимому регистронезависим
    // в том числе для кириллицы (SQLite LIKE/lower — только ASCII).
    let content_lower = content.to_lowercase();
    let now = crate::data::repos::now_iso();
    let _ = conn.execute(
        "INSERT OR REPLACE INTO file_text (path, content, indexed_at_utc) VALUES (?1, ?2, ?3)",
        rusqlite::params![lower_path, content_lower, now],
    );
}

fn known_binary_ext(ext: &str) -> bool {
    matches!(
        ext,
        "exe" | "lnk" | "bat" | "cmd" | "msc" | "doc" | "docx" | "xls" | "xlsx"
            | "ppt" | "pptx" | "pdf" | "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp"
            | "svg" | "zip" | "7z" | "rar"
    )
}

const SKIP_DIRS: [&str; 32] = [
    "$recycle.bin",
    "system volume information",
    "$windows.~bt",
    "$windows.~ws",
    "windows",
    "windowssxs",
    "program files",
    "program files (x86)",
    ".git",
    "node_modules",
    "nvidia",
    "intel",
    "amd",
    "recovery",
    "appdata",
    "ntuser.dat",
    "ntuser.dat.log",
    "ntuser.ini",
    "ntuser.pol",
    "default",
    "public",
    "cookies",
    "application data",
    "local settings",
    "my documents",
    "nethood",
    "printhood",
    "recent",
    "sendto",
    "start menu",
    "templates",
    "мои документы",
];