pub mod apps;
pub mod files;
pub mod providers;

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::core::score::{MatchKind, Scorer};
use crate::data::AppState;
use crate::search::apps::scan_start_menu;
use crate::search::files::scan_indexed_files;
use crate::search::providers::{calc, convert_units, emoji_hits, web_actions};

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

/// Кэш результатов поиска (LRU на фиксированное число запросов).
/// Ускоряет повторные запросы (набор/стирание символов, повторное открытие панели).
pub struct SearchCache {
    order: VecDeque<String>,
    map: HashMap<String, Vec<SearchResultDto>>,
}

impl Default for SearchCache {
    fn default() -> Self {
        Self {
            order: VecDeque::new(),
            map: HashMap::new(),
        }
    }
}

const SEARCH_CACHE_CAP: usize = 48;

impl SearchCache {
    fn get(&self, key: &str) -> Option<Vec<SearchResultDto>> {
        self.map.get(key).cloned()
    }

    fn insert(&mut self, key: String, value: Vec<SearchResultDto>) {
        if self.map.contains_key(&key) {
            return;
        }
        if self.order.len() >= SEARCH_CACHE_CAP {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.map.clear();
    }
}

/// Ищет в фоне (не блокирует главный поток UI) и возвращает лучшие результаты.
#[tauri::command]
pub async fn cmd_search(
    state: State<'_, Arc<AppState>>,
    query: String,
) -> Result<Vec<SearchResultDto>, String> {
    let st: Arc<AppState> = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let limit = st
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .search_limit
            .clamp(5, 50) as usize;
        search_cached(&st, &query, limit)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Поиск с кэшем (повторные запросы — без обращения к БД и диску).
pub fn search_cached(state: &AppState, query: &str, limit: usize) -> Vec<SearchResultDto> {
    let q = query.trim();
    if q.is_empty() {
        return recent(state, limit);
    }
    let key = format!("{}|{}", limit, q.to_lowercase());
    if let Some(hit) = state
        .search_cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
    {
        return hit;
    }

    let results = search(state, q, limit);
    state
        .search_cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, results.clone());
    results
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

    // Приложения из меню «Пуск» (список кэшируется в памяти).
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

    // --- Провайдеры палитры ---
    // Калькулятор и конвертер единиц — самые высокие подсказки.
    if let Some(res) = calc(&query) {
        results.push(SearchResultDto {
            name: format!("= {res}"),
            path: format!("copy:{res}"),
            parent: "Калькулятор · Enter — скопировать".into(),
            kind: "calc".into(),
            score: 980,
            match_kind: "calc".into(),
            highlights: vec![],
        });
    }
    if let Some(res) = convert_units(&query) {
        results.push(SearchResultDto {
            name: format!("= {res}"),
            path: format!("copy:{res}"),
            parent: "Конвертер единиц · Enter — скопировать".into(),
            kind: "calc".into(),
            score: 960,
            match_kind: "calc".into(),
            highlights: vec![],
        });
    }

    let q_lower = query.to_lowercase();
    let tokens: Vec<&str> = q_lower.split_whitespace().collect();
    if q_lower.chars().count() >= 2 {
        // Команды палитры (сон, блокировка, правила, терминал и т.д.).
        for cmd in crate::shell::commands::palette_commands() {
            let hay = format!(
                "{} {} {}",
                cmd.title.to_lowercase(),
                cmd.hint.to_lowercase(),
                cmd.keywords
            );
            if tokens.iter().all(|t| hay.contains(t)) {
                results.push(SearchResultDto {
                    name: cmd.title.clone(),
                    path: format!("cmd:{}", cmd.id),
                    parent: format!("Команда · {}", cmd.hint),
                    kind: "command".into(),
                    score: 460,
                    match_kind: "command".into(),
                    highlights: vec![],
                });
            }
        }
    }
    for (sym, title) in emoji_hits(&query) {
        results.push(SearchResultDto {
            name: format!("{sym} {title}"),
            path: format!("copy:{sym}"),
            parent: "Эмодзи · Enter — скопировать".into(),
            kind: "emoji".into(),
            score: 420,
            match_kind: "emoji".into(),
            highlights: vec![],
        });
    }
    for (name, path, parent) in web_actions(&query) {
        results.push(SearchResultDto {
            name,
            path,
            parent: format!("{parent} · открыть в браузере"),
            kind: "action".into(),
            score: 15,
            match_kind: "action".into(),
            highlights: vec![],
        });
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
    let conn = state.reader.lock().unwrap_or_else(|e| e.into_inner());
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
        MatchKind::Fuzzy => "fuzzy",
        MatchKind::None => "none",
    }
}
