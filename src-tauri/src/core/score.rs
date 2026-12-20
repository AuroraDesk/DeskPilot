use serde::Serialize;

use crate::core::translit::cyrillic_to_latin;

/// Как совпал поисковый запрос с именем файла.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum MatchKind {
    #[allow(dead_code)]
    None,
    Exact,
    Prefix,
    WordPrefix,
    Substring,
}

/// Диапазон подсветки в имени.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct MatchRange {
    pub start: usize,
    pub length: usize,
}

/// Результат оценки одного имени.
#[derive(Clone, Debug, Serialize)]
pub struct MatchResult {
    pub kind: MatchKind,
    pub score: i32,
    pub highlights: Vec<MatchRange>,
}

pub struct Scorer;

impl Scorer {
    pub const EXACT: i32 = 1000;
    pub const PREFIX: i32 = 500;
    pub const WORD_PREFIX: i32 = 300;
    pub const SUBSTRING: i32 = 100;

    /// Оценивает имя по запросу. Запрос и имя сравниваются в нижнем регистре,
    /// с учётом транслитерации кириллицы в латиницу.
    pub fn evaluate(query: &str, name: &str, use_count: u32, last_used_days_ago: Option<u64>) -> Option<MatchResult> {
        let query = query.trim();
        if query.is_empty() {
            return None;
        }

        let name_lower = name.to_lowercase();
        let query_lower = query.to_lowercase();

        // Транслитерация: латинский запрос может находить кириллическое имя и наоборот.
        let name_translit = cyrillic_to_latin(&name_lower);
        let query_translit = cyrillic_to_latin(&query_lower);

        let (kind, score, highlights) = classify(&query_lower, &name_lower, &name_translit, &query_translit)?;

        let mut score = score;
        score += Scorer::usage_bonus(use_count);
        score += Scorer::freshness_bonus(last_used_days_ago);

        Some(MatchResult {
            kind,
            score,
            highlights,
        })
    }

    /// Бонус за частоту использования (до 100).
    pub fn usage_bonus(use_count: u32) -> i32 {
        ((use_count as i32) * 2).min(100)
    }

    /// Бонус за свежесть (до 50).
    pub fn freshness_bonus(last_used_days_ago: Option<u64>) -> i32 {
        match last_used_days_ago {
            Some(days) if days <= 7 => 50,
            Some(days) if days <= 30 => 25,
            _ => 0,
        }
    }
}

fn classify(
    query: &str,
    name: &str,
    name_translit: &str,
    query_translit: &str,
) -> Option<(MatchKind, i32, Vec<MatchRange>)> {
    // Прямое точное совпадение.
    if name == query {
        return Some((
            MatchKind::Exact,
            Scorer::EXACT,
            vec![MatchRange { start: 0, length: name.len() }],
        ));
    }

    // Точное совпадение через транслит: "privet" ↔ "Привет".
    if name_translit == query_translit {
        return Some((MatchKind::Exact, Scorer::EXACT, vec![]));
    }

    // Префикс.
    if name.starts_with(query) {
        return Some((
            MatchKind::Prefix,
            Scorer::PREFIX,
            vec![MatchRange { start: 0, length: query.len() }],
        ));
    }

    // Префикс через транслит (без подсветки — соответствие не по байтам).
    if name_translit.starts_with(query_translit) && query_translit.len() > 0 {
        return Some((MatchKind::Prefix, Scorer::PREFIX, vec![]));
    }

    // Начало слова: запрос совпадает с началом одного из слов имени.
    if let Some(start) = word_prefix_start(name, query) {
        return Some((
            MatchKind::WordPrefix,
            Scorer::WORD_PREFIX,
            vec![MatchRange { start, length: query.len() }],
        ));
    }

    // Подстрока.
    if let Some(start) = name.find(query) {
        return Some((
            MatchKind::Substring,
            Scorer::SUBSTRING,
            vec![MatchRange { start, length: query.len() }],
        ));
    }

    // Подстрока через транслит (без подсветки).
    if let Some(_) = name_translit.find(query_translit) {
        return Some((MatchKind::Substring, Scorer::SUBSTRING, vec![]));
    }

    None
}

fn word_prefix_start(name: &str, query: &str) -> Option<usize> {
    // Слова разделяются пробелами, дефисами, подчёркиваниями, точками, скобками.
    let separators: [u8; 6] = [b' ', b'-', b'_', b'.', b'(', b'['];
    let bytes = name.as_bytes();

    for (i, c) in name.char_indices() {
        let prev = if i == 0 { b' ' } else { bytes[i - 1] };
        let is_word_start = i == 0 || separators.contains(&prev);
        let _ = c;
        if is_word_start && name[i..].starts_with(query) {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_scores_highest() {
        let r = Scorer::evaluate("notepad", "Notepad", 0, None).unwrap();
        assert_eq!(r.kind, MatchKind::Exact);
        assert_eq!(r.score, Scorer::EXACT);
    }

    #[test]
    fn prefix_is_second() {
        let r = Scorer::evaluate("note", "Notepad", 0, None).unwrap();
        assert_eq!(r.kind, MatchKind::Prefix);
    }

    #[test]
    fn word_prefix_is_third() {
        let r = Scorer::evaluate("paint", "Microsoft Paint", 0, None).unwrap();
        assert_eq!(r.kind, MatchKind::WordPrefix);
    }

    #[test]
    fn substring_is_lowest() {
        let r = Scorer::evaluate("pad", "Notepad", 0, None).unwrap();
        assert_eq!(r.kind, MatchKind::Substring);
    }

    #[test]
    fn no_match_returns_none() {
        assert!(Scorer::evaluate("zzz", "Notepad", 0, None).is_none());
    }

    #[test]
    fn translit_matches() {
        let r = Scorer::evaluate("privet", "Привет", 0, None).unwrap();
        assert_eq!(r.kind, MatchKind::Exact);
        assert!(r.highlights.is_empty());
    }

    #[test]
    fn usage_bonus_capped() {
        assert_eq!(Scorer::usage_bonus(1000), 100);
        assert_eq!(Scorer::usage_bonus(50), 100);
        assert_eq!(Scorer::usage_bonus(0), 0);
    }

    #[test]
    fn freshness_bonus() {
        assert_eq!(Scorer::freshness_bonus(Some(2)), 50);
        assert_eq!(Scorer::freshness_bonus(Some(20)), 25);
        assert_eq!(Scorer::freshness_bonus(Some(200)), 0);
        assert_eq!(Scorer::freshness_bonus(None), 0);
    }
}