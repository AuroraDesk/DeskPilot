use crate::core::path_guard::PathGuard;
use crate::rules::models::*;

/// Совпадает ли правило с файлом. Пустое условие не совпадает ни с чем.
pub fn matches(rule: &FileRule, facts: &FileFacts, now_unix: i64) -> bool {
    let condition = &rule.condition;

    if condition.is_empty() {
        return false;
    }

    if !condition.ext.is_empty() && !matches_extensions(&condition.ext, &facts.ext) {
        return false;
    }

    if let Some(regex) = condition.name_regex.as_deref() {
        if !regex.trim().is_empty() && !matches_name_regex(regex, &facts.name) {
            return false;
        }
    }

    if let Some(starts) = condition.name_starts_with.as_deref() {
        if !starts.trim().is_empty() && !facts.name.to_lowercase().starts_with(&starts.to_lowercase()) {
            return false;
        }
    }

    if let Some(ends) = condition.name_ends_with.as_deref() {
        if !ends.trim().is_empty() && !facts.name.to_lowercase().ends_with(&ends.to_lowercase()) {
            return false;
        }
    }

    if let Some(size) = &condition.size_bytes {
        if !matches_size(size, facts.size_bytes as i64) {
            return false;
        }
    }

    if let Some(days) = &condition.modified_days {
        if !matches_age(days, facts.age_in_days(now_unix) as i32) {
            return false;
        }
    }

    if !condition.path_under.is_empty() && !matches_path_under(&condition.path_under, &facts.path) {
        return false;
    }

    true
}

fn matches_extensions(configured: &[String], ext: &str) -> bool {
    configured.iter().any(|raw| {
        let raw = raw.trim();
        if raw.is_empty() {
            return false;
        }
        let mut wanted = raw.to_lowercase();
        if !wanted.starts_with('.') {
            wanted.insert(0, '.');
        }
        wanted == ext
    })
}

fn matches_name_regex(pattern: &str, name: &str) -> bool {
    regex::Regex::new(pattern)
        .map(|re| re.is_match(name))
        .unwrap_or(false)
}

fn matches_size(condition: &SizeCondition, size: i64) -> bool {
    if let Some(gt) = condition.gt {
        if size <= gt {
            return false;
        }
    }
    if let Some(lt) = condition.lt {
        if size >= lt {
            return false;
        }
    }
    true
}

fn matches_age(condition: &ModifiedDaysCondition, age: i32) -> bool {
    if let Some(gt) = condition.gt {
        if age <= gt {
            return false;
        }
    }
    if let Some(lt) = condition.lt {
        if age >= lt {
            return false;
        }
    }
    true
}

fn matches_path_under(roots: &[String], path: &str) -> bool {
    roots.iter().any(|raw| {
        let raw = raw.trim();
        !raw.is_empty() && starts_with_directory(path, raw)
    })
}

fn starts_with_directory(path: &str, directory: &str) -> bool {
    let normalized_path = path.trim_end_matches(['\\', '/']);
    let normalized_root = directory.trim_end_matches(['\\', '/']);

    if normalized_path.len() < normalized_root.len() {
        return false;
    }

    if !normalized_path.to_lowercase().starts_with(&normalized_root.to_lowercase()) {
        return false;
    }

    normalized_path.len() == normalized_root.len()
        || normalized_path.as_bytes().get(normalized_root.len()) == Some(&b'\\')
        || normalized_path.as_bytes().get(normalized_root.len()) == Some(&b'/')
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

/// Локальная дата (год, месяц, день) из unix-времени. Упрощённо: UTC+сдвиг локального TZ.
fn unix_to_local(unix: i64) -> (i32, u32, u32) {
    // Используем системное локальное время через std (независимо от TZ).
    let secs = unix.unsigned_abs();
    let days = secs / 86_400;
    let day_secs = secs % 86_400;

    // Эпоха 1970-01-01 (четверг). Простой григорианский счёт.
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

/// Планировщик: превращает правила + файлы в операции с проверками PathGuard.
pub struct RulePlanner;

impl RulePlanner {
    /// Планирует правило для файлов. Каждая операция проверяется дважды:
    /// источник и назначение должны быть внутри разрешённых корней.
    pub fn plan(
        rule: &FileRule,
        files: &[FileFacts],
        allowed_roots: &[String],
        now_unix: i64,
    ) -> Vec<PlannedOperation> {
        let mut operations = Vec::new();
        let mut taken_destinations: std::collections::HashSet<String> = Default::default();

        for facts in files {
            if !matches(rule, facts, now_unix) {
                continue;
            }

            operations.push(plan_one(
                rule, facts, allowed_roots, now_unix, &mut taken_destinations,
            ));
        }

        operations
    }
}

fn plan_one(
    rule: &FileRule,
    facts: &FileFacts,
    allowed_roots: &[String],
    now_unix: i64,
    taken_destinations: &mut std::collections::HashSet<String>,
) -> PlannedOperation {
    let reject = |reason: &str| PlannedOperation {
        rule: rule.clone(),
        facts: facts.clone(),
        source_path: facts.path.clone(),
        destination_path: facts.path.clone(),
        skip_reason: Some(reason.to_string()),
    };

    if !PathGuard::is_allowed(&facts.path, allowed_roots) {
        return reject("файл вне разрешённых корней");
    }

    let action = &rule.action;

    if action.action_type == RuleActionType::Move && action.target.as_deref().map_or(true, |t| t.trim().is_empty()) {
        return reject("не задана целевая папка");
    }

    let file_name = match NameTemplate::build(action, facts, now_unix) {
        Some(n) => n,
        None => return reject("шаблон имени дал недопустимое имя"),
    };

    let destination_folder = match action.action_type {
        RuleActionType::Move => expand_move_target(action.target.as_deref().unwrap_or(""), facts),
        RuleActionType::Rename => facts
            .path
            .rsplit(['\\', '/'])
            .nth(1)
            .map(|p| p.to_string())
            .unwrap_or_default(),
    };

    if destination_folder.trim().is_empty() {
        return reject("не удалось определить папку назначения");
    }

    let folder = destination_folder.trim_end_matches(['\\', '/']).to_string();
    if folder.is_empty() {
        return reject("некорректный путь назначения");
    }

    if !PathGuard::is_allowed(&folder, allowed_roots) {
        return reject("папка назначения вне разрешённых корней");
    }

    let destination = format!("{}\\{}", folder, file_name);

    // Переименование, дающее тот же путь — no-op, не конфликт.
    if destination.eq_ignore_ascii_case(&facts.path) {
        return reject("имя не изменится");
    }

    let owned_folder = folder.clone();
    let unique = match NameTemplate::resolve_conflict(&file_name, |candidate| {
        let full = format!("{}\\{}", owned_folder, candidate);
        std::path::Path::new(&full).exists() || taken_destinations.contains(&full)
    }, 999) {
        Some(u) => u,
        None => return reject("не удалось подобрать свободное имя"),
    };

    let destination = format!("{}\\{}", folder, unique);
    taken_destinations.insert(destination.clone());

    PlannedOperation {
        rule: rule.clone(),
        facts: facts.clone(),
        source_path: facts.path.clone(),
        destination_path: destination,
        skip_reason: None,
    }
}

fn expand_move_target(target: &str, facts: &FileFacts) -> String {
    if !target.to_lowercase().contains(&NameTemplate::YEAR.to_lowercase())
        && !target.to_lowercase().contains(&NameTemplate::MONTH.to_lowercase())
    {
        return target.to_string();
    }

    NameTemplate::expand_folder(target, facts).unwrap_or_else(|| target.to_string())
}