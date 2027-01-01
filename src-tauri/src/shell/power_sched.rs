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
    /// Условие запуска: time | idle | battery_low.
    pub trigger_kind: String,
    /// Значение условия: минуты простоя или порог заряда, %.
    pub trigger_value: i64,
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn ensure_schema(conn: &rusqlite::Connection) {
    let _ = conn.execute_batch(POWER_SCHEMA);
    // Миграция старых таблиц: колонки условий запуска.
    let _ = conn.execute("ALTER TABLE power_schedules ADD COLUMN trigger_kind TEXT NOT NULL DEFAULT 'time'", []);
    let _ = conn.execute("ALTER TABLE power_schedules ADD COLUMN trigger_value INTEGER NOT NULL DEFAULT 0", []);
}

fn validate_action(action: &str) -> Result<(), String> {
    match action {
        "sleep" | "lock" | "shutdown" => Ok(()),
        _ => Err("Неизвестное действие: доступны sleep, lock, shutdown".into()),
    }
}

fn validate_trigger(kind: &str, value: i64) -> Result<(), String> {
    match kind {
        "time" => Ok(()),
        "idle" => {
            if (1..=1440).contains(&value) {
                Ok(())
            } else {
                Err("Условие «при простое»: от 1 до 1440 минут".into())
            }
        }
        "battery_low" => {
            if (5..=50).contains(&value) {
                Ok(())
            } else {
                Err("Условие «при низком заряде»: от 5 до 50 %".into())
            }
        }
        _ => Err("Неизвестное условие запуска".into()),
    }
}

fn list_inner(state: &AppState) -> Vec<PowerSchedule> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, action, run_at, repeat_daily, created_at, trigger_kind, trigger_value FROM power_schedules ORDER BY run_at ASC, id ASC",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| Ok(PowerSchedule {
            id: r.get(0)?,
            action: r.get(1)?,
            run_at: r.get(2)?,
            repeat_daily: r.get::<_, i64>(3)? != 0,
            created_at: r.get(4)?,
            trigger_kind: r.get::<_, Option<String>>(5)?.unwrap_or_else(|| "time".into()),
            trigger_value: r.get::<_, Option<i64>>(6)?.unwrap_or(0),
        })) {
            out.extend(rows.flatten());
        }
    }
    out
}

/// Секунд без ввода мыши/клавиатуры (WinAPI GetLastInputInfo).
#[cfg(windows)]
fn idle_secs() -> u64 {
    #[repr(C)]
    struct LastInputInfo {
        cb_size: u32,
        dw_time: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
        fn GetTickCount() -> u32;
    }
    unsafe {
        let mut lii = LastInputInfo {
            cb_size: std::mem::size_of::<LastInputInfo>() as u32,
            dw_time: 0,
        };
        if GetLastInputInfo(&mut lii) == 0 {
            return 0;
        }
        (GetTickCount().wrapping_sub(lii.dw_time) as u64) / 1000
    }
}

#[cfg(not(windows))]
fn idle_secs() -> u64 {
    0
}

/// Системная батарея: (заряд %, заряжается ли). None — батареи нет.
#[cfg(windows)]
fn system_battery() -> Option<(u8, bool)> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut st = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut st) }.is_ok() {
        let no_battery = (st.BatteryFlag & 128) != 0;
        let pct = st.BatteryLifePercent;
        if !no_battery && pct <= 100 {
            let charging = st.ACLineStatus == 1 || (st.BatteryFlag & 8) != 0;
            return Some((pct, charging));
        }
    }
    None
}

#[cfg(not(windows))]
fn system_battery() -> Option<(u8, bool)> {
    None
}

pub fn start_scheduler(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(1000));
        let state = app.state::<Arc<AppState>>().inner().clone();
        let now = now_secs();
        let mut jobs: Vec<(String, i64, bool)> = Vec::new();
        let mut trigger_jobs: Vec<String> = Vec::new();
        {
            let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
            ensure_schema(&conn);
            let mut rows: Vec<(i64, String, i64, i64)> = Vec::new();
            if let Ok(mut stmt) = conn.prepare(
                "SELECT id, action, run_at, repeat_daily FROM power_schedules WHERE trigger_kind = 'time' AND run_at <= ?1 ORDER BY run_at ASC",
            ) {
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

            // Условия-триггеры: простой и низкий заряд батареи (одноразовые).
            let mut trig: Vec<(i64, String, String, i64)> = Vec::new();
            if let Ok(mut stmt) = conn.prepare(
                "SELECT id, action, trigger_kind, trigger_value FROM power_schedules WHERE trigger_kind IN ('idle', 'battery_low') ORDER BY id ASC",
            ) {
                if let Ok(mapped) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                        r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                    ))
                }) {
                    trig.extend(mapped.flatten());
                }
            }
            if !trig.is_empty() {
                let idle = idle_secs();
                let battery = system_battery();
                for (id, action, kind, value) in trig {
                    let fire = match kind.as_str() {
                        "idle" => value > 0 && idle >= (value as u64).saturating_mul(60),
                        "battery_low" => match battery {
                            Some((pct, charging)) => !charging && (pct as i64) <= value,
                            None => false,
                        },
                        _ => false,
                    };
                    if fire && validate_action(&action).is_ok() {
                        let _ = conn.execute("DELETE FROM power_schedules WHERE id = ?1", rusqlite::params![id]);
                        trigger_jobs.push(action);
                    }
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
        for action in trigger_jobs {
            let result = execute_action(&action);
            match result {
                Ok(msg) => notify(&app, "DeskPilot — расписание", &format!("Сработало условие. {msg}")),
                Err(e) => notify(&app, "DeskPilot — расписание", &format!("Не удалось выполнить действие: {e}")),
            }
        }
    });
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    crate::shell::widgets::feed_push("Расписание", &format!("{title} — {body}"));
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

fn execute_action(action: &str) -> Result<String, String> {
    validate_action(action)?;
    match action {
        "sleep" => {
            let mut cmd = std::process::Command::new("rundll32.exe");
            cmd.args(["powrprof.dll,SetSuspendState", "0,1,0"]);
            crate::shell::hide_console(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
            Ok("Компьютер переводится в спящий режим.".into())
        }
        "lock" => {
            let mut cmd = std::process::Command::new("rundll32.exe");
            cmd.args(["user32.dll,LockWorkStation"]);
            crate::shell::hide_console(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
            Ok("Экран блокируется.".into())
        }
        "shutdown" => {
            let mut cmd = std::process::Command::new("shutdown");
            cmd.args(["/s", "/t", "15"]);
            crate::shell::hide_console(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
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
    run_at: Option<i64>,
    daily: Option<bool>,
    trigger_kind: Option<String>,
    trigger_value: Option<i64>,
) -> Result<Vec<PowerSchedule>, String> {
    validate_action(&action)?;
    let kind = trigger_kind.unwrap_or_else(|| "time".to_string()).trim().to_lowercase();
    let value = trigger_value.unwrap_or(0);
    validate_trigger(&kind, value)?;
    let now = now_secs();
    let stored_run_at = if kind == "time" {
        let ra = run_at.unwrap_or(0);
        if ra <= now {
            return Err("Время уже прошло — выберите будущее время".into());
        }
        if ra - now > 366 * 86_400 {
            return Err("Слишком далёкая дата — максимум год".into());
        }
        ra
    } else {
        // Для условий-триггеров время не нужно: они срабатывают при выполнении условия.
        0
    };
    let daily_flag = if kind == "time" && daily.unwrap_or(false) { 1i64 } else { 0i64 };
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        conn.execute(
            "INSERT INTO power_schedules (action, run_at, repeat_daily, created_at, trigger_kind, trigger_value) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![action, stored_run_at, daily_flag, now, kind, value],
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
    let mut cmd = std::process::Command::new("shutdown");
    cmd.args(["/a"]);
    crate::shell::hide_console(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok("Запланированное Windows выключение отменено.".into())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if msg.is_empty() { "Нет запланированного выключения Windows.".into() } else { msg })
    }
}
