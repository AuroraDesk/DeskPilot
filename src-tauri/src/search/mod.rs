pub mod apps;
pub mod files;

use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::core::score::{MatchKind, Scorer};
use crate::data::AppState;
use crate::search::apps::{scan_start_menu};
use crate::search::files::{scan_indexed_files};

#[derive(Serialize, Clone)]
pub struct SearchResultDto {
    pub name: String,
    pub path: String,
    pub parent: String,
    pub kind: String,
    pub score: i32,
    pub match_kind: String,
    pub highlights: Vec<HighlightDto>,
}

#[derive(Serialize, Clone, Copy)]
pub struct HighlightDto {
    pub start: usize,
    pub length: usize,
}

/// Ищет по всем провайдерам и возвращает лучшие `limit` результатов.
#[tauri::command]
pub fn cmd_search(state: State<'_, Arc<AppState>>, query: String) -> Vec<SearchResultDto> {
    search(&**state.inner(), &query, 30)
}

pub fn search(state: &AppState, query: &str, limit: usize) -> Vec<SearchResultDto> {
    let query = query.trim();
    if query.is_empty() {
        return recent(state, limit);
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut results: Vec<SearchResultDto> = Vec::new();

    // Приложения из меню «Пуск».
    for item in scan_start_menu(&query) {
        if let Some(r) = score_item(&item.name, &item.path, "app", &query, now) {
            results.push(r);
        }
    }

    // Файлы из индекса (корни).
    for item in scan_indexed_files(state, &query) {
        if let Some(r) = score_item(&item.name, &item.path, "file", &query, now) {
            results.push(r);
        }
    }

    // Сортировка по баллу, затем по имени.
    results.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    results.truncate(limit);
    results
}

/// Недавние элементы при пустом запросе.
pub fn recent(state: &AppState, limit: usize) -> Vec<SearchResultDto> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let mut stmt = match conn.prepare(
        "SELECT path, name, parent_dir, last_used_utc FROM items WHERE last_used_utc IS NOT NULL ORDER BY last_used_utc DESC LIMIT ?1",
    ) {
        Ok(s) => s,
        Err(_) => return vec![],
    };

    let rows_result = stmt.query_map(rusqlite::params![limit as i64], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    });

    let rows = match rows_result {
        Ok(rows) => rows,
        Err(_) => return vec![],
    };

    rows.filter_map(|row| {
        let Ok((path, name, parent)) = row else {
            return None;
        };
        Some(SearchResultDto {
            name,
            path,
            parent,
            kind: "file".into(),
            score: 0,
            match_kind: "recent".into(),
            highlights: vec![],
        })
    })
    .collect()
}

/// Оценивает один элемент через Scorer и превращает в DTO.
fn score_item(name: &str, path: &str, kind: &str, query: &str, _now: i64) -> Option<SearchResultDto> {
    let result = Scorer::evaluate(query, name, 0, None)?;

    let parent = std::path::Path::new(path)
        .parent()
        .map(|p| {
            let s = p.to_string_lossy().to_string();
            let parts: Vec<&str> = s.split(['\\', '/']).filter(|x| !x.is_empty()).collect();
            if parts.len() < 2 {
                s
            } else {
                format!("{}\\{}", parts[parts.len() - 2], parts[parts.len() - 1])
            }
        })
        .unwrap_or_default();

    Some(SearchResultDto {
        name: name.to_string(),
        path: path.to_string(),
        parent,
        kind: kind.to_string(),
        score: result.score,
        match_kind: match_kind_name(result.kind).to_string(),
        highlights: result
            .highlights
            .iter()
            .map(|r| HighlightDto { start: r.start, length: r.length })
            .collect(),
    })
}

fn match_kind_name(kind: MatchKind) -> &'static str {
    match kind {
        MatchKind::Exact => "exact",
        MatchKind::Prefix => "prefix",
        MatchKind::WordPrefix => "word-prefix",
        MatchKind::Substring => "substring",
        MatchKind::None => "none",
    }
}