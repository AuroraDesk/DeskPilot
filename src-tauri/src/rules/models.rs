use serde::{Deserialize, Serialize};

/// Что делает правило с подходящим файлом.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RuleActionType {
    #[default]
    Move,
    Rename,
}

/// Действие правила.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct RuleAction {
    #[serde(rename = "type")]
    pub action_type: RuleActionType,
    /// Целевая папка; обязательна для Move.
    pub target: Option<String>,
    /// Шаблон имени; по умолчанию {name}{ext}.
    pub template: Option<String>,
}

impl RuleAction {
    pub const DEFAULT_TEMPLATE: &'static str = "{name}{ext}";
}

/// Границы размера (оба исключающие).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SizeCondition {
    pub gt: Option<i64>,
    pub lt: Option<i64>,
}

/// Границы возраста в днях (оба исключающие).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ModifiedDaysCondition {
    pub gt: Option<i32>,
    pub lt: Option<i32>,
}

/// Условие правила: все поля необязательны; пустое условие не совпадает ни с чем.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct RuleCondition {
    pub ext: Vec<String>,
    pub name_regex: Option<String>,
    pub name_starts_with: Option<String>,
    pub name_ends_with: Option<String>,
    pub size_bytes: Option<SizeCondition>,
    pub modified_days: Option<ModifiedDaysCondition>,
    pub path_under: Vec<String>,
    /// Доп. параметры плагинов: ключ → значение (например, "content_contains").
    #[serde(default)]
    pub plugin: std::collections::BTreeMap<String, String>,
}

impl RuleCondition {
    pub fn is_empty(&self) -> bool {
        self.ext.is_empty()
            && self.name_regex.as_deref().map_or(true, |s| s.trim().is_empty())
            && self.name_starts_with.as_deref().map_or(true, |s| s.trim().is_empty())
            && self.name_ends_with.as_deref().map_or(true, |s| s.trim().is_empty())
            && self.size_bytes.is_none()
            && self.modified_days.is_none()
            && self.path_under.is_empty()
            && self.plugin.is_empty()
    }
}

/// Полное правило.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileRule {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub condition: RuleCondition,
    pub action: RuleAction,
}

impl FileRule {
    /// Короткое человекочитаемое описание для UI и логов.
    pub fn describe(&self) -> String {
        let what = match self.action.action_type {
            RuleActionType::Move => format!(
                "переместить в {}",
                self.action.target.as_deref().unwrap_or("")
            ),
            RuleActionType::Rename => format!(
                "переименовать в {}",
                self.action.template.as_deref().unwrap_or(RuleAction::DEFAULT_TEMPLATE)
            ),
        };
        format!("{}: {}", self.name, what)
    }
}

/// Факты о файле, которые рассматривает матчер.
#[derive(Clone, Debug)]
pub struct FileFacts {
    pub path: String,
    pub name: String,
    /// Расширение с точкой, в нижнем регистре; пустое, если нет.
    pub ext: String,
    pub size_bytes: u64,
    pub modified_unix: i64,
}

impl FileFacts {
    /// Строит факты для реального файла; None, если файл нельзя прочитать.
    pub fn try_create(path: &str) -> Option<Self> {
        let metadata = std::fs::metadata(path).ok()?;
        if !metadata.is_file() {
            return None;
        }

        let name = std::path::Path::new(path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        let ext = std::path::Path::new(path)
            .extension()
            .map(|e| {
                let mut s = e.to_string_lossy().to_lowercase();
                if !s.starts_with('.') {
                    s.insert(0, '.');
                }
                s
            })
            .unwrap_or_default();

        Some(Self {
            path: path.to_string(),
            name,
            ext,
            size_bytes: metadata.len(),
            modified_unix: metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        })
    }

    /// Возраст файла в целых днях (вниз).
    pub fn age_in_days(&self, now_unix: i64) -> u32 {
        if self.modified_unix <= 0 {
            return 0;
        }
        let age_secs = (now_unix - self.modified_unix).max(0);
        (age_secs / 86_400) as u32
    }
}

/// Одна запланированная операция.
#[derive(Clone, Debug)]
pub struct PlannedOperation {
    pub rule: FileRule,
    #[allow(dead_code)]
    pub facts: FileFacts,
    pub source_path: String,
    pub destination_path: String,
    /// Почему операция отклонена; None — можно выполнять.
    pub skip_reason: Option<String>,
}

impl PlannedOperation {
    pub fn is_executable(&self) -> bool {
        self.skip_reason.is_none()
    }
}

/// Утилиты времени (григорианский календарь).
pub fn unix_to_utc(unix: i64) -> (i32, u32, u32, u32, u32, u32) {
    let days = unix.div_euclid(86_400);
    let day_secs = unix.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = day_secs / 3600;
    let mm = (day_secs % 3600) / 60;
    let ss = day_secs % 60;
    (y, m, d, hh as u32, mm as u32, ss as u32)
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