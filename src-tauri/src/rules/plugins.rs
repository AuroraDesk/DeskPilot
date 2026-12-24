//! Плагины на Rust — расширения движка правил.
//!
//! Плагин получает `OrganizerEngine` и регистрирует в нём свои проверки
//! условий (`ConditionCheck`) и/или обработчики действий (`ActionHandler`).
//! Параметры плагинов хранятся в `RuleCondition.plugin` (ключ → значение).

use crate::rules::engine_core::{ConditionCheck, OrganizerEngine};
use crate::rules::models::*;

/// Максимальный размер файла, который читает плагин content_contains (2 МБ).
const MAX_PLUGIN_SCAN_BYTES: u64 = 2 * 1024 * 1024;

/// Плагин — расширение движка правил.
pub trait RulePlugin: Send + Sync {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    /// Регистрирует свои условия/действия в движке.
    fn register(&self, engine: &mut OrganizerEngine);
}

/// Встроенные плагины (компилируются в бинарник, никаких внешних загрузок).
pub fn default_plugins() -> Vec<Box<dyn RulePlugin>> {
    vec![Box::new(ContentContainsPlugin), Box::new(NameContainsPlugin)]
}

/// Регистрирует все встроенные плагины в движке. Возвращает число плагинов.
pub fn register_default_plugins(engine: &mut OrganizerEngine) -> usize {
    let plugins = default_plugins();
    let n = plugins.len();
    for p in &plugins {
        p.register(engine);
    }
    n
}

/// Движок со встроенными условиями/действиями и плагинами.
pub fn engine_with_plugins() -> OrganizerEngine {
    let mut engine = OrganizerEngine::default_engine();
    register_default_plugins(&mut engine);
    engine
}

// ===================== Плагин: содержимое файла содержит текст =====================

pub struct ContentContainsPlugin;

impl RulePlugin for ContentContainsPlugin {
    fn id(&self) -> &'static str {
        "content_contains"
    }
    fn title(&self) -> &'static str {
        "Условие: файл содержит текст"
    }
    fn register(&self, engine: &mut OrganizerEngine) {
        engine.register_condition(Box::new(ContentContainsCondition));
    }
}

struct ContentContainsCondition;

impl ConditionCheck for ContentContainsCondition {
    fn id(&self) -> &'static str {
        "content_contains"
    }

    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        let Some(needle) = c
            .plugin
            .get("content_contains")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            return true;
        };

        if f.size_bytes > MAX_PLUGIN_SCAN_BYTES {
            return false;
        }

        match std::fs::read_to_string(&f.path) {
            Ok(text) => text.to_lowercase().contains(&needle.to_lowercase()),
            Err(_) => false,
        }
    }
}

// ===================== Плагин: имя содержит подстроку =====================

pub struct NameContainsPlugin;

impl RulePlugin for NameContainsPlugin {
    fn id(&self) -> &'static str {
        "name_contains"
    }
    fn title(&self) -> &'static str {
        "Условие: имя содержит слово"
    }
    fn register(&self, engine: &mut OrganizerEngine) {
        engine.register_condition(Box::new(NameContainsCondition));
    }
}

struct NameContainsCondition;

impl ConditionCheck for NameContainsCondition {
    fn id(&self) -> &'static str {
        "name_contains"
    }

    fn evaluate(&self, c: &RuleCondition, f: &FileFacts, _now: i64) -> bool {
        let Some(needle) = c
            .plugin
            .get("name_contains")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            return true;
        };
        f.name.to_lowercase().contains(&needle.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn plugins_register_into_engine() {
        let mut engine = OrganizerEngine::default_engine();
        let n = register_default_plugins(&mut engine);
        assert!(n >= 2);
        assert!(engine.condition_ids().contains(&"content_contains"));
        assert!(engine.condition_ids().contains(&"name_contains"));
    }

    #[test]
    fn content_plugin_matches_text_file() {
        let dir = std::env::temp_dir().join("deskpilot_plugin_content_test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("note.txt");
        std::fs::write(&path, "Квартальный отчёт 2026").unwrap();

        let engine = engine_with_plugins();
        let rule = FileRule {
            id: 1,
            name: "invoice".into(),
            enabled: true,
            condition: RuleCondition {
                ext: vec!["txt".into()],
                plugin: BTreeMap::from([("content_contains".to_string(), "квартальный".to_string())]),
                ..Default::default()
            },
            action: RuleAction::default(),
        };

        let f = FileFacts::try_create(&path.to_string_lossy()).unwrap();
        assert!(engine.matches(&rule, &f, 0));

        let rule_no = FileRule {
            condition: RuleCondition {
                ext: vec!["txt".into()],
                plugin: BTreeMap::from([("content_contains".to_string(), "отпуск".to_string())]),
                ..Default::default()
            },
            ..rule
        };
        assert!(!engine.matches(&rule_no, &f, 0));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn name_plugin_matches() {
        let engine = engine_with_plugins();
        let rule = FileRule {
            id: 2,
            name: "report".into(),
            enabled: true,
            condition: RuleCondition {
                plugin: BTreeMap::from([("name_contains".to_string(), "отчет".to_string())]),
                ..Default::default()
            },
            action: RuleAction::default(),
        };

        let f = FileFacts {
            path: "C:\\t\\Годовой_отчет_2026.pdf".into(),
            name: "Годовой_отчет_2026.pdf".into(),
            ext: ".pdf".into(),
            size_bytes: 10,
            modified_unix: 0,
        };
        assert!(engine.matches(&rule, &f, 0));
    }
}
