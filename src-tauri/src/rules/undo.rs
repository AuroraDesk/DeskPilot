use crate::core::path_guard::PathGuard;
use crate::data::repos::{self, JournalEntry};
use crate::data::AppState;

/// Результат отката одной записи.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UndoResult {
    Undone,
    Skipped,
    Failed,
}

#[derive(Clone, Debug)]
pub struct UndoEntryReport {
    #[allow(dead_code)]
    pub entry: JournalEntry,
    pub result: UndoResult,
    #[allow(dead_code)]
    pub message: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UndoReport {
    pub reports: Vec<UndoEntryReport>,
}

impl UndoReport {
    pub fn undone_count(&self) -> usize {
        self.reports
            .iter()
            .filter(|r| r.result == UndoResult::Undone)
            .count()
    }
}

/// Откат записей журнала: новейшие первыми.
pub fn undo_selected(state: &AppState, entries: Vec<JournalEntry>) -> UndoReport {
    let roots: Vec<String> = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .roots
        .clone();

    let mut sorted = entries;
    sorted.sort_by(|a, b| b.id.cmp(&a.id)); // новее первым

    let mut reports = Vec::with_capacity(sorted.len());

    for entry in &sorted {
        let report = undo_one(state, entry, &roots);
        reports.push(report);
    }

    UndoReport { reports }
}

/// Откатывает последнюю активную запись.
pub fn undo_last(state: &AppState) -> UndoReport {
    match repos::journal_load_active_latest(state) {
        Some(entry) => undo_selected(state, vec![entry]),
        None => UndoReport::default(),
    }
}

fn undo_one(state: &AppState, entry: &JournalEntry, roots: &[String]) -> UndoEntryReport {
    let skip = |msg: &str| UndoEntryReport {
        entry: entry.clone(),
        result: UndoResult::Skipped,
        message: Some(msg.to_string()),
    };

    if entry.undone {
        return skip("уже отменено");
    }

    if entry.op != "move" && entry.op != "rename" {
        return skip("неизвестная операция");
    }

    // move/rename откатываются при помощи переименования обратно.
    let source = &entry.source_path; // исходное место (куда вернуть)
    let current = &entry.destination_path; // где сейчас лежит

    // Проверка корней: оба пути должны быть внутри белого списка.
    if !PathGuard::is_allowed(source, roots) || !PathGuard::is_allowed(current, roots) {
        return skip("вне белого списка");
    }

    // Файл должен и сейчас быть в новом месте, а исходное место — свободно.
    if !std::path::Path::new(current).exists() {
        return skip("файл уже не на месте");
    }

    if std::path::Path::new(source).exists() {
        return skip("исходное место занято");
    }

    match std::fs::rename(current, source) {
        Ok(()) => {
            repos::journal_mark_undone(state, entry.id);
            UndoEntryReport {
                entry: entry.clone(),
                result: UndoResult::Undone,
                message: None,
            }
        }
        Err(e) => UndoEntryReport {
            entry: entry.clone(),
            result: UndoResult::Failed,
            message: Some(e.to_string()),
        },
    }
}