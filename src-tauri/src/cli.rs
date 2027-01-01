//! Консольный интерфейс DeskPilot (headless): поиск, органайзер, правила, журнал.
//!
//! Используется бинарём `deskpilot-cli` и не требует GUI/WebView2.

use std::io::Write;

use crate::data::repos::{self, JournalEntry};
use crate::data::AppState;
use crate::rules::engine::RuleExecutor;
use crate::rules::models::FileRule;
use crate::rules;
use crate::search;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Разобранная команда из argv[1..].
pub enum CliCommand {
    Search { query: String, limit: usize },
    Recent { limit: usize },
    Organize { dry_run: bool },
    RulesList,
    RulesExport { path: String },
    RulesImport { path: String },
    Journal { active_only: bool },
    Reindex,
    Plugins,
    Undo,
    Battery,
    HidDebug,
    Info,
    Help,
}

/// Разбирает аргументы командной строки.
pub fn parse_args(args: &[String]) -> Result<CliCommand, String> {
    let mut iter = args.iter();
    let sub = iter
        .next()
        .map(|s| s.as_str())
        .ok_or_else(|| "нет подкоманды — используйте 'help'".to_string())?;

    match sub {
        "search" => {
            let query = iter.next().cloned().unwrap_or_default();
            let mut limit = 30usize;
            if let Some(n) = take_flag_value(&mut iter, "-n", "--limit") {
                limit = n.parse().map_err(|_| "неверный -n".to_string())?;
            }
            Ok(CliCommand::Search { query, limit })
        }
        "recent" => {
            let mut limit = 30usize;
            if let Some(n) = take_flag_value(&mut iter, "-n", "--limit") {
                limit = n.parse().map_err(|_| "неверный -n".to_string())?;
            }
            Ok(CliCommand::Recent { limit })
        }
        "organize" => {
            let dry_run = iter.any(|a| a == "--dry-run");
            Ok(CliCommand::Organize { dry_run })
        }
        "rules" => match iter.next().map(|s| s.as_str()) {
            Some("list") => Ok(CliCommand::RulesList),
            Some("export") => Ok(CliCommand::RulesExport {
                path: iter
                    .next()
                    .ok_or_else(|| "укажите путь для экспорта".to_string())?
                    .clone(),
            }),
            Some("import") => Ok(CliCommand::RulesImport {
                path: iter
                    .next()
                    .ok_or_else(|| "укажите путь для импорта".to_string())?
                    .clone(),
            }),
            _ => Err("rules: подкоманды list|export <path>|import <path>".to_string()),
        },
        "journal" => {
            let active_only = iter.any(|a| a == "--active");
            Ok(CliCommand::Journal { active_only })
        }
        "reindex" => Ok(CliCommand::Reindex),
        "plugins" => Ok(CliCommand::Plugins),
        "undo" => Ok(CliCommand::Undo),
        "battery" => Ok(CliCommand::Battery),
        "hid-debug" => Ok(CliCommand::HidDebug),
        "info" => Ok(CliCommand::Info),
        "help" | "-h" | "--help" => Ok(CliCommand::Help),
        other => Err(format!("неизвестная подкоманда: {other} — 'help' для списка")),
    }
}

fn take_flag_value<'a, I: Iterator<Item = &'a String>>(
    iter: &mut I,
    short: &str,
    long: &str,
) -> Option<String> {
    let mut prev: Option<String> = None;
    while let Some(arg) = iter.next() {
        if arg == short || arg == long {
            return iter.next().cloned();
        }
        prev = Some(arg.clone());
    }
    let _ = prev;
    None
}

/// Выполняет команду; возвращает код завершения.
/// Флаг `--json` в любом месте аргументов включает машиночитаемый вывод.
pub fn run_cli(args: &[String]) -> i32 {
    let json = args.iter().any(|a| a == "--json");
    let filtered: Vec<String> = args.iter().filter(|a| *a != "--json").cloned().collect();

    match parse_args(&filtered) {
        Err(e) => {
            eprintln!("Ошибка: {e}");
            print_help();
            2
        }
        Ok(cmd) => match execute(cmd, json) {
            Ok(code) => code,
            Err(e) => {
                eprintln!("Ошибка: {e}");
                1
            }
        },
    }
}

fn execute(cmd: CliCommand, json: bool) -> Result<i32, String> {
    match cmd {
        CliCommand::Help => {
            print_help();
            Ok(0)
        }
        CliCommand::HidDebug => {
            for line in crate::shell::hid_battery::debug_scan() {
                println!("{line}");
            }
            Ok(0)
        }
        CliCommand::Battery => {
            let snap = crate::shell::battery::scan_all(20, true);
            if json {
                println!("{}", serde_json::to_string(&snap).map_err(|e| e.to_string())?);
                return Ok(0);
            }
            if snap.devices.is_empty() {
                println!("Устройства с зарядом не найдены.");
                return Ok(1);
            }
            for d in &snap.devices {
                match d.level {
                    Some(l) => println!("{} — {}% ({}, {})", d.name, l, d.kind, d.source),
                    None => println!("{} — заряд недоступен ({}, {})", d.name, d.kind, d.source),
                }
            }
            Ok(0)
        }
        CliCommand::Info => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let roots = state.settings.lock().unwrap_or_else(|e| e.into_inner()).roots.clone();
            if json {
                let v = serde_json::json!({
                    "version": APP_VERSION,
                    "data_dir": state.paths.data_directory,
                    "roots": roots,
                });
                println!("{}", v);
                return Ok(0);
            }
            println!("DeskPilot CLI v{APP_VERSION}");
            println!("База: {}", state.paths.data_directory);
            println!("Папки ({}):", roots.len());
            for root in &roots {
                println!("  {root}");
            }
            Ok(0)
        }
        CliCommand::Search { query, limit } => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let results = search::search(&state, &query, limit);
            if json {
                println!("{}", serde_json::to_string(&results).map_err(|e| e.to_string())?);
                return Ok(if results.is_empty() { 1 } else { 0 });
            }
            if results.is_empty() {
                println!("Ничего не найдено.");
                return Ok(1);
            }
            for r in &results {
                println!("{}", r.path);
            }
            println!();
            println!("Найдено: {}", results.len());
            Ok(0)
        }
        CliCommand::Recent { limit } => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let results = search::recent(&state, limit);
            if json {
                println!("{}", serde_json::to_string(&results).map_err(|e| e.to_string())?);
                return Ok(if results.is_empty() { 1 } else { 0 });
            }
            if results.is_empty() {
                println!("Нет недавних элементов.");
                return Ok(1);
            }
            for r in &results {
                println!("{}", r.path);
            }
            Ok(0)
        }
        CliCommand::Organize { dry_run } => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let state = std::sync::Arc::new(state);
            let executor = RuleExecutor::new(state.clone());
            let result = rules::run_rules(&state, &executor, dry_run);

            for row in &result.preview {
                if row.blocked {
                    println!(
                        "  [ПРОПУСК] {} -> {} ({})",
                        row.source,
                        row.destination,
                        row.reason.as_deref().unwrap_or("?")
                    );
                } else {
                    println!("  [ГОТОВО] {} -> {}", row.source, row.destination);
                }
            }
            println!();
            println!("{}", result.message);
            Ok(if result.executable > 0 { 0 } else { 1 })
        }
        CliCommand::Reindex => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let n = search::files::rebuild_index(&state);
            if json {
                println!("{}", serde_json::json!({ "indexed": n }));
                return Ok(0);
            }
            println!("Индекс перестроен: {n} файлов.");
            Ok(0)
        }
        CliCommand::RulesList => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let rules = repos::rules_load(&state);
            if json {
                println!("{}", serde_json::to_string(&rules).map_err(|e| e.to_string())?);
                return Ok(if rules.is_empty() { 1 } else { 0 });
            }
            if rules.is_empty() {
                println!("Правил нет.");
                return Ok(1);
            }
            for rule in &rules {
                let status = if rule.enabled { "вкл" } else { "выкл" };
                println!("[{}] #{} {}", status, rule.id, rule.describe());
            }
            Ok(0)
        }
        CliCommand::RulesExport { path } => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let rules = repos::rules_load(&state);
            let json = serde_json::to_string_pretty(&rules)
                .map_err(|e| format!("сериализация: {e}"))?;
            std::fs::write(&path, json).map_err(|e| format!("запись {path}: {e}"))?;
            println!("Экспортировано правил: {} в {path}", rules.len());
            Ok(0)
        }
        CliCommand::RulesImport { path } => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let text = std::fs::read_to_string(&path).map_err(|e| format!("чтение {path}: {e}"))?;
            let rules: Vec<FileRule> = serde_json::from_str(&text)
                .map_err(|e| format!("JSON {path}: {e}"))?;
            let mut imported = 0usize;
            for rule in rules {
                if repos::rules_save(&state, &rule).is_some() {
                    imported += 1;
                }
            }
            println!("Импортировано правил: {imported}");
            Ok(if imported > 0 { 0 } else { 1 })
        }
        CliCommand::Journal { active_only } => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let entries: Vec<JournalEntry> =
                repos::journal_load(&state, active_only, 200);
            if json {
                println!("{}", serde_json::to_string(&entries).map_err(|e| e.to_string())?);
                return Ok(if entries.is_empty() { 1 } else { 0 });
            }
            if entries.is_empty() {
                println!("Журнал пуст.");
                return Ok(1);
            }
            for e in &entries {
                let undone = if e.undone { " (отменено)" } else { "" };
                println!(
                    "#{} {} {} -> {}{}",
                    e.id, e.ts, e.source_path, e.destination_path, undone
                );
            }
            Ok(0)
        }
        CliCommand::Plugins => {
            let engine = rules::plugins::engine_with_plugins();
            let plugins: Vec<serde_json::Value> = rules::plugins::default_plugins()
                .iter()
                .map(|p| serde_json::json!({ "id": p.id(), "title": p.title() }))
                .collect();
            if json {
                let v = serde_json::json!({
                    "plugins": plugins,
                    "conditions": engine.condition_ids(),
                    "actions": engine.action_ids(),
                });
                println!("{v}");
                return Ok(0);
            }
            println!("Плагины движка правил ({}):", plugins.len());
            for p in rules::plugins::default_plugins() {
                println!("  {} — {}", p.id(), p.title());
            }
            println!("Условия: {}", engine.condition_ids().join(", "));
            println!("Действия: {}", engine.action_ids().join(", "));
            Ok(0)
        }
        CliCommand::Undo => {
            let state = AppState::init_paths().map_err(|e| e.to_string())?;
            let report = rules::undo::undo_last(&state);
            let undone = report.undone_count();
            if json {
                println!("{}", serde_json::json!({ "undone": undone, "total": report.reports.len() }));
                return Ok(if undone > 0 { 0 } else { 1 });
            }
            if report.reports.is_empty() {
                println!("Нечего откатывать.");
                return Ok(1);
            }
            println!("Откачено записей: {undone} из {}", report.reports.len());
            Ok(if undone > 0 { 0 } else { 1 })
        }
    }
}

fn print_help() {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "DeskPilot CLI v{APP_VERSION}
Локальный помощник рабочего стола (headless).

Использование (флаг --json в любом месте — машиночитаемый вывод):
  deskpilot-cli search <запрос> [-n N]     поиск файлов и приложений
  deskpilot-cli recent [-n N]              недавние элементы
  deskpilot-cli organize [--dry-run]       прогнать включённые правила
  deskpilot-cli rules list                 список правил
  deskpilot-cli rules export <файл.json>   экспорт правил
  deskpilot-cli rules import <файл.json>   импорт правил
  deskpilot-cli journal [--active]         журнал изменений
  deskpilot-cli undo                       откатить последнее изменение
  deskpilot-cli reindex                    перестроить индекс файлов
  deskpilot-cli plugins                    плагины и возможности движка
  deskpilot-cli battery                    заряд устройств (BLE, USB-донглы Logitech)
  deskpilot-cli info                       информация о данных
  deskpilot-cli help                       эта справка"
    );
}