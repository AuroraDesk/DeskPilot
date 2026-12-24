//! Расширяемый движок органайзера.
//!
//! В отличие от «набора правил», движок держит реестр проверок условий и
//! обработчиков действий. Встроенные реализации регистрируются в
//! `OrganizerEngine::default_engine()`, а плагины могут добавлять свои через
//! `register_condition` / `register_action`.

use std::collections::HashSet;

use crate::core::path_guard::PathGuard;
use crate::rules::models::*;
use crate::rules::planner::NameTemplate;

/// Проверка одного условия правила.
pub trait ConditionCheck: Send + Sync {
    fn id(&self) -> &'static str;
    /// true — условие выполнено (или не применимо к правилу).
    fn evaluate(&self, condition: &RuleCondition, facts: &FileFacts, now_unix: i64) -> bool;
}

/// Обработчик действия правила.
pub trait ActionHandler: Send + Sync {
    fn id(&self) -> &'static str;
    /// Абсолютный путь назначения или причина отказа.
    fn plan(
        &self,
        rule: &FileRule,
        facts: &FileFacts,
        allowed_roots: &[String],
        now_unix: i64,
        taken: &mut HashSet<String>,
    ) -> Result<String, String>;
}

/// Строковый код типа действия правила.
pub fn action_code(action_type: RuleActionType) -> &'static str {
    match action_type {
        RuleActionType::Move => "move",
        RuleActionType::Rename => "rename",
    }
}

/// Движок органайзера: реестр условий и действий + планирование.
pub struct OrganizerEngine {
    conditions: Vec<Box<dyn ConditionCheck>>,
    actions: Vec<Box<dyn ActionHandler>>,
}

impl OrganizerEngine {
    pub fn new() -> Self {
        Self {
            conditions: Vec::new(),
            actions: Vec::new(),
        }
    }

    /// Движок со всеми встроенными условиями и действиями.
    pub fn default_engine() -> Self {
        let mut engine = Self::new();
        engine.register_condition(Box::new(ExtCondition));
        engine.register_condition(Box::new(NameRegexCondition));
        engine.register_condition(Box::new(NameStartsWithCondition));
        engine.register_condition(Box::new(NameEndsWithCondition));
        engine.register_condition(Box::new(SizeConditionCheck));
        engine.register_condition(Box::new(ModifiedDaysConditionCheck));
        engine.register_condition(Box::new(PathUnderCondition));
        engine.register_action(Box::new(MoveHandler));
        engine.register_action(Box::new(RenameHandler));
        engine
    }

    pub fn register_condition(&mut self, check: Box<dyn ConditionCheck>) {
        self.conditions.push(check);
    }

    pub fn register_action(&mut self, handler: Box<dyn ActionHandler>) {
        self.actions.push(handler);
    }

    /// Список зарегистрированных проверок условий (для диагностики/UI).
    pub fn condition_ids(&self) -> Vec<&'static str> {
        self.conditions.iter().map(|c| c.id()).collect()
    }

    /// Список зарегистрированных действий (для диагностики/UI).
    pub fn action_ids(&self) -> Vec<&'static str> {
        self.actions.iter().map(|a| a.id()).collect()
    }

    /// Совпадает ли правило с файлом. Пустое условие не совпадает ни с чем.
    pub fn matches(&self, rule: &FileRule, facts: &FileFacts, now_unix: i64) -> bool {
        if rule.condition.is_empty() {
            return false;
        }
        self.conditions
            .iter()
            .all(|c| c.evaluate(&rule.condition, facts, now_unix))
    }

    /// Планирует правило по списку файлов.
    pub fn plan_rule(
        &self,
        rule: &FileRule,
        files: &[FileFacts],
        allowed_roots: &[String],
        now_unix: i64,
    ) -> Vec<PlannedOperation> {
        let mut operations = Vec::new();
        let mut taken: HashSet<String> = Default::default();

        for facts in files {
            if !self.matches(rule, facts, now_unix) {
                continue;
            }
            operations.push(self.plan_one(rule, facts, allowed_roots, now_unix, &mut taken));
        }

        operations
    }

    /// Планирует все правила по списку файлов.
    #[allow(dead_code)]
    pub fn plan_all(
        &self,
        rules: &[FileRule],
        files: &[FileFacts],
        allowed_roots: &[String],
        now_unix: i64,
    ) -> Vec<PlannedOperation> {
        let mut operations = Vec::new();
        for rule in rules {
            operations.extend(self.plan_rule(rule, files, allowed_roots, now_unix));
        }
        operations
    }

    fn plan_one(
        &self,
        rule: &FileRule,
        facts: &FileFacts,
        allowed_roots: &[String],
        now_unix: i64,
        taken: &mut HashSet<String>,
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

        let code = action_code(rule.action.action_type);
        let Some(handler) = self.actions.iter().find(|a| a.id() == code) else {
            return reject("неизвестное действие");
        };

        match handler.plan(rule, facts, allowed_roots, now_unix, taken) {
            Ok(destination) => PlannedOperation {
                rule: rule.clone(),
                facts: facts.clone(),
                source_path: facts.path.clone(),
                destination_path: destination,
                skip_reason: None,
            },
            Err(reason) => reject(&reason),
        }
    }
}

impl Default for OrganizerEngine {
    fn default() -> Self {
        Self::default_engine()
    }
}

// ===================== Встроенные условия =====================

struct ExtCondition;

impl ConditionCheck for ExtCondition {
    fn id(&self) -> &'static str {
        "ext"
    }
    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        c.ext.is_empty() || ext_matches(&c.ext, &f.ext)
    }
}

struct NameRegexCondition;

impl ConditionCheck for NameRegexCondition {
    fn id(&self) -> &'static str {
        "name_regex"
    }
    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        match c.name_regex.as_deref() {
            Some(p) if !p.trim().is_empty() => name_regex_match(p, &f.name),
            _ => true,
        }
    }
}

struct NameStartsWithCondition;

impl ConditionCheck for NameStartsWithCondition {
    fn id(&self) -> &'static str {
        "name_starts_with"
    }
    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        match c.name_starts_with.as_deref() {
            Some(s) if !s.trim().is_empty() => f.name.to_lowercase().starts_with(&s.to_lowercase()),
            _ => true,
        }
    }
}

struct NameEndsWithCondition;

impl ConditionCheck for NameEndsWithCondition {
    fn id(&self) -> &'static str {
        "name_ends_with"
    }
    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        match c.name_ends_with.as_deref() {
            Some(s) if !s.trim().is_empty() => f.name.to_lowercase().ends_with(&s.to_lowercase()),
            _ => true,
        }
    }
}

struct SizeConditionCheck;

impl ConditionCheck for SizeConditionCheck {
    fn id(&self) -> &'static str {
        "size_bytes"
    }
    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        match &c.size_bytes {
            Some(s) => matches_size(s, f.size_bytes as i64),
            None => true,
        }
    }
}

struct ModifiedDaysConditionCheck;

impl ConditionCheck for ModifiedDaysConditionCheck {
    fn id(&self) -> &'static str {
        "modified_days"
    }
    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, now: i64) -> bool {
        match &c.modified_days {
            Some(m) => matches_age(m, f.age_in_days(now) as i32),
            None => true,
        }
    }
}

struct PathUnderCondition;

impl ConditionCheck for PathUnderCondition {
    fn id(&self) -> &'static str {
        "path_under"
    }
    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        c.path_under.is_empty() || matches_path_under(&c.path_under, &f.path)
    }
}

// ===================== Встроенные действия =====================

struct MoveHandler;

impl ActionHandler for MoveHandler {
    fn id(&self) -> &'static str {
        "move"
    }
    fn plan(
        &self,
        rule: &FileRule,
        facts: &FileFacts,
        allowed_roots: &[String],
        now_unix: i64,
        taken: &mut HashSet<String>,
    ) -> Result<String, String> {
        let action = &rule.action;
        let target = action.target.as_deref().map(str::trim).unwrap_or("");
        if target.is_empty() {
            return Err("не задана целевая папка".into());
        }

        let file_name = NameTemplate::build(action, facts, now_unix)
            .ok_or_else(|| "шаблон имени дал недопустимое имя".to_string())?;

        let folder = expand_move_target(target, facts);
        finalize_destination(facts, &file_name, &folder, allowed_roots, taken)
    }
}

struct RenameHandler;

impl ActionHandler for RenameHandler {
    fn id(&self) -> &'static str {
        "rename"
    }
    fn plan(
        &self,
        rule: &FileRule,
        facts: &FileFacts,
        allowed_roots: &[String],
        now_unix: i64,
        taken: &mut HashSet<String>,
    ) -> Result<String, String> {
        let action = &rule.action;
        let file_name = NameTemplate::build(action, facts, now_unix)
            .ok_or_else(|| "шаблон имени дал недопустимое имя".to_string())?;

        // Папка, где лежит файл (полный путь родителя).
        let folder = std::path::Path::new(&facts.path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        finalize_destination(facts, &file_name, &folder, allowed_roots, taken)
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

fn finalize_destination(
    facts: &FileFacts,
    file_name: &str,
    folder: &str,
    allowed_roots: &[String],
    taken: &mut HashSet<String>,
) -> Result<String, String> {
    if folder.trim().is_empty() {
        return Err("не удалось определить папку назначения".into());
    }

    let folder = folder.trim_end_matches(['\\', '/']);
    if folder.is_empty() {
        return Err("некорректный путь назначения".into());
    }

    if !PathGuard::is_allowed(folder, allowed_roots) {
        return Err("папка назначения вне разрешённых корней".into());
    }

    let destination = format!("{folder}\\{file_name}");
    if destination.eq_ignore_ascii_case(&facts.path) {
        return Err("имя не изменится".into());
    }

    let folder_owned = folder.to_string();
    let unique = NameTemplate::resolve_conflict(
        file_name,
        |candidate| {
            let full = format!("{folder_owned}\\{candidate}");
            std::path::Path::new(&full).exists() || taken.contains(&full)
        },
        999,
    )
    .ok_or_else(|| "не удалось подобрать свободное имя".to_string())?;

    let destination = format!("{folder}\\{unique}");
    taken.insert(destination.clone());
    Ok(destination)
}

// ===================== Предикаты условий =====================

fn ext_matches(configured: &[String], ext: &str) -> bool {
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

fn name_regex_match(pattern: &str, name: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(path: &str, name: &str, ext: &str) -> FileFacts {
        FileFacts {
            path: path.to_string(),
            name: name.to_string(),
            ext: ext.to_string(),
            size_bytes: 10,
            modified_unix: 0,
        }
    }

    #[test]
    fn empty_condition_never_matches() {
        let engine = OrganizerEngine::default_engine();
        let rule = FileRule {
            id: 1,
            name: "r".into(),
            enabled: true,
            condition: RuleCondition::default(),
            action: RuleAction::default(),
        };
        assert!(!engine.matches(&rule, &facts("C:\\t\\a.txt", "a.txt", ".txt"), 0));
    }

    #[test]
    fn engine_reports_capabilities() {
        let engine = OrganizerEngine::default_engine();
        assert!(engine.condition_ids().contains(&"ext"));
        assert!(engine.action_ids().contains(&"move"));
        assert!(engine.action_ids().contains(&"rename"));
    }

    #[test]
    fn rename_keeps_the_folder() {
        let dir = std::env::temp_dir().join("deskpilot_engine_rename_test");
        let dir_s = dir.to_string_lossy().to_string();

        let engine = OrganizerEngine::default_engine();
        let rule = FileRule {
            id: 1,
            name: "rename".into(),
            enabled: true,
            condition: RuleCondition {
                ext: vec!["txt".into()],
                ..Default::default()
            },
            action: RuleAction {
                action_type: RuleActionType::Rename,
                target: None,
                template: Some("{date}_{name}{ext}".into()),
            },
        };

        let f = facts(&format!("{dir_s}\\report.txt"), "report.txt", ".txt");
        let roots = vec![dir_s.clone()];
        let ops = engine.plan_rule(&rule, std::slice::from_ref(&f), &roots, 1_700_000_000);

        assert_eq!(ops.len(), 1);
        assert!(ops[0].is_executable(), "rename must be planned: {:?}", ops[0].skip_reason);
        assert!(ops[0].destination_path.starts_with(&dir_s));
        assert!(ops[0].destination_path.ends_with("_report.txt"));
    }

    #[test]
    fn move_plans_into_target_folder() {
        let root = std::env::temp_dir().join("deskpilot_engine_move_test");
        let root_s = root.to_string_lossy().to_string();
        let target = format!("{root_s}\\PDF");

        let engine = OrganizerEngine::default_engine();
        let rule = FileRule {
            id: 2,
            name: "move".into(),
            enabled: true,
            condition: RuleCondition {
                ext: vec!["pdf".into()],
                ..Default::default()
            },
            action: RuleAction {
                action_type: RuleActionType::Move,
                target: Some(target.clone()),
                template: None,
            },
        };

        let f = facts(&format!("{root_s}\\doc.pdf"), "doc.pdf", ".pdf");
        let roots = vec![root_s.clone()];
        let ops = engine.plan_rule(&rule, std::slice::from_ref(&f), &roots, 0);

        assert_eq!(ops.len(), 1);
        assert!(ops[0].is_executable(), "move must be planned: {:?}", ops[0].skip_reason);
        assert_eq!(ops[0].destination_path, format!("{target}\\doc.pdf"));
    }
}
