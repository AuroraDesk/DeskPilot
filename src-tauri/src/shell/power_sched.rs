//! Планировщик действий с питанием: сон, блокировка экрана, выключение компьютера.
//! Хранит задачи в SQLite (power_schedules), проверяет раз в секунду и выполняет
//! действие в заданное время (через N минут или в заданное локальное время).

use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

use crate::data::AppState;

const POWER_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS power_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    action TEXT NOT NULL,
    run_at INTEGER NOT NULL,
    repeat_daily INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
"#;

#[derive(Clone, Serialize)]
pub struct PowerSchedule {
    pub id: i64,
    pub action: String,
    pub run_at: i64,
    pub repeat_daily: bool,
    pub created_at: i64,
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn ensure_schema(conn: &rusqlite::Connection) {
    let _ = conn.execute_batch(POWER_SCHEMA);
}

fn validate_action(action: &str) -> Result<(), String> {
    match action {
        "sleep" | "lock" | "shutdown" => Ok(()),
        _ => Err("Неизвестное действие: доступны sleep, lock, shutdown".into()),
    }
}

fn list_inner(state: &AppState) -> Vec<PowerSchedule> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, action, run_at, repeat_daily, created_at FROM power_schedules ORDER BY run_at ASC, id ASC",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok(PowerSchedule {
            id: r.get(0)?,
            action: r.get(1)?,
            run_at: r.get(2)?,
            repeat_daily: r.get::<_, i64>(3)? != 0,
            created_at: r.get(4)?,
        })) {
            out.extend(rows.flatten());
        }
    }
    out
}

pub fn start_scheduler(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(1000));
        let state = app.state::<Arc<AppState>>().inner().clone();
        let now = now_secs();
        let mut jobs: Vec<(String, i64, bool)> = Vec::new();
        {
            let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
            ensure_schema(&conn);
            let mut rows: Vec<(i64, String, i64, i64)> = Vec::new();
            if let Ok(mut stmt) = conn.prepare("SELECT id, action, run_at, repeat_daily FROM power_schedules WHERE run_at <= ?1 ORDER BY run_at ASC") {
                if let Ok(mapped) = stmt.query_map(rusqlite::params![now], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))
                }) {
                    rows.extend(mapped.flatten());
                }
            }
            for (id, action, run_at, daily) in rows {
                let late = now - run_at;
                let mut next_run: Option<i64> = None;
                if daily != 0 {
                    let mut nr = run_at + 86_400;
                    while nr <= now { nr += 86_400; }
                    next_run = Some(nr);
                    let _ = conn.execute("UPDATE power_schedules SET run_at = ?2 WHERE id = ?1", rusqlite::params![id, nr]);
                } else {
                    let _ = conn.execute("DELETE FROM power_schedules WHERE id = ?1", rusqlite::params![id]);
                }
                // Если программа была закрыта и задача просрочена больше чем на 5 минут,
                // не выполняем её внезапно при запуске (кроме ежедневных — они переносятся на следующий день).
                if late <= 300 && validate_action(&action).is_ok() {
                    jobs.push((action, run_at, daily != 0));
                } else if next_run.is_some() {
                    notify(&app, "DeskPilot — расписание", "Пропущенное ежедневное действие перенесено на следующий день.");
                }
            }
        }
        for (action, _run_at, _daily) in jobs {
            let result = execute_action(&action);
            match result {
                Ok(msg) => notify(&app, "DeskPilot — расписание", &msg),
                Err(e) => notify(&app, "DeskPilot — расписание", &format!("Не удалось выполнить действие: {e}")),
            }
        }
    });
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

fn execute_action(action: &str) -> Result<String, String> {
    validate_action(action)?;
    match action {
        "sleep" => {
            std::process::Command::new("rundll32.exe")
                .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok("Компьютер переводится в спящий режим.".into())
        }
        "lock" => {
            std::process::Command::new("rundll32.exe")
                .args(["user32.dll,LockWorkStation"])
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok("Экран блокируется.".into())
        }
        "shutdown" => {
            std::process::Command::new("shutdown")
                .args(["/s", "/t", "15"])
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok("Компьютер будет выключен через 15 секунд. Отмена — кнопка «Отменить выключение Windows» в разделе «Расписание» или команда shutdown /a.".into())
        }
        _ => unreachable!(),
    }
}

#[tauri::command]
pub fn cmd_power_list(state: State<'_, Arc<AppState>>) -> Vec<PowerSchedule> {
    list_inner(state.inner())
}

#[tauri::command]
pub fn cmd_power_add(
    state: State<'_, Arc<AppState>>,
    action: String,
    run_at: i64,
    daily: Option<bool>,
) -> Result<Vec<PowerSchedule>, String> {
    validate_action(&action)?;
    let now = now_secs();
    if run_at <= now {
        return Err("Время уже прошло — выберите будущее время".into());
    }
    if run_at - now > 366 * 86_400 {
        return Err("Слишком далёкая дата — максимум год".into());
    }
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        conn.execute(
            "INSERT INTO power_schedules (action, run_at, repeat_daily, created_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![action, run_at, if daily.unwrap_or(false) { 1i64 } else { 0i64 }, now],
        ).map_err(|e| format!("Не удалось сохранить расписание: {e}"))?;
    }
    Ok(list_inner(state.inner()))
}

#[tauri::command]
pub fn cmd_power_cancel(state: State<'_, Arc<AppState>>, id: i64) -> Vec<PowerSchedule> {
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        let _ = conn.execute("DELETE FROM power_schedules WHERE id = ?1", rusqlite::params![id]);
    }
    list_inner(state.inner())
}

#[tauri::command]
pub fn cmd_power_cancel_all(state: State<'_, Arc<AppState>>) -> Vec<PowerSchedule> {
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        let _ = conn.execute("DELETE FROM power_schedules", []);
    }
    Vec::new()
}

#[tauri::command]
pub fn cmd_power_now(action: String) -> Result<String, String> {
    execute_action(&action)
}

#[tauri::command]
pub fn cmd_power_cancel_system_shutdown() -> Result<String, String> {
    let out = std::process::Command::new("shutdown").args(["/a"]).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok("Запланированное Windows выключение отменено.".into())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if msg.is_empty() { "Нет запланированного выключения Windows.".into() } else { msg })
    }
}
