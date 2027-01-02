//! Мониторинг заряда беспроводных устройств (BatteryHub):
//! Bluetooth LE Battery Service (мыши, наушники, клавиатуры, геймпады) и
//! системная батарея. Показывает заряд в трее, на компактной панели у панели
//! задач и в настройках, предупреждает о низком заряде.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::core::config::AppSettings;
use crate::data::AppState;

#[derive(Clone, Debug, Serialize)]
pub struct BatteryDevice {
    pub id: String,
    pub name: String,
    /// mouse | headphones | keyboard | gamepad | system | other
    pub kind: String,
    pub level: Option<u8>,
    pub charging: Option<bool>,
    /// ble | system
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct BatterySnapshot {
    pub devices: Vec<BatteryDevice>,
    pub updated_at: i64,
    pub threshold: u32,
}

fn cache() -> &'static Mutex<Option<BatterySnapshot>> {
    static C: OnceLock<Mutex<Option<BatterySnapshot>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

const HISTORY_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS battery_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id TEXT NOT NULL,
    name TEXT NOT NULL,
    level INTEGER,
    charging INTEGER,
    source TEXT,
    ts INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_battery_history_ts ON battery_history(ts);
"#;

#[derive(Clone, Debug, Serialize)]
pub struct BatteryHistoryPoint {
    pub id: i64,
    pub device_id: String,
    pub name: String,
    pub level: Option<u8>,
    pub charging: Option<bool>,
    pub source: String,
    pub ts: i64,
}

/// Записывает замеры в историю (хранится 7 дней, не более 8000 записей).
fn record_history(state: &AppState, snap: &BatterySnapshot) {
    if snap.updated_at <= 0 || snap.devices.is_empty() {
        return;
    }
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let _ = conn.execute_batch(HISTORY_SCHEMA);
    for d in &snap.devices {
        let level: Option<i64> = d.level.map(|l| l as i64);
        let charging: Option<i64> = d.charging.map(|c| if c { 1 } else { 0 });
        let _ = conn.execute(
            "INSERT INTO battery_history (device_id, name, level, charging, source, ts) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![d.id, d.name, level, charging, d.source, snap.updated_at],
        );
    }
    let cutoff = snap.updated_at - 7 * 86_400;
    let _ = conn.execute("DELETE FROM battery_history WHERE ts < ?1", rusqlite::params![cutoff]);
    let _ = conn.execute(
        "DELETE FROM battery_history WHERE id NOT IN (SELECT id FROM battery_history ORDER BY id DESC LIMIT 8000)",
        [],
    );
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn app_state<R: Runtime>(app: &AppHandle<R>) -> Option<std::sync::Arc<AppState>> {
    app.try_state::<std::sync::Arc<AppState>>().map(|s| s.inner().clone())
}

pub(crate) fn classify(name: &str) -> String {
    let n = name.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| n.contains(k));
    if has(&["mouse", "мыш", "mice"]) {
        "mouse".into()
    } else if has(&["headphone", "headset", "airpods", "earbuds", "buds", "наушник", "гарнитур"]) {
        "headphones".into()
    } else if has(&["keyboard", "клавиатур"]) {
        "keyboard".into()
    } else if has(&["gamepad", "controller", "xbox", "dualshock", "dualsense", "геймпад", "джойстик"]) {
        "gamepad".into()
    } else if let Some(rest) = n.strip_prefix("logitech ") {
        // Продукты Logitech: K… — клавиатуры, M…/MX… — мыши.
        let first = rest.chars().next().unwrap_or(' ');
        if rest.starts_with("mx keys") || rest.starts_with("mx mechanical") || rest.starts_with("craft") || first == 'k' {
            "keyboard".into()
        } else if rest.starts_with("mx master")
            || rest.starts_with("mx anywhere")
            || rest.starts_with("lift")
            || rest.starts_with("ergo")
            || first == 'm'
        {
            "mouse".into()
        } else {
            "other".into()
        }
    } else {
        "other".into()
    }
}

fn scan_lock() -> &'static Mutex<()> {
    static L: OnceLock<Mutex<()>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(()))
}

/// Полный скан устройств: системная батарея, Bluetooth LE Battery Service
/// и устройства через USB-донглы Logitech (HID++ / G435 LIGHTSPEED).
/// `force` — принудительно перечитать G435 (кратко прерывает её звук).
pub fn scan_all(threshold: u32, force: bool) -> BatterySnapshot {
    let _guard = scan_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut devices = Vec::new();
    #[cfg(windows)]
    {
        scan_system(&mut devices);
        scan_ble(&mut devices);
        devices.extend(super::hid_battery::scan(force));
    }
    let _ = force;
    BatterySnapshot {
        devices,
        updated_at: now_secs(),
        threshold,
    }
}

#[cfg(windows)]
fn scan_system(devices: &mut Vec<BatteryDevice>) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut st = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut st) }.is_ok() {
        let no_battery = (st.BatteryFlag & 128) != 0;
        let percent = st.BatteryLifePercent;
        if !no_battery && percent <= 100 {
            let charging = st.ACLineStatus == 1 || (st.BatteryFlag & 8) != 0;
            devices.push(BatteryDevice {
                id: "system-battery".into(),
                name: "Батарея устройства".into(),
                kind: "system".into(),
                level: Some(percent.min(100)),
                charging: Some(charging),
                source: "system".into(),
            });
        }
    }
}

#[cfg(windows)]
fn scan_ble(devices: &mut Vec<BatteryDevice>) {
    use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothLEDevice};
    use windows::Devices::Enumeration::DeviceInformation;

    let selector = match BluetoothLEDevice::GetDeviceSelector() {
        Ok(s) => s,
        Err(_) => return,
    };
    let collection = match tauri::async_runtime::block_on(async {
        let op = DeviceInformation::FindAllAsyncAqsFilter(&selector)?;
        op.await
    }) {
        Ok(c) => c,
        Err(_) => return,
    };
    let count = collection.Size().unwrap_or(0).min(48);
    for i in 0..count {
        let Ok(info) = collection.GetAt(i) else { continue };
        let Ok(id) = info.Id() else { continue };
        let info_name = info.Name().map(|s| s.to_string()).unwrap_or_default();
        let device = match tauri::async_runtime::block_on(async {
            let op = BluetoothLEDevice::FromIdAsync(&id)?;
            op.await
        }) {
            Ok(d) => d,
            Err(_) => continue,
        };
        if !matches!(device.ConnectionStatus(), Ok(BluetoothConnectionStatus::Connected)) {
            let _ = device.Close();
            continue;
        }
        let name = {
            let n = device.Name().map(|s| s.to_string()).unwrap_or_default();
            if n.trim().is_empty() { info_name.clone() } else { n }
        };
        let name = if name.trim().is_empty() {
            "Bluetooth-устройство".to_string()
        } else {
            name.trim().to_string()
        };
        let level = read_ble_battery(&device);
        let _ = device.Close();
        if let Some(level) = level {
            devices.push(BatteryDevice {
                id: format!("ble:{}", id.to_string()),
                name: name.clone(),
                kind: classify(&name),
                level: Some(level),
                charging: None,
                source: "ble".into(),
            });
        }
    }
}

#[cfg(windows)]
fn read_ble_battery(device: &windows::Devices::Bluetooth::BluetoothLEDevice) -> Option<u8> {
    use windows::Devices::Bluetooth::BluetoothCacheMode;
    use windows::Devices::Bluetooth::GenericAttributeProfile::{
        GattCharacteristicUuids, GattCommunicationStatus, GattServiceUuids,
    };
    use windows::Storage::Streams::DataReader;

    let services_result = tauri::async_runtime::block_on(async {
        let op = device.GetGattServicesWithCacheModeAsync(BluetoothCacheMode::Uncached)?;
        op.await
    })
    .ok()?;
    if services_result.Status().ok()? != GattCommunicationStatus::Success {
        return None;
    }
    let services = services_result.Services().ok()?;
    let battery_uuid = GattServiceUuids::Battery().ok()?;
    let level_uuid = GattCharacteristicUuids::BatteryLevel().ok()?;
    let count = services.Size().ok()?;
    for i in 0..count {
        let Ok(service) = services.GetAt(i) else { continue };
        let Ok(uuid) = service.Uuid() else { continue };
        if uuid != battery_uuid {
            continue;
        }
        let chars_result = tauri::async_runtime::block_on(async {
            let op = service.GetCharacteristicsAsync()?;
            op.await
        })
        .ok()?;
        if chars_result.Status().ok()? != GattCommunicationStatus::Success {
            return None;
        }
        let chars = chars_result.Characteristics().ok()?;
        let char_count = chars.Size().ok()?;
        for j in 0..char_count {
            let Ok(ch) = chars.GetAt(j) else { continue };
            let Ok(cuuid) = ch.Uuid() else { continue };
            if cuuid != level_uuid {
                continue;
            }
            let read_result = tauri::async_runtime::block_on(async {
                let op = ch.ReadValueAsync()?;
                op.await
            })
            .ok()?;
            if read_result.Status().ok()? != GattCommunicationStatus::Success {
                return None;
            }
            let buffer = read_result.Value().ok()?;
            let reader = DataReader::FromBuffer(&buffer).ok()?;
            let byte = reader.ReadByte().ok()?;
            let _ = reader.Close();
            return Some(byte.min(100));
        }
    }
    None
}

/// Публикует снимок: кэш, история, подсказка трея, событие для окон.
fn publish(app: &AppHandle, snap: BatterySnapshot) {
    if let Some(state) = app_state(app) {
        record_history(&state, &snap);
    }
    *cache().lock().unwrap_or_else(|e| e.into_inner()) = Some(snap.clone());
    update_tooltip(app, &snap);
    let _ = app.emit("battery-update", &snap);
}

fn update_tooltip(app: &AppHandle, snap: &BatterySnapshot) {
    if let Some(tray) = app.tray_by_id("deskpilot-tray") {
        let parts: Vec<String> = snap
            .devices
            .iter()
            .filter_map(|d| d.level.map(|l| format!("{} {}%", d.name, l)))
            .collect();
        let text = if parts.is_empty() {
            "DeskPilot — локальный помощник рабочего стола".to_string()
        } else {
            format!("DeskPilot · {}", parts.join(" · "))
        };
        let _ = tray.set_tooltip(Some(text.as_str()));
    }
}

fn notify_low(app: &AppHandle, details: &str, threshold: u32) {
    use tauri_plugin_notification::NotificationExt;
    let body = format!("Заряд ниже {threshold}%: {details}");
    crate::shell::widgets::feed_push("Батарея", &format!("DeskPilot — низкий заряд — {body}"));
    let _ = app
        .notification()
        .builder()
        .title("DeskPilot — низкий заряд")
        .body(body)
        .show();
}

fn notify_critical(app: &AppHandle, details: &str, threshold: u32) {
    use tauri_plugin_notification::NotificationExt;
    let body = format!("Критический заряд (ниже {threshold}%): {details}. Подключите зарядное устройство.");
    crate::shell::widgets::feed_push("Батарея", &format!("DeskPilot — критический заряд — {body}"));
    let _ = app
        .notification()
        .builder()
        .title("DeskPilot — критический заряд")
        .body(body)
        .show();
}

/// Фоновый мониторинг: скан раз в `battery_poll_secs`, уведомления о низком заряде.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_scan: Option<Instant> = None;
        let mut low_notified: HashMap<String, Instant> = HashMap::new();
        let mut crit_notified: HashMap<String, Instant> = HashMap::new();
        loop {
            let (enabled, threshold, critical, poll) = {
                let Some(state) = app_state(&app) else {
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                };
                let s = state.settings.lock().unwrap_or_else(|e| e.into_inner());
                let low = s.battery_low_threshold.clamp(5, 50);
                (
                    s.battery_monitor_enabled,
                    low,
                    s.battery_critical_threshold.clamp(5, low),
                    s.battery_poll_secs.clamp(30, 600),
                )
            };
            if !enabled {
                let had = cache().lock().unwrap_or_else(|e| e.into_inner()).take().is_some();
                if had {
                    publish(
                        &app,
                        BatterySnapshot {
                            devices: Vec::new(),
                            updated_at: now_secs(),
                            threshold,
                        },
                    );
                }
                last_scan = None;
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
            let due = last_scan
                .map(|t| t.elapsed().as_secs() >= poll as u64)
                .unwrap_or(true);
            if due {
                last_scan = Some(Instant::now());
                let snap = scan_all(threshold, false);
                publish(&app, snap.clone());
                let mut low_list: Vec<String> = Vec::new();
                let mut critical_list: Vec<String> = Vec::new();
                for d in &snap.devices {
                    if let Some(level) = d.level {
                        let charging = d.charging == Some(true);
                        let lvl = level as u32;
                        let is_low = lvl <= threshold && !charging;
                        let is_critical = lvl <= critical && !charging;
                        if is_critical {
                            let needed = crit_notified
                                .get(&d.id)
                                .map(|t| t.elapsed().as_secs() >= 1800)
                                .unwrap_or(true);
                            if needed {
                                crit_notified.insert(d.id.clone(), Instant::now());
                                critical_list.push(format!("{} — {}%", d.name, level));
                            }
                            low_notified.remove(&d.id);
                        } else if is_low {
                            let needed = low_notified
                                .get(&d.id)
                                .map(|t| t.elapsed().as_secs() >= 1800)
                                .unwrap_or(true);
                            if needed {
                                low_notified.insert(d.id.clone(), Instant::now());
                                low_list.push(format!("{} — {}%", d.name, level));
                            }
                            crit_notified.remove(&d.id);
                        } else {
                            low_notified.remove(&d.id);
                            crit_notified.remove(&d.id);
                        }
                    }
                }
                if !low_list.is_empty() {
                    notify_low(&app, &low_list.join(", "), threshold);
                }
                if !critical_list.is_empty() {
                    notify_critical(&app, &critical_list.join(", "), critical);
                }
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    });
}

/// Показать/скрыть компактную панель заряда у панели задач.
pub fn apply_bar<R: Runtime>(app: &AppHandle<R>, settings: &AppSettings) {
    let Some(w) = app.get_webview_window("batterybar") else { return };
    if settings.battery_monitor_enabled
        && settings.battery_bar_enabled
        && !crate::shell::fullscreen::is_active()
    {
        let (lw, lh) = bar_size(settings);
        let _ = w.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
            lw as f64, lh as f64,
        )));
        position_bar(&w, settings, lw, lh);
        let _ = w.show();
        crate::shell::desk::apply_window_layer(app, "batterybar", settings.battery_bar_desktop_only);
    } else {
        let _ = w.hide();
    }
}

fn bar_size(settings: &AppSettings) -> (u32, u32) {
    (
        settings.battery_bar_width.clamp(220, 720),
        settings.battery_bar_height.clamp(36, 140),
    )
}

fn position_bar<R: Runtime>(
    w: &tauri::WebviewWindow<R>,
    settings: &AppSettings,
    lw: u32,
    lh: u32,
) {
    let monitor = w
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten());
    let (px, py, pw, ph, scale) = match &monitor {
        Some(m) => {
            let a = m.work_area();
            (
                a.position.x,
                a.position.y,
                a.size.width as i32,
                a.size.height as i32,
                m.scale_factor(),
            )
        }
        None => (0, 0, 1920, 1040, 1.0),
    };
    let ww = (lw as f64 * scale).round() as i32;
    let wh = (lh as f64 * scale).round() as i32;
    let min_x = px;
    let max_x = (px + pw - ww).max(min_x);
    let min_y = py;
    let max_y = (py + ph - wh).max(min_y);
    let margin = (10.0 * scale) as i32;
    let pos = settings.battery_bar_position.as_str();
    // Свободная позиция (после перетаскивания или выбранная «Свободно»).
    let use_custom = settings.battery_bar_x >= 0
        && settings.battery_bar_y >= 0
        && (pos == "custom" || pos == "corner");
    let (x, y) = if use_custom {
        (
            settings.battery_bar_x.clamp(min_x, max_x),
            settings.battery_bar_y.clamp(min_y, max_y),
        )
    } else {
        let cx = (px + (pw - ww) / 2).max(min_x).min(max_x);
        let cy = (py + (ph - wh) / 2).max(min_y).min(max_y);
        match pos {
            "bottom" => (cx, (py + ph - wh - margin).max(min_y).min(max_y)),
            "top" => (cx, (py + margin).max(min_y).min(max_y)),
            "left" => ((px + margin).max(min_x).min(max_x), cy),
            "right" => ((px + pw - ww - margin).max(min_x).min(max_x), cy),
            _ => (
                (px + pw - ww - margin).max(min_x).min(max_x),
                (py + ph - wh - margin).max(min_y).min(max_y),
            ),
        }
    };
    let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
}

/// Включает/выключает режим «только на рабочем столе» для панели заряда.
pub fn set_desktop_only<R: Runtime>(app: &AppHandle<R>, desktop_only: bool) -> bool {
    let Some(state) = app_state(app) else { return desktop_only };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    s.battery_bar_desktop_only = desktop_only;
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
    }
    apply_bar(app, &s);
    let _ = app.emit("settings-updated", &s);
    s.battery_bar_desktop_only
}

/// Переключение панели заряда из меню трея.
pub fn toggle_bar<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app_state(app) else { return };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    s.battery_bar_enabled = !s.battery_bar_enabled;
    if s.battery_bar_enabled {
        s.battery_monitor_enabled = true;
    }
    s = s.sanitized();
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
    }
    apply_bar(app, &s);
    let _ = app.emit("settings-updated", &s);
}

/// Последний снимок заряда (если скан ещё не завершён — пустой).
#[tauri::command]
pub fn cmd_battery_list(state: State<'_, std::sync::Arc<AppState>>) -> BatterySnapshot {
    let threshold = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .battery_low_threshold;
    if let Some(snap) = cache().lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return snap;
    }
    BatterySnapshot {
        devices: Vec::new(),
        updated_at: 0,
        threshold,
    }
}

/// Принудительный скан (кнопка «Обновить сейчас»).
#[tauri::command]
pub fn cmd_battery_refresh(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(state) = app_state(&app) else { return };
        let (enabled, threshold) = {
            let s = state.settings.lock().unwrap_or_else(|e| e.into_inner());
            (s.battery_monitor_enabled, s.battery_low_threshold)
        };
        if !enabled {
            return;
        }
        publish(&app, scan_all(threshold, true));
    });
}

/// История замеров заряда (новые сверху).
#[tauri::command]
pub fn cmd_battery_history(state: State<'_, std::sync::Arc<AppState>>, limit: Option<u32>) -> Vec<BatteryHistoryPoint> {
    let lim = limit.unwrap_or(100).clamp(1, 500) as i64;
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let _ = conn.execute_batch(HISTORY_SCHEMA);
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, device_id, name, level, charging, source, ts FROM battery_history ORDER BY ts DESC, id DESC LIMIT ?1",
    ) {
        if let Ok(rows) = stmt.query_map(rusqlite::params![lim], |r| {
            Ok(BatteryHistoryPoint {
                id: r.get(0)?,
                device_id: r.get(1)?,
                name: r.get(2)?,
                level: r.get::<_, Option<i64>>(3)?.map(|v| v.clamp(0, 100) as u8),
                charging: r.get::<_, Option<i64>>(4)?.map(|v| v != 0),
                source: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                ts: r.get(6)?,
            })
        }) {
            out.extend(rows.flatten());
        }
    }
    out
}

/// Очистить историю замеров заряда.
#[tauri::command]
pub fn cmd_battery_history_clear(state: State<'_, std::sync::Arc<AppState>>) -> bool {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let _ = conn.execute_batch(HISTORY_SCHEMA);
    conn.execute("DELETE FROM battery_history", []).is_ok()
}

/// Сохранить позицию панели заряда после перетаскивания.
#[tauri::command]
pub fn cmd_battery_bar_save_position(app: AppHandle, x: i32, y: i32) -> bool {
    let Some(state) = app_state(&app) else { return false };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if s.battery_bar_x == x && s.battery_bar_y == y {
        return true;
    }
    s.battery_bar_x = x;
    s.battery_bar_y = y;
    s.battery_bar_position = "custom".into();
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s;
    }
    ok
}

/// Текущая позиция и размер окна панели заряда.
#[tauri::command]
pub fn cmd_battery_bar_position(app: AppHandle) -> serde_json::Value {
    if let Some(w) = app.get_webview_window("batterybar") {
        let p = w.outer_position().unwrap_or_default();
        let s = w.outer_size().unwrap_or_default();
        serde_json::json!({ "x": p.x, "y": p.y, "width": s.width, "height": s.height })
    } else {
        serde_json::json!({})
    }
}

/// Изменить размер панели заряда (логические пиксели). `save` — сохранить в настройки.
#[tauri::command]
pub fn cmd_battery_bar_resize(app: AppHandle, width: u32, height: u32, save: bool) -> bool {
    let lw = width.clamp(220, 720);
    let lh = height.clamp(36, 140);
    let Some(state) = app_state(&app) else { return false };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if save && (s.battery_bar_width != lw || s.battery_bar_height != lh) {
        s.battery_bar_width = lw;
        s.battery_bar_height = lh;
        let ok = {
            let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
            crate::data::repos::save_settings(&conn, &s).is_ok()
        };
        if ok {
            *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
        } else {
            return false;
        }
    }
    if let Some(w) = app.get_webview_window("batterybar") {
        let _ = w.set_size(tauri::Size::Logical(tauri::LogicalSize::new(lw as f64, lh as f64)));
        let mut geom = s.clone();
        geom.battery_bar_width = lw;
        geom.battery_bar_height = lh;
        position_bar(&w, &geom, lw, lh);
    }
    if save {
        let _ = app.emit("settings-updated", &s);
    }
    true
}

/// Свернуть/развернуть окно панели заряда (индикатор 44×22 ↔ полный размер).
#[tauri::command]
pub fn cmd_battery_bar_collapse(app: AppHandle, collapsed: bool) -> bool {
    let Some(state) = app_state(&app) else { return false };
    let s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(w) = app.get_webview_window("batterybar") else { return false };
    let (lw, lh) = if collapsed { (44u32, 22u32) } else { bar_size(&s) };
    let _ = w.set_size(tauri::Size::Logical(tauri::LogicalSize::new(lw as f64, lh as f64)));
    position_bar(&w, &s, lw, lh);
    true
}

/// Вернуть панель заряда в угол по умолчанию и стандартный размер.
#[tauri::command]
pub fn cmd_battery_bar_reset(app: AppHandle) -> bool {
    let Some(state) = app_state(&app) else { return false };
    let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    s.battery_bar_x = -1;
    s.battery_bar_y = -1;
    s.battery_bar_width = 320;
    s.battery_bar_height = 54;
    s.battery_bar_position = "corner".into();
    s.battery_bar_collapse = false;
    let ok = {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        crate::data::repos::save_settings(&conn, &s).is_ok()
    };
    if ok {
        *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
        apply_bar(&app, &s);
        let _ = app.emit("settings-updated", &s);
    }
    ok
}

/// Открыть настройки на вкладке «Батареи» (клик по панели заряда).
#[tauri::command]
pub fn cmd_battery_open_settings(app: AppHandle) {
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.eval(
            "try{document.querySelector('.nav-item[data-tab=\"settings\"]').click();\
             document.querySelector('.settings-tab[data-page=\"battery\"]').click();}catch(e){}",
        );
        let _ = m.show();
        let _ = m.set_focus();
    }
}
