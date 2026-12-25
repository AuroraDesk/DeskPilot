use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::thread;

use crate::core::path_guard::PathGuard;
use crate::data::AppState;
use crate::rules::models::*;

/// Результат одной операции.
#[derive(Clone, Debug, PartialEq)]
pub enum OperationResult {
    Applied,
    Simulated,
    Skipped,
    Failed,
}

/// Строка отчёта.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct OperationReport {
    pub operation: PlannedOperation,
    pub result: OperationResult,
    pub message: Option<String>,
}

/// Отчёт о всей задаче.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct JobReport {
    pub reports: Vec<OperationReport>,
    pub dry_run: bool,
}

impl JobReport {
    #[allow(dead_code)]
    pub fn applied_count(&self) -> usize {
        self.reports
            .iter()
            .filter(|r| matches!(r.result, OperationResult::Applied | OperationResult::Simulated))
            .count()
    }
    #[allow(dead_code)]
    pub fn failed_count(&self) -> usize {
        self.reports
            .iter()
            .filter(|r| r.result == OperationResult::Failed)
            .count()
    }
    #[allow(dead_code)]
    pub fn skipped_count(&self) -> usize {
        self.reports
            .iter()
            .filter(|r| r.result == OperationResult::Skipped)
            .count()
    }
}

/// Общий фоновый исполнитель правил: одна нить сериализует доступ к файлам.
#[allow(dead_code)]
pub struct RuleExecutor {
    sender: Sender<Job>,
    #[allow(dead_code)]
    state: Mutex<AppStatePtr>,
}

type AppStatePtr = std::sync::Arc<AppState>;

/// Внутренняя задача очереди.
struct Job {
    operations: Vec<PlannedOperation>,
    dry_run: bool,
}

impl RuleExecutor {
    pub fn new(state: AppStatePtr) -> Self {
        let (sender, receiver) = channel::<Job>();
        let worker_state = state.clone();

        thread::spawn(move || {
            while let Ok(job) = receiver.recv() {
                let report = Self::execute(&worker_state, &job);
                let _ = report;
            }
        });

        Self {
            sender,
            state: Mutex::new(state),
        }
    }

    /// Ставит задачу в очередь.
    pub fn enqueue(&self, operations: Vec<PlannedOperation>, dry_run: bool) -> bool {
        self.sender
            .send(Job { operations, dry_run })
            .is_ok()
    }

    /// Выполняет задачу последовательно; возвращает отчёт.
    fn execute(state: &AppState, job: &Job) -> JobReport {
        let mut reports = Vec::with_capacity(job.operations.len());

        for operation in &job.operations {
            let report = if job.dry_run {
                simulate(operation)
            } else {
                apply(state, operation)
            };
            reports.push(report);
        }

        JobReport {
            reports,
            dry_run: job.dry_run,
        }
    }
}

fn simulate(operation: &PlannedOperation) -> OperationReport {
    if operation.is_executable() {
        OperationReport {
            operation: operation.clone(),
            result: OperationResult::Simulated,
            message: None,
        }
    } else {
        OperationReport {
            operation: operation.clone(),
            result: OperationResult::Skipped,
            message: operation.skip_reason.clone(),
        }
    }
}

fn apply(state: &AppState, operation: &PlannedOperation) -> OperationReport {
    let skipped = |msg: &str| OperationReport {
        operation: operation.clone(),
        result: OperationResult::Skipped,
        message: Some(msg.to_string()),
    };

    if crate::shell::safe::path_is_safe(state, &operation.source_path)
        || crate::shell::safe::path_is_safe(state, &operation.destination_path)
    {
        return skipped("файл сейфа исключён из правил");
    }

    if !operation.is_executable() {
        return OperationReport {
            operation: operation.clone(),
            result: OperationResult::Skipped,
            message: operation.skip_reason.clone(),
        };
    }

    // Повторная проверка корней на момент исполнения.
    let roots: Vec<String> = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .roots
        .clone();

    if !PathGuard::is_allowed(&operation.source_path, &roots)
        || !PathGuard::is_allowed(&operation.destination_path, &roots)
    {
        return skipped("вне белого списка");
    }

    // Move должен оставаться на одном томе (иначе это копирование+удаление).
    if matches!(operation.rule.action.action_type, RuleActionType::Move)
        && !same_volume(&operation.source_path, &operation.destination_path)
    {
        return skipped("перемещение между дисками запрещено");
    }

    if !std::path::Path::new(&operation.source_path).exists() {
        return skipped("исходный файл исчез");
    }

    if std::path::Path::new(&operation.destination_path).exists() {
        return skipped("файл назначения уже существует");
    }

    // Журнал пишется до изменения.
    let op = match operation.rule.action.action_type {
        RuleActionType::Move => "move",
        RuleActionType::Rename => "rename",
    };

    let journal_id = crate::data::repos::journal_append(
        state,
        operation.rule.id,
        &operation.rule.name,
        op,
        &operation.source_path,
        &operation.destination_path,
    );

    // Выполняем: создаём папку назначения при необходимости.
    if let Some(parent) = std::path::Path::new(&operation.destination_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let result = std::fs::rename(&operation.source_path, &operation.destination_path);

    match result {
        Ok(()) => OperationReport {
            operation: operation.clone(),
            result: OperationResult::Applied,
            message: None,
        },
        Err(e) => {
            if let Some(id) = journal_id {
                crate::data::repos::journal_mark_undone(state, id);
            }
            OperationReport {
                operation: operation.clone(),
                result: OperationResult::Failed,
                message: Some(e.to_string()),
            }
        }
    }
}

fn same_volume(source: &str, destination: &str) -> bool {
    let src_root = std::path::Path::new(source)
        .ancestors()
        .last()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let dst_root = std::path::Path::new(destination)
        .ancestors()
        .last()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    src_root.eq_ignore_ascii_case(&dst_root)
}