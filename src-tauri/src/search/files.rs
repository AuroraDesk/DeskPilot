/// Провайдер файлов: ищет по индексированным путям через таблицу items.
use crate::data::AppState;

pub struct IndexedItem {
    pub name: String,
    pub path: String,
}

/// Возвращает файлы из индекса, чьё имя содержит запрос.
pub fn scan_indexed_files(state: &AppState, query: &str) -> Vec<IndexedItem> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());

    // Поиск по имени: LIKE с экранированием (простая версия).
    let like = format!("%{}%", query.replace('%', "\\%").replace('_', "\\_"));
    let mut stmt = match conn.prepare(
        "SELECT path, name FROM items WHERE name LIKE ?1 ESCAPE '\\' ORDER BY name LIMIT 200",
    ) {
        Ok(s) => s,
        Err(_) => return vec![],
    };

    let rows_result = stmt.query_map(rusqlite::params![like], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
        ))
    });

    let rows = match rows_result {
        Ok(rows) => rows,
        Err(_) => return vec![],
    };

    rows.filter_map(|row| {
        let Ok((path, name)) = row else {
            return None;
        };
        Some(IndexedItem { name, path })
    })
    .collect()
}

/// Заполняет/обновляет индекс из корней (вызывается при старте и при смене корней).
#[allow(dead_code)]
pub fn rebuild_index(state: &AppState) -> usize {
    let roots: Vec<String> = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .roots
        .clone();

    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let _ = conn.execute("DELETE FROM items", []);
    let mut count = 0usize;

    // Транзакция: вставляем пакетами.
    let _ = conn.execute("BEGIN", []);

    {
        let mut seen: std::collections::HashSet<String> = Default::default();
        let mut stack: Vec<String> = Vec::new();
        for root in &roots {
            if std::path::Path::new(root).is_dir() {
                stack.push(root.clone());
            }
        }

        while let Some(dir) = stack.pop() {
            let entries = match std::fs::read_dir(&dir) {
                Ok(e) => e,
                Err(_) => continue,
            };

            for entry in entries.flatten() {
                let path = entry.path();
                let path_str = path.to_string_lossy().to_string();
                let Ok(meta) = entry.metadata() else { continue };

                if meta.is_dir() {
                    stack.push(path_str);
                } else if meta.is_file() {
                    let lower = path_str.to_lowercase();
                    if !seen.insert(lower) {
                        continue;
                    }

                    let name = entry.file_name().to_string_lossy().to_string();
                    let parent = path
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let now = crate::data::repos::now_iso();

                    let ext = path
                        .extension()
                        .map(|e| e.to_string_lossy().to_lowercase())
                        .unwrap_or_default();

                    // Индексируем только известные расширения.
                    let exts: std::collections::HashSet<String> = [
                        "exe", "lnk", "bat", "cmd", "msc", "txt", "md", "csv", "json", "xml",
                        "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pdf", "png", "jpg", "jpeg",
                        "gif", "bmp", "webp", "svg", "zip", "7z", "rar",
                    ]
                    .iter()
                    .map(|s| s.to_string())
                    .collect();

                    if !exts.contains(ext.as_str()) {
                        continue;
                    }

                    let kind = if ext == "lnk" || ext == "exe" { "app" } else { "file" };
                    let _ = conn.execute(
                        "INSERT OR IGNORE INTO items (path, name, kind, parent_dir, last_used_utc, indexed_at_utc)
                         VALUES (?1, ?2, ?3, ?4, NULL, ?5)",
                        rusqlite::params![path_str, name, kind, parent, now],
                    );
                    count += 1;
                }
            }
        }
    }

    let _ = conn.execute("COMMIT", []);
    count
}