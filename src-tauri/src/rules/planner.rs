//! Шаблоны имён и планировщик правил. Вся логика условий и действий живёт в
//! `rules::engine_core::OrganizerEngine`; здесь — тонкие обёртки для совместимости.

use crate::rules::engine_core::OrganizerEngine;
use crate::rules::models::*;

/// Совпадает ли правило с файлом. Пустое условие не совпадает ни с чем.
#[allow(dead_code)]
pub fn matches(rule: &FileRule, facts: &FileFacts, now_unix: i64) -> bool {
    OrganizerEngine::default_engine().matches(rule, facts, now_unix)
}

/// Шаблон имени: раскрывает {date}, {name}, {ext}.
pub struct NameTemplate;

impl NameTemplate {
    pub const DATE: &'static str = "{date}";
    pub const NAME: &'static str = "{name}";
    pub const EXT: &'static str = "{ext}";
    pub const YEAR: &'static str = "{year}";
    pub const MONTH: &'static str = "{month}";

    /// Строит целевое имя файла; None, если результат пуст или недопустим.
    pub fn build(action: &RuleAction, facts: &FileFacts, now_unix: i64) -> Option<String> {
        let template = action
            .template
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(RuleAction::DEFAULT_TEMPLATE);

        let name = std::path::Path::new(&facts.name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let ext = &facts.ext;

        let date = format_local_date(now_unix);

        let result = template
            .replace(Self::DATE, &date)
            .replace(Self::NAME, &name)
            .replace(Self::EXT, ext);

        let result = result.trim().trim_start_matches('.').to_string();

        is_valid_file_name(&result).then_some(result)
    }

    /// Раскрывает {year}/{month} из даты изменения файла (папки-архивы).
    pub fn expand_folder(template: &str, facts: &FileFacts) -> Option<String> {
        let local = unix_to_local(facts.modified_unix);
        let year = local.0;
        let month = format!("{:02}", local.1);

        let result = template
            .replace(Self::YEAR, &year.to_string())
            .replace(Self::MONTH, &month)
            .trim()
            .to_string();

        if result.is_empty() { None } else { Some(result) }
    }

    /// Добавляет (1), (2)… перед расширением, пока exists не вернёт false.
    pub fn resolve_conflict(file_name: &str, exists: impl Fn(&str) -> bool, max_attempts: usize) -> Option<String> {
        if !exists(file_name) {
            return Some(file_name.to_string());
        }

        let dot = file_name.rfind('.');
        let (stem, suffix) = match dot {
            Some(d) if d > 0 => (&file_name[..d], &file_name[d..]),
            _ => (file_name, ""),
        };

        for attempt in 1..=max_attempts {
            let candidate = format!("{stem}({attempt}){suffix}");
            if !exists(&candidate) {
                return Some(candidate);
            }
        }

        None
    }
}

/// Проверяет, что имя пригодно для имени файла Windows.
fn is_valid_file_name(value: &str) -> bool {
    if value.trim().is_empty() {
        return false;
    }

    const INVALID: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    value.chars().any(|c| (c as u32) < 32 || INVALID.contains(&c)) == false
}

/// Локальная дата (год, месяц, день) из unix-времени. Упрощённо: UTC.
fn unix_to_local(unix: i64) -> (i32, u32, u32) {
    let secs = unix.unsigned_abs();
    let days = secs / 86_400;
    let day_secs = secs % 86_400;

    let (y, m, d) = civil_from_days(days as i64);
    let _ = day_secs;
    (y, m, d)
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    // Алгоритм Говарда Хиннанта (public domain).
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i32 + era as i32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

fn format_local_date(unix: i64) -> String {
    let (y, m, d) = unix_to_local(unix);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Планировщик: тонкая обёртка над `OrganizerEngine`.
#[allow(dead_code)]
pub struct RulePlanner;

impl RulePlanner {
    /// Планирует правило для файлов через движок органайзера.
    #[allow(dead_code)]
    pub fn plan(
        rule: &FileRule,
        files: &[FileFacts],
        allowed_roots: &[String],
        now_unix: i64,
    ) -> Vec<PlannedOperation> {
        OrganizerEngine::default_engine().plan_rule(rule, files, allowed_roots, now_unix)
    }
}
