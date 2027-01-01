pub mod engine;
pub mod engine_core;
pub mod models;
pub mod planner;
pub mod plugins;
pub mod undo;
pub mod wasm_plugins;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use deskpilot_wasm_plugins::PluginEvent;
use serde::Serialize;
use tauri::State;

use crate::data::repos::{self, JournalEntry};
use crate::data::AppState;
use crate::rules::engine::{OperationResult, RuleExecutor};
use crate::rules::models::{FileFacts, FileRule, PlannedOperation};

#[derive(Serialize)]
pub struct RulesResult {
    pub rules: Vec<RuleDto>,
}

#[derive(Serialize)]
pub struct RuleDto {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub description: String,
    #[serde(flatten)]
    pub rule: FileRule,
}

#[tauri::command]
pub fn cmd_rules(state: State<'_, std::sync::Arc<AppState>>) -> RulesResult {
    let rules = repos::rules_load(&state);
    RulesResult {
        rules: rules.into_iter().map(to_dto).collect(),
    }
}

#[derive(Serialize, Default)]
pub struct SaveRuleResult {
    pub ok: bool,
    pub id: Option<i64>,
    pub error: Option<String>,
}

#[tauri::command]
pub fn cmd_save_rule(state: State<'_, std::sync::Arc<AppState>>, rule: FileRule) -> SaveRuleResult {
    match repos::rules_save(&state, &rule) {
        Some(id) => SaveRuleResult { ok: true, id: Some(id), error: None },
        None => SaveRuleResult { ok: false, id: None, error: Some("Не удалось сохранить правило".into()) },
    }
}

#[derive(Serialize, Default)]
pub struct SimpleResult {
    pub ok: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub fn cmd_delete_rule(state: State<'_, std::sync::Arc<AppState>>, id: i64) -> SimpleResult {
    repos::rules_delete(&state, id);
    SimpleResult { ok: true, error: None }
}

#[tauri::command]
pub fn cmd_set_rule_enabled(state: State<'_, std::sync::Arc<AppState>>, id: i64, enabled: bool) -> SimpleResult {
    repos::rules_set_enabled(&state, id, enabled);
    SimpleResult { ok: true, error: None }
}

/// Запускает включённые правила по файлам из корней. dry_run=true — только предпросмотр.
#[tauri::command]
pub fn cmd_run_rules(
    state: State<'_, std::sync::Arc<AppState>>,
    executor: State<'_, Arc<RuleExecutor>>,
    dry_run: bool,
) -> JobsResult {
    run_rules(&state, &executor, dry_run)
}

#[derive(Serialize)]
pub struct JobsResult {
    pub preview: Vec<PreviewRowDto>,
    pub executable: usize,
    pub skipped: usize,
    pub enqueued: bool,
    pub message: String,
}

#[derive(Serialize)]
pub struct PreviewRowDto {
    pub rule_name: String,
    pub source: String,
    pub destination: String,
    pub reason: Option<String>,
    pub blocked: bool,
}

pub fn run_rules(state: &AppState, executor: &RuleExecutor, dry_run: bool) -> JobsResult {
    let rules = repos::rules_load(state)
        .into_iter()
        .filter(|r| r.enabled)
        .collect::<Vec<_>>();

    if rules.is_empty() {
        return JobsResult {
            preview: vec![],
            executable: 0,
            skipped: 0,
            enqueued: false,
            message: "Нет включённых правил.".into(),
        };
    }

    let roots = state.settings.lock().unwrap_or_else(|e| e.into_inner()).roots.clone();
    if roots.is_empty() {
        return JobsResult {
            preview: vec![],
            executable: 0,
            skipped: 0,
            enqueued: false,
            message: "Не задано ни одной папки — добавьте их в настройках.".into(),
        };
    }

    let mut candidates = collect_candidates(&roots, 20_000);
    candidates.sort_by(|a, b| a.path.cmp(&b.path));
    candidates.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path));

    if candidates.is_empty() {
        return JobsResult {
            preview: vec![],
            executable: 0,
            skipped: 0,
            enqueued: false,
            message: "В папках нет файлов.".into(),
        };
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let engine = plugins::engine_with_plugins();
    let mut operations: Vec<PlannedOperation> = Vec::new();
    for rule in &rules {
        operations.extend(engine.plan_rule(rule, &candidates, &roots, now));
    }

    let executable = operations.iter().filter(|o| o.is_executable()).count();
    let skipped = operations.len() - executable;

    let preview = operations
        .iter()
        .map(|o| PreviewRowDto {
            rule_name: o.rule.name.clone(),
            source: o.source_path.clone(),
            destination: o.destination_path.clone(),
            reason: o.skip_reason.clone(),
            blocked: !o.is_executable(),
        })
        .collect();

    // WASM-плагины: события «файл найден» (ограниченно) и «правило сработало».
    if wasm_plugins::has_plugins(state) {
        let mut events: Vec<PluginEvent> = candidates
            .iter()
            .take(200)
            .map(|c| PluginEvent::file_found(c.path.clone()))
            .collect();
        if !dry_run {
            for op in operations.iter().filter(|o| o.is_executable()) {
                events.push(PluginEvent::rule_fired(
                    op.rule.name.clone(),
                    op.source_path.clone(),
                    op.destination_path.clone(),
                ));
            }
        }
        let _ = wasm_plugins::dispatch(state, &events);
    }

    if dry_run {
        return JobsResult {
            preview,
            executable,
            skipped,
            enqueued: false,
            message: format!("Проверка без применения: {executable} к изменению, {skipped} пропущено."),
        };
    }

    if executable == 0 {
        return JobsResult {
            preview,
            executable,
            skipped,
            enqueued: false,
            message: "Нечего применять.".into(),
        };
    }

    let enqueued = executor.enqueue(operations, false);
    JobsResult {
        preview,
        executable,
        skipped,
        enqueued,
        message: if enqueued {
            format!("Поставлено в очередь: {executable} операций.")
        } else {
            "Очередь закрыта, задание не принято.".into()
        },
    }
}

/// Недавно обработанные пути (в нижнем регистре): защита от цикла, когда
/// результат правила (переименование/перемещение) снова вызывает событие ФС.
static RECENT_AUTO: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

/// Автоприменение включённых правил к файлам, появившимся или изменённым в
/// наблюдаемых папках. Обрабатываются только переданные пути (а не все файлы
/// корней), чтобы правило не срабатывало повторно на старые файлы.
pub fn run_rules_for_paths(
    state: &AppState,
    executor: &RuleExecutor,
    changed: &[String],
    dry_run: bool,
) -> JobsResult {
    let rules = repos::rules_load(state)
        .into_iter()
        .filter(|r| r.enabled)
        .collect::<Vec<_>>();
    if rules.is_empty() {
        return JobsResult {
            preview: vec![],
            executable: 0,
            skipped: 0,
            enqueued: false,
            message: "Нет включённых правил.".into(),
        };
    }
    let roots = state.settings.lock().unwrap_or_else(|e| e.into_inner()).roots.clone();
    if roots.is_empty() {
        return JobsResult {
            preview: vec![],
            executable: 0,
            skipped: 0,
            enqueued: false,
            message: "Не задано ни одной папки — добавьте их в настройках.".into(),
        };
    }

    let ttl = Duration::from_secs(120);
    let mut recent = RECENT_AUTO.lock().unwrap_or_else(|e| e.into_inner());
    let map = recent.get_or_insert_with(HashMap::new);
    map.retain(|_, ts| ts.elapsed() < ttl);

    let mut seen = std::collections::HashSet::new();
    let mut candidates: Vec<FileFacts> = Vec::new();
    for p in changed {
        let key = p.to_lowercase();
        if map.contains_key(&key) || !seen.insert(key) {
            continue;
        }
        if let Some(f) = FileFacts::try_create(p) {
            candidates.push(f);
        }
    }
    if candidates.is_empty() {
        return JobsResult {
            preview: vec![],
            executable: 0,
            skipped: 0,
            enqueued: false,
            message: String::new(),
        };
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let engine = plugins::engine_with_plugins();
    let mut operations: Vec<PlannedOperation> = Vec::new();
    for rule in &rules {
        operations.extend(engine.plan_rule(rule, &candidates, &roots, now));
    }
    let executable = operations.iter().filter(|o| o.is_executable()).count();
    let skipped = operations.len() - executable;
    let preview = operations
        .iter()
        .map(|o| PreviewRowDto {
            rule_name: o.rule.name.clone(),
            source: o.source_path.clone(),
            destination: o.destination_path.clone(),
            reason: o.skip_reason.clone(),
            blocked: !o.is_executable(),
        })
        .collect();

    if dry_run || executable == 0 {
        return JobsResult {
            preview,
            executable,
            skipped,
            enqueued: false,
            message: if executable > 0 {
                format!("Проверка без применения: {executable} к изменению, {skipped} пропущено.")
            } else {
                String::new()
            },
        };
    }

    // Помечаем исходные и целевые пути, чтобы не запускать цикл повторно.
    for op in operations.iter().filter(|o| o.is_executable()) {
        map.insert(op.source_path.to_lowercase(), Instant::now());
        map.insert(op.destination_path.to_lowercase(), Instant::now());
    }
    drop(recent);

    let enqueued = executor.enqueue(operations, false);
    JobsResult {
        preview,
        executable,
        skipped,
        enqueued,
        message: format!("Автоприменение: {executable} операций."),
    }
}

fn collect_candidates(roots: &[String], max: usize) -> Vec<FileFacts> {
    let mut facts: Vec<FileFacts> = Vec::new();
    let mut seen: std::collections::HashSet<String> = Default::default();

    for root in roots {
        if !std::path::Path::new(root).is_dir() {
            continue;
        }

        // Рекурсивный обход без следования симлинкам.
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            if facts.len() >= max {
                return facts;
            }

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
                    if facts.len() >= max {
                        return facts;
                    }
                    if seen.insert(path_str.to_lowercase()) {
                        if let Some(f) = FileFacts::try_create(&path_str) {
                            facts.push(f);
                        }
                    }
                }
            }
        }
    }

    facts
}

fn to_dto(rule: FileRule) -> RuleDto {
    let description = rule.describe();
    RuleDto {
        description,
        rule: rule.clone(),
        id: rule.id,
        name: rule.name.clone(),
        enabled: rule.enabled,
    }
}

/// Журнал (список записей).
#[derive(Serialize)]
pub struct JournalResult {
    pub entries: Vec<JournalEntry>,
}

#[tauri::command]
pub fn cmd_journal(state: State<'_, std::sync::Arc<AppState>>, active_only: bool) -> JournalResult {
    JournalResult {
        entries: repos::journal_load(&state, active_only, 200),
    }
}

/// Откат выбранных записей (или последней, если entries пуст).
#[tauri::command]
pub fn cmd_undo(
    state: State<'_, std::sync::Arc<AppState>>,
    entries: Option<Vec<JournalEntry>>,
) -> UndoCommandResult {
    let report = match entries {
        Some(list) if !list.is_empty() => undo::undo_selected(&state, list),
        _ => undo::undo_last(&state),
    };

    UndoCommandResult {
        undone: report.undone_count(),
        total: report.reports.len(),
    }
}

#[derive(Serialize)]
pub struct UndoCommandResult {
    pub undone: usize,
    pub total: usize,
}

#[derive(Serialize)]
pub struct PluginDto {
    pub id: String,
    pub title: String,
}

#[derive(Serialize)]
pub struct PluginsResult {
    pub plugins: Vec<PluginDto>,
    pub conditions: Vec<String>,
    pub actions: Vec<String>,
}

/// Список Rust-плагинов и возможностей движка правил.
#[tauri::command]
pub fn cmd_plugins() -> PluginsResult {
    let engine = plugins::engine_with_plugins();
    PluginsResult {
        plugins: plugins::default_plugins()
            .iter()
            .map(|p| PluginDto {
                id: p.id().to_string(),
                title: p.title().to_string(),
            })
            .collect(),
        conditions: engine.condition_ids().into_iter().map(String::from).collect(),
        actions: engine.action_ids().into_iter().map(String::from).collect(),
    }
}

/// Отчёт о фоновом завершении задачи (передаётся во фронтенд через событие).
#[allow(dead_code)]
pub fn report_to_rows(report: &engine::JobReport) -> Vec<PreviewRowDto> {
    report
        .reports
        .iter()
        .map(|r| PreviewRowDto {
            rule_name: r.operation.rule.name.clone(),
            source: r.operation.source_path.clone(),
            destination: r.operation.destination_path.clone(),
            reason: match r.result {
                OperationResult::Applied => None,
                OperationResult::Simulated => None,
                OperationResult::Failed => Some(r.message.clone().unwrap_or_else(|| "ошибка".into())),
                OperationResult::Skipped => r.message.clone(),
            },
            blocked: matches!(r.result, OperationResult::Skipped | OperationResult::Failed),
        })
        .collect()
}