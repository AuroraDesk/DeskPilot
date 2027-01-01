//! Макросы DeskPilot: запись ввода, шаги автоматизации, условия, циклы,
//! переменные, пауза/возобновление, лимиты, журнал запусков и резервные копии.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::data::AppState;

const MAX_EVENTS: usize = 100_000;
const MAX_DELAY_MS: u64 = 30_000;
const RECORD_COUNTDOWN_MS: u64 = 3000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MacroEvent {
    Move { x: i32, y: i32, delay_ms: u32 },
    ButtonDown { button: String, x: i32, y: i32, delay_ms: u32 },
    ButtonUp { button: String, x: i32, y: i32, delay_ms: u32 },
    Wheel { delta: i32, x: i32, y: i32, delay_ms: u32 },
    KeyDown { vk: u16, scan: u16, extended: bool, delay_ms: u32 },
    KeyUp { vk: u16, scan: u16, extended: bool, delay_ms: u32 },
    TypeSecret { secret_id: i64, delay_ms: u32 },
    Wait { ms: u32, delay_ms: u32 },
    Text { text: String, delay_ms: u32 },
    OpenUrl { url: String, delay_ms: u32 },
    Launch { path: String, delay_ms: u32 },
    FocusWindow { title: String, delay_ms: u32 },
    SetVar { name: String, value: String, delay_ms: u32 },
    CalcVar { name: String, expr: String, delay_ms: u32 },
    RepeatStart { count: u32, delay_ms: u32 },
    RepeatEnd { delay_ms: u32 },
    ForEachFile { folder: String, pattern: String, var_name: String, delay_ms: u32 },
    ForEachEnd { delay_ms: u32 },
    IfWindow { title: String, negate: bool, delay_ms: u32 },
    IfPixel { x: i32, y: i32, color: String, tolerance: u8, negate: bool, delay_ms: u32 },
    IfImage { path: String, tolerance: u8, negate: bool, delay_ms: u32 },
    EndIf { delay_ms: u32 },
    Hotkey { keys: String, delay_ms: u32 },
    WindowLayout { title: String, x: i32, y: i32, width: u32, height: u32, delay_ms: u32 },
}

impl MacroEvent {
    pub fn delay_ms(&self) -> u32 {
        match self {
            MacroEvent::Move { delay_ms, .. }
            | MacroEvent::ButtonDown { delay_ms, .. }
            | MacroEvent::ButtonUp { delay_ms, .. }
            | MacroEvent::Wheel { delay_ms, .. }
            | MacroEvent::KeyDown { delay_ms, .. }
            | MacroEvent::KeyUp { delay_ms, .. }
            | MacroEvent::TypeSecret { delay_ms, .. }
            | MacroEvent::Wait { delay_ms, .. }
            | MacroEvent::Text { delay_ms, .. }
            | MacroEvent::OpenUrl { delay_ms, .. }
            | MacroEvent::Launch { delay_ms, .. }
            | MacroEvent::FocusWindow { delay_ms, .. }
            | MacroEvent::SetVar { delay_ms, .. }
            | MacroEvent::CalcVar { delay_ms, .. }
            | MacroEvent::RepeatStart { delay_ms, .. }
            | MacroEvent::RepeatEnd { delay_ms, .. }
            | MacroEvent::ForEachFile { delay_ms, .. }
            | MacroEvent::ForEachEnd { delay_ms, .. }
            | MacroEvent::IfWindow { delay_ms, .. }
            | MacroEvent::IfPixel { delay_ms, .. }
            | MacroEvent::IfImage { delay_ms, .. }
            | MacroEvent::EndIf { delay_ms, .. }
            | MacroEvent::Hotkey { delay_ms, .. }
            | MacroEvent::WindowLayout { delay_ms, .. } => *delay_ms,
        }
    }
    pub fn set_delay(&mut self, value: u32) {
        match self {
            MacroEvent::Move { delay_ms, .. }
            | MacroEvent::ButtonDown { delay_ms, .. }
            | MacroEvent::ButtonUp { delay_ms, .. }
            | MacroEvent::Wheel { delay_ms, .. }
            | MacroEvent::KeyDown { delay_ms, .. }
            | MacroEvent::KeyUp { delay_ms, .. }
            | MacroEvent::TypeSecret { delay_ms, .. }
            | MacroEvent::Wait { delay_ms, .. }
            | MacroEvent::Text { delay_ms, .. }
            | MacroEvent::OpenUrl { delay_ms, .. }
            | MacroEvent::Launch { delay_ms, .. }
            | MacroEvent::FocusWindow { delay_ms, .. }
            | MacroEvent::SetVar { delay_ms, .. }
            | MacroEvent::CalcVar { delay_ms, .. }
            | MacroEvent::RepeatStart { delay_ms, .. }
            | MacroEvent::RepeatEnd { delay_ms, .. }
            | MacroEvent::ForEachFile { delay_ms, .. }
            | MacroEvent::ForEachEnd { delay_ms, .. }
            | MacroEvent::IfWindow { delay_ms, .. }
            | MacroEvent::IfPixel { delay_ms, .. }
            | MacroEvent::IfImage { delay_ms, .. }
            | MacroEvent::EndIf { delay_ms, .. }
            | MacroEvent::Hotkey { delay_ms, .. }
            | MacroEvent::WindowLayout { delay_ms, .. } => *delay_ms = value,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct MacroSummary {
    pub id: i64,
    pub name: String,
    pub event_count: usize,
    pub duration_ms: u64,
    pub created_at: i64,
    pub updated_at: i64,
    pub folder: String,
    pub tags: String,
    pub favorite: bool,
    pub window_title: String,
    pub hotkey: String,
}

#[derive(Serialize)]
pub struct MacroDetail {
    pub id: i64,
    pub name: String,
    pub events: Vec<MacroEvent>,
    pub event_count: usize,
    pub duration_ms: u64,
    pub created_at: i64,
    pub updated_at: i64,
    pub folder: String,
    pub tags: String,
    pub favorite: bool,
    pub window_title: String,
    pub hotkey: String,
    pub relative_coords: bool,
}

#[derive(Clone, Serialize)]
pub struct MacroStatus {
    pub recording: bool,
    pub playing: bool,
    pub paused: bool,
    pub recorded_events: usize,
    pub current_id: Option<i64>,
    pub repeat: u32,
    pub done_loops: u32,
    pub countdown_ms: u32,
}

#[derive(Clone, Serialize)]
pub struct MacroRun {
    pub id: i64,
    pub macro_id: i64,
    pub name: String,
    pub started_at: i64,
    pub duration_ms: u64,
    pub loops: u32,
    pub status: String,
}

#[derive(Default)]
struct Recorder {
    recording: bool,
    events: Vec<MacroEvent>,
    last_event_ms: Option<u64>,
    ignore_until_ms: u64,
    last_move_ms: u64,
    window_title: String,
    origin_x: i32,
    origin_y: i32,
    has_origin: bool,
}

#[derive(Default, Clone)]
struct PlayInfo {
    current_id: Option<i64>,
    repeat: u32,
    done_loops: u32,
}

static RECORDER: OnceLock<Mutex<Recorder>> = OnceLock::new();
static PLAY_INFO: OnceLock<Mutex<PlayInfo>> = OnceLock::new();
static RECORDING: AtomicBool = AtomicBool::new(false);
static PLAYING: AtomicBool = AtomicBool::new(false);
static PLAY_STOP: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);

fn recorder() -> &'static Mutex<Recorder> {
    RECORDER.get_or_init(|| Mutex::new(Recorder::default()))
}
fn play_info() -> &'static Mutex<PlayInfo> {
    PLAY_INFO.get_or_init(|| Mutex::new(PlayInfo::default()))
}
fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
fn now_secs() -> i64 { now_ms() as i64 / 1000 }

const MACRO_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS macros (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    events_json TEXT NOT NULL,
    event_count INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
"#;
const RUN_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS macro_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    macro_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    loops INTEGER NOT NULL,
    status TEXT NOT NULL
);
"#;

fn ensure_schema(conn: &rusqlite::Connection) {
    let _ = conn.execute_batch(MACRO_SCHEMA);
    let _ = conn.execute_batch(RUN_SCHEMA);
    for sql in [
        "ALTER TABLE macros ADD COLUMN folder TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE macros ADD COLUMN tags TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE macros ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE macros ADD COLUMN window_title TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE macros ADD COLUMN hotkey TEXT NOT NULL DEFAULT ''",
        "ALTER TABLE macros ADD COLUMN relative_coords INTEGER NOT NULL DEFAULT 0",
    ] {
        let _ = conn.execute(sql, []);
    }
}

fn summary_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<MacroSummary> {
    Ok(MacroSummary {
        id: r.get(0)?,
        name: r.get(1)?,
        event_count: r.get::<_, i64>(2)?.max(0) as usize,
        duration_ms: r.get::<_, i64>(3)?.max(0) as u64,
        created_at: r.get(4)?,
        updated_at: r.get(5)?,
        folder: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
        tags: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
        favorite: r.get::<_, i64>(8)? != 0,
        window_title: r.get::<_, Option<String>>(9)?.unwrap_or_default(),
        hotkey: r.get::<_, Option<String>>(10)?.unwrap_or_default(),
    })
}

fn list_macros_inner(state: &AppState, query: Option<&str>, favorite_only: bool) -> Vec<MacroSummary> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    let q = query.unwrap_or("").trim().to_lowercase();
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, name, event_count, duration_ms, created_at, updated_at,
                folder, tags, favorite, window_title, hotkey
         FROM macros ORDER BY favorite DESC, updated_at DESC, id DESC",
    ) {
        if let Ok(rows) = stmt.query_map([], summary_from_row) {
            for row in rows.flatten() {
                if favorite_only && !row.favorite { continue; }
                if !q.is_empty() {
                    let hay = format!("{} {} {}", row.name, row.folder, row.tags).to_lowercase();
                    if !hay.contains(&q) { continue; }
                }
                out.push(row);
            }
        }
    }
    out
}

fn load_macro(state: &AppState, id: i64) -> Result<MacroDetail, String> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    let (name, json, created_at, updated_at, folder, tags, favorite, window_title, hotkey, relative_coords): (
        String, String, i64, i64, String, String, i64, String, String, i64,
    ) = conn
        .query_row(
            "SELECT name, events_json, created_at, updated_at,
                    COALESCE(folder,''), COALESCE(tags,''), COALESCE(favorite,0), COALESCE(window_title,''),
                    COALESCE(hotkey,''), COALESCE(relative_coords,0)
             FROM macros WHERE id = ?1",
            rusqlite::params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)),
        )
        .map_err(|_| "Макрос не найден".to_string())?;
    let events: Vec<MacroEvent> = serde_json::from_str(&json).map_err(|e| format!("Повреждён макрос: {e}"))?;
    let duration_ms = events.iter().map(|e| e.delay_ms() as u64).sum();
    Ok(MacroDetail {
        id, name, event_count: events.len(), duration_ms, events,
        created_at, updated_at, folder, tags, favorite: favorite != 0, window_title,
        hotkey, relative_coords: relative_coords != 0,
    })
}

fn load_events(state: &AppState, id: i64) -> Result<(String, Vec<MacroEvent>), String> {
    let d = load_macro(state, id)?;
    Ok((d.name, d.events))
}

fn save_backup(state: &AppState, id: i64, name: &str, events: &[MacroEvent]) {
    let dir = Path::new(&state.paths.data_directory).join("macro-backups");
    let _ = std::fs::create_dir_all(&dir);
    let payload = serde_json::json!({ "id": id, "name": name, "events": events, "saved_at": now_secs() });
    let path = dir.join(format!("macro-{}-{}.json", id, now_ms()));
    let _ = std::fs::write(path, serde_json::to_string_pretty(&payload).unwrap_or_default());
}

fn insert_macro(state: &AppState, name: &str, events: &[MacroEvent], window_title: &str, relative_coords: bool) -> Result<MacroSummary, String> {
    let json = serde_json::to_string(events).map_err(|e| e.to_string())?;
    let duration: u64 = events.iter().map(|e| e.delay_ms() as u64).sum();
    let now = now_secs();
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    conn.execute(
        "INSERT INTO macros (name, events_json, event_count, duration_ms, created_at, updated_at, window_title, relative_coords)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
        rusqlite::params![name, json, events.len() as i64, duration as i64, now, window_title, if relative_coords {1i64} else {0i64}],
    )
    .map_err(|e| format!("Не удалось сохранить макрос: {e}"))?;
    let id = conn.last_insert_rowid();
    drop(conn);
    save_backup(state, id, name, events);
    Ok(MacroSummary {
        id, name: name.to_string(), event_count: events.len(), duration_ms: duration,
        created_at: now, updated_at: now, folder: String::new(), tags: String::new(),
        favorite: false, window_title: window_title.to_string(), hotkey: String::new(),
    })
}

fn next_macro_name(state: &AppState) -> String {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM macros", [], |r| r.get(0)).unwrap_or(0);
    let mut i = n + 1;
    loop {
        let candidate = format!("Макрос {i}");
        let exists: i64 = conn.query_row("SELECT COUNT(*) FROM macros WHERE name = ?1", rusqlite::params![candidate], |r| r.get(0)).unwrap_or(0);
        if exists == 0 { return candidate; }
        i += 1;
    }
}

fn status_inner() -> MacroStatus {
    let rec = recorder().lock().unwrap_or_else(|e| e.into_inner());
    let recorded_events = rec.events.len();
    let countdown_ms = if RECORDING.load(Ordering::SeqCst) {
        rec.ignore_until_ms.saturating_sub(now_ms()).min(u32::MAX as u64) as u32
    } else { 0 };
    drop(rec);
    let pi = play_info().lock().unwrap_or_else(|e| e.into_inner()).clone();
    MacroStatus {
        recording: RECORDING.load(Ordering::SeqCst),
        playing: PLAYING.load(Ordering::SeqCst),
        paused: PAUSED.load(Ordering::SeqCst),
        recorded_events,
        current_id: pi.current_id,
        repeat: pi.repeat,
        done_loops: pi.done_loops,
        countdown_ms,
    }
}

// ================= Перехват и ввод (Windows) =================

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;

    type HHOOK = *mut c_void;
    type HINSTANCE = *mut c_void;
    type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point { x: i32, y: i32 }
    #[repr(C)]
    struct MsllHookStruct { pt: Point, mouse_data: u32, flags: u32, time: u32, dw_extra_info: usize }
    #[repr(C)]
    struct KbdllHookStruct { vk_code: u32, scan_code: u32, flags: u32, time: u32, dw_extra_info: usize }
    #[repr(C)]
    struct Msg { hwnd: *mut c_void, message: u32, wparam: usize, lparam: isize, time: u32, pt: Point, lprivate: u32 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInput { dx: i32, dy: i32, mouse_data: u32, dw_flags: u32, time: u32, dw_extra_info: usize }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeybdInput { w_vk: u16, w_scan: u16, dw_flags: u32, time: u32, dw_extra_info: usize }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct HardwareInput { u_msg: u32, w_param_l: u16, w_param_h: u16 }
    #[repr(C)]
    #[derive(Clone, Copy)]
    union InputUnion { mi: MouseInput, ki: KeybdInput, hi: HardwareInput }
    #[repr(C)]
    struct Input { r#type: u32, u: InputUnion }
    #[repr(C)]
    struct Rect { left: i32, top: i32, right: i32, bottom: i32 }

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowsHookExW(id_hook: i32, lpfn: Option<HookProc>, hmod: HINSTANCE, thread_id: u32) -> HHOOK;
        fn CallNextHookEx(hhk: HHOOK, n_code: i32, w_param: usize, l_param: isize) -> isize;
        fn UnhookWindowsHookEx(hhk: HHOOK) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowTextW(hwnd: *mut c_void, buf: *mut u16, max: i32) -> i32;
        fn GetWindowTextLengthW(hwnd: *mut c_void) -> i32;
        fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
        fn IsIconic(hwnd: *mut c_void) -> i32;
        fn GetDC(hwnd: *mut c_void) -> isize;
        fn ReleaseDC(hwnd: *mut c_void, dc: isize) -> i32;
        fn GetPixel(dc: isize, x: i32, y: i32) -> u32;
        fn EnumWindows(cb: unsafe extern "system" fn(*mut c_void, isize) -> i32, lparam: isize) -> i32;
        fn MoveWindow(hwnd: *mut c_void, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" { fn GetModuleHandleW(name: *const u16) -> HINSTANCE; }

    const WH_KEYBOARD_LL: i32 = 13;
    const WH_MOUSE_LL: i32 = 14;
    const WM_MOUSEMOVE: usize = 0x0200;
    const WM_LBUTTONDOWN: usize = 0x0201;
    const WM_LBUTTONUP: usize = 0x0202;
    const WM_RBUTTONDOWN: usize = 0x0204;
    const WM_RBUTTONUP: usize = 0x0205;
    const WM_MBUTTONDOWN: usize = 0x0207;
    const WM_MBUTTONUP: usize = 0x0208;
    const WM_MOUSEWHEEL: usize = 0x020A;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_KEYUP: usize = 0x0101;
    const WM_SYSKEYDOWN: usize = 0x0104;
    const WM_SYSKEYUP: usize = 0x0105;
    const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
    const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
    const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
    const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
    const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
    const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
    const MOUSEEVENTF_WHEEL: u32 = 0x0800;
    const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;

    unsafe extern "system" fn mouse_proc(code: i32, wparam: usize, lparam: isize) -> isize {
        if code >= 0 && RECORDING.load(Ordering::Relaxed) {
            let info = &*(lparam as *const MsllHookStruct);
            if info.flags & 0x01 == 0 {
                let (x, y) = (info.pt.x, info.pt.y);
                match wparam {
                    WM_MOUSEMOVE => record_mouse_move(x, y),
                    WM_LBUTTONDOWN => record_mouse_button("left", true, x, y),
                    WM_LBUTTONUP => record_mouse_button("left", false, x, y),
                    WM_RBUTTONDOWN => record_mouse_button("right", true, x, y),
                    WM_RBUTTONUP => record_mouse_button("right", false, x, y),
                    WM_MBUTTONDOWN => record_mouse_button("middle", true, x, y),
                    WM_MBUTTONUP => record_mouse_button("middle", false, x, y),
                    WM_MOUSEWHEEL => record_wheel(((info.mouse_data >> 16) as i16) as i32, x, y),
                    _ => {}
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    unsafe extern "system" fn key_proc(code: i32, wparam: usize, lparam: isize) -> isize {
        if code >= 0 && RECORDING.load(Ordering::Relaxed) {
            let info = &*(lparam as *const KbdllHookStruct);
            if info.flags & 0x10 == 0 {
                let down = matches!(wparam, WM_KEYDOWN | WM_SYSKEYDOWN);
                let up = matches!(wparam, WM_KEYUP | WM_SYSKEYUP);
                if down || up {
                    record_key(down, info.vk_code as u16, info.scan_code as u16, info.flags & 0x01 != 0);
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    pub fn spawn_hooks() {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::SeqCst) { return; }
        std::thread::spawn(|| unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let hk_mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
            let hk_key = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), hmod, 0);
            if hk_mouse.is_null() || hk_key.is_null() {
                if !hk_mouse.is_null() { UnhookWindowsHookEx(hk_mouse); }
                if !hk_key.is_null() { UnhookWindowsHookEx(hk_key); }
                HOOK_INSTALLED.store(false, Ordering::SeqCst);
                return;
            }
            HOOK_INSTALLED.store(true, Ordering::SeqCst);
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
            UnhookWindowsHookEx(hk_mouse);
            UnhookWindowsHookEx(hk_key);
            HOOK_INSTALLED.store(false, Ordering::SeqCst);
        });
    }

    fn send_mouse(flags: u32, data: u32) {
        let input = Input { r#type: 0, u: InputUnion { mi: MouseInput { dx: 0, dy: 0, mouse_data: data, dw_flags: flags, time: 0, dw_extra_info: 0 } } };
        unsafe { SendInput(1, &input, std::mem::size_of::<Input>() as i32); }
    }
    pub fn set_cursor(x: i32, y: i32) { unsafe { SetCursorPos(x, y); } }
    pub fn mouse_button(button: &str, down: bool) {
        let flag = match (button, down) {
            ("left", true) => MOUSEEVENTF_LEFTDOWN, ("left", false) => MOUSEEVENTF_LEFTUP,
            ("right", true) => MOUSEEVENTF_RIGHTDOWN, ("right", false) => MOUSEEVENTF_RIGHTUP,
            ("middle", true) => MOUSEEVENTF_MIDDLEDOWN, ("middle", false) => MOUSEEVENTF_MIDDLEUP,
            _ => return,
        };
        send_mouse(flag, 0);
    }
    pub fn mouse_wheel(delta: i32) { send_mouse(MOUSEEVENTF_WHEEL, delta as u32); }
    fn send_key_raw(vk: u16, scan: u16, flags: u32) {
        let input = Input { r#type: 1, u: InputUnion { ki: KeybdInput { w_vk: vk, w_scan: scan, dw_flags: flags, time: 0, dw_extra_info: 0 } } };
        unsafe { SendInput(1, &input, std::mem::size_of::<Input>() as i32); }
    }
    pub fn key(vk: u16, scan: u16, extended: bool, up: bool) {
        let mut flags = 0u32;
        if extended { flags |= KEYEVENTF_EXTENDEDKEY; }
        if up { flags |= KEYEVENTF_KEYUP; }
        send_key_raw(vk, scan, flags);
    }
    pub fn type_text(text: &str) {
        for unit in text.encode_utf16() {
            send_key_raw(0, unit, KEYEVENTF_UNICODE);
            send_key_raw(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    fn window_title_of(hwnd: *mut c_void) -> String {
        unsafe {
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 { return String::new(); }
            let mut buf = vec![0u16; (len + 1) as usize];
            let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
            String::from_utf16_lossy(&buf[..n.max(0) as usize])
        }
    }
    pub fn foreground_title() -> String {
        unsafe { window_title_of(GetForegroundWindow()) }
    }
    pub fn window_rect() -> Option<(i32, i32, i32, i32)> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() { return None; }
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut r) == 0 { return None; }
            Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
        }
    }
    struct SearchCtx { needle: String, found: *mut c_void }
    unsafe extern "system" fn enum_proc(hwnd: *mut c_void, lparam: isize) -> i32 {
        let ctx = &mut *(lparam as *mut SearchCtx);
        let title = window_title_of(hwnd).to_lowercase();
        if !title.is_empty() && title.contains(&ctx.needle) {
            ctx.found = hwnd;
            return 0;
        }
        1
    }
    pub fn focus_window_rect(title: &str) -> Option<(i32, i32)> {
        if title.trim().is_empty() { return None; }
        unsafe {
            let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
            let mut hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if hwnd.is_null() {
                let mut ctx = SearchCtx { needle: title.to_lowercase(), found: std::ptr::null_mut() };
                EnumWindows(enum_proc, &mut ctx as *mut SearchCtx as isize);
                hwnd = ctx.found;
            }
            if hwnd.is_null() { return None; }
            if IsIconic(hwnd) != 0 { ShowWindow(hwnd, 9); }
            ShowWindow(hwnd, 5);
            SetForegroundWindow(hwnd);
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut r) == 0 { return None; }
            Some((r.left, r.top))
        }
    }
    pub fn focus_window(title: &str) -> bool {
        if title.trim().is_empty() { return false; }
        unsafe {
            let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
            let mut hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if hwnd.is_null() {
                let mut ctx = SearchCtx { needle: title.to_lowercase(), found: std::ptr::null_mut() };
                EnumWindows(enum_proc, &mut ctx as *mut SearchCtx as isize);
                hwnd = ctx.found;
            }
            if hwnd.is_null() { return false; }
            if IsIconic(hwnd) != 0 { ShowWindow(hwnd, 9); }
            ShowWindow(hwnd, 5);
            SetForegroundWindow(hwnd);
            true
        }
    }
    fn vk_for_key(part: &str) -> Option<u16> {
        let p = part.trim().to_ascii_lowercase();
        Some(match p.as_str() {
            "ctrl" | "control" => 0x11, "alt" | "menu" => 0x12, "shift" => 0x10,
            "super" | "win" => 0x5B, "enter" | "return" => 0x0D, "tab" => 0x09,
            "esc" | "escape" => 0x1B, "space" => 0x20, "backspace" => 0x08,
            "delete" | "del" => 0x2E, "insert" | "ins" => 0x2D, "home" => 0x24, "end" => 0x23,
            "pageup" | "pgup" => 0x21, "pagedown" | "pgdn" => 0x22,
            "up" | "arrowup" => 0x26, "down" | "arrowdown" => 0x28,
            "left" | "arrowleft" => 0x25, "right" | "arrowright" => 0x27,
            "f1" => 0x70, "f2" => 0x71, "f3" => 0x72, "f4" => 0x73, "f5" => 0x74, "f6" => 0x75,
            "f7" => 0x76, "f8" => 0x77, "f9" => 0x78, "f10" => 0x79, "f11" => 0x7A, "f12" => 0x7B,
            _ if p.len() == 1 => {
                let c = p.chars().next()?.to_ascii_uppercase();
                if c.is_ascii_alphanumeric() { c as u16 } else { return None; }
            }
            _ => return None,
        })
    }
    pub fn send_hotkey(combo: &str) {
        let keys: Vec<u16> = combo.split('+').filter_map(vk_for_key).collect();
        if keys.is_empty() { return; }
        for vk in &keys { send_key_raw(*vk, 0, 0); }
        for vk in keys.iter().rev() { send_key_raw(*vk, 0, KEYEVENTF_KEYUP); }
    }
    pub fn move_window(title: &str, x: i32, y: i32, w: i32, h: i32) -> bool {
        if title.trim().is_empty() || w <= 0 || h <= 0 { return false; }
        unsafe {
            let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
            let mut hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if hwnd.is_null() {
                let mut ctx = SearchCtx { needle: title.to_lowercase(), found: std::ptr::null_mut() };
                EnumWindows(enum_proc, &mut ctx as *mut SearchCtx as isize);
                hwnd = ctx.found;
            }
            if hwnd.is_null() { return false; }
            if IsIconic(hwnd) != 0 { ShowWindow(hwnd, 9); }
            ShowWindow(hwnd, 5);
            MoveWindow(hwnd, x, y, w, h, 1) != 0
        }
    }
    pub fn pixel_matches(x: i32, y: i32, color: &str, tolerance: u8) -> bool {
        let hex = color.trim().trim_start_matches('#');
        if hex.len() != 6 { return false; }
        let Ok(rgb) = u32::from_str_radix(hex, 16) else { return false };
        let (r, g, b) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
        unsafe {
            let dc = GetDC(std::ptr::null_mut());
            if dc == 0 { return false; }
            let px = GetPixel(dc, x, y);
            ReleaseDC(std::ptr::null_mut(), dc);
            if px == 0xFFFFFFFF { return false; }
            let pr = px & 0xFF;
            let pg = (px >> 8) & 0xFF;
            let pb = (px >> 16) & 0xFF;
            let tol = tolerance as i32;
            (pr as i32 - r as i32).abs() <= tol && (pg as i32 - g as i32).abs() <= tol && (pb as i32 - b as i32).abs() <= tol
        }
    }
}

#[cfg(windows)]
pub fn start_hooks() { win::spawn_hooks(); }
#[cfg(not(windows))]
pub fn start_hooks() {}

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();
pub fn set_app_handle(app: AppHandle) { let _ = APP_HANDLE.set(app); }
fn notify_finished(title: &str, body: &str) {
    crate::shell::widgets::feed_push("Макрос", &format!("{title} — {body}"));
    if let Some(app) = APP_HANDLE.get() {
        use tauri_plugin_notification::NotificationExt;
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

fn shift_mouse_coords(events: &mut [MacroEvent], dx: i32, dy: i32) {
    for ev in events.iter_mut() {
        match ev {
            MacroEvent::Move { x, y, .. } | MacroEvent::ButtonDown { x, y, .. }
            | MacroEvent::ButtonUp { x, y, .. } | MacroEvent::Wheel { x, y, .. } => {
                *x += dx; *y += dy;
            }
            _ => {}
        }
    }
}

fn image_contains(template_path: &str, tolerance: u8) -> bool {
    let Ok(full) = crate::shell::commands::screenshot_to_pictures() else { return false };
    let result = (|| -> bool {
        let Ok(screen_img) = image::open(&full) else { return false };
        let Ok(tpl_img) = image::open(template_path) else { return false };
        let s = screen_img.to_rgba8();
        let t = tpl_img.to_rgba8();
        let (sw, sh) = (s.width(), s.height());
        let (tw, th) = (t.width(), t.height());
        if tw == 0 || th == 0 || tw > sw || th > sh { return false; }
        let tol = tolerance as i32;
        let mut samples: Vec<(u32, u32, [u8; 4])> = Vec::new();
        let sx_step = (tw / 8).max(1);
        let sy_step = (th / 8).max(1);
        let mut yy = 0;
        while yy < th {
            let mut xx = 0;
            while xx < tw {
                samples.push((xx, yy, t.get_pixel(xx, yy).0));
                xx += sx_step;
            }
            yy += sy_step;
        }
        let screen_step = (tw.min(th) / 20).clamp(1, 4);
        let mut y = 0;
        while y <= sh - th {
            let mut x = 0;
            while x <= sw - tw {
                let mut ok = true;
                for (sx, sy, px) in &samples {
                    let p = s.get_pixel(x + *sx, y + *sy).0;
                    if (p[0] as i32 - px[0] as i32).abs() > tol
                        || (p[1] as i32 - px[1] as i32).abs() > tol
                        || (p[2] as i32 - px[2] as i32).abs() > tol {
                        ok = false; break;
                    }
                }
                if ok { return true; }
                x += screen_step;
            }
            y += screen_step;
        }
        false
    })();
    let _ = std::fs::remove_file(&full);
    result
}

fn push_locked(st: &mut Recorder, now: u64, mut ev: MacroEvent) {
    if !st.recording || now < st.ignore_until_ms || st.events.len() >= MAX_EVENTS { return; }
    let delay = st.last_event_ms.map(|t| now.saturating_sub(t).min(MAX_DELAY_MS) as u32).unwrap_or(0);
    ev.set_delay(delay);
    st.events.push(ev);
    st.last_event_ms = Some(now);
}
fn record_mouse_move(x: i32, y: i32) {
    let now = now_ms();
    let mut st = recorder().lock().unwrap_or_else(|e| e.into_inner());
    if !st.recording || now < st.ignore_until_ms || st.events.len() >= MAX_EVENTS { return; }
    if st.last_move_ms != 0 && now.saturating_sub(st.last_move_ms) < 12 { return; }
    st.last_move_ms = now;
    push_locked(&mut st, now, MacroEvent::Move { x, y, delay_ms: 0 });
}
fn record_mouse_button(button: &str, down: bool, x: i32, y: i32) {
    let now = now_ms();
    let mut st = recorder().lock().unwrap_or_else(|e| e.into_inner());
    let ev = if down { MacroEvent::ButtonDown { button: button.into(), x, y, delay_ms: 0 } }
             else { MacroEvent::ButtonUp { button: button.into(), x, y, delay_ms: 0 } };
    push_locked(&mut st, now, ev);
}
fn record_wheel(delta: i32, x: i32, y: i32) {
    let now = now_ms();
    let mut st = recorder().lock().unwrap_or_else(|e| e.into_inner());
    push_locked(&mut st, now, MacroEvent::Wheel { delta, x, y, delay_ms: 0 });
}
fn record_key(down: bool, vk: u16, scan: u16, extended: bool) {
    let now = now_ms();
    let mut st = recorder().lock().unwrap_or_else(|e| e.into_inner());
    let ev = if down { MacroEvent::KeyDown { vk, scan, extended, delay_ms: 0 } }
             else { MacroEvent::KeyUp { vk, scan, extended, delay_ms: 0 } };
    push_locked(&mut st, now, ev);
}

// ================= Выполнение шагов =================

fn sleep_scaled(delay_ms: u32, speed: f64) -> bool {
    if delay_ms == 0 { return !PLAY_STOP.load(Ordering::SeqCst); }
    let target = Duration::from_millis(((delay_ms as f64) / speed.max(0.1)).round() as u64);
    let start = Instant::now();
    loop {
        if PLAY_STOP.load(Ordering::SeqCst) { return false; }
        if PAUSED.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        let elapsed = start.elapsed();
        if elapsed >= target { return true; }
        std::thread::sleep((target - elapsed).min(Duration::from_millis(20)));
    }
}

fn expand_vars(text: &str, vars: &HashMap<String, String>) -> String {
    let mut out = text.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

fn eval_calc(expr: &str, vars: &HashMap<String, String>) -> Option<f64> {
    let expanded = expand_vars(expr, vars).replace(',', ".");
    let mut op: Option<char> = None;
    let mut pos = 0usize;
    for (i, c) in expanded.char_indices() {
        if i > 0 && matches!(c, '+' | '-' | '*' | '/') && op.is_none() {
            if c == '-' && i > 0 && expanded[..i].trim().is_empty() { continue; }
            op = Some(c); pos = i; break;
        }
    }
    let (a, b, op) = if let Some(o) = op {
        let a = expanded[..pos].trim().parse::<f64>().ok()?;
        let b = expanded[pos + 1..].trim().parse::<f64>().ok()?;
        (a, b, o)
    } else {
        let v = expanded.trim().parse::<f64>().ok()?;
        return Some(v);
    };
    Some(match op { '+' => a + b, '-' => a - b, '*' => a * b, '/' if b != 0.0 => a / b, _ => return None })
}

fn collect_files(folder: &str, pattern: &str) -> Vec<String> {
    let pat = pattern.trim().to_lowercase();
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(folder) else { return out };
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() { continue; }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let ok = if pat.is_empty() || pat == "*" || pat == "*.*" { true }
            else if let Some(prefix) = pat.strip_suffix('*') { name.starts_with(prefix) }
            else { name == pat };
        if ok { out.push(path.to_string_lossy().to_string()); }
    }
    out.sort();
    out
}

fn record_run(db_path: Option<&Path>, macro_id: i64, name: &str, started_at: i64, duration_ms: u64, loops: u32, status: &str) {
    let Some(path) = db_path else { return };
    if let Ok(conn) = rusqlite::Connection::open(path) {
        let _ = conn.execute_batch(RUN_SCHEMA);
        let _ = conn.execute(
            "INSERT INTO macro_runs (macro_id, name, started_at, duration_ms, loops, status) VALUES (?1,?2,?3,?4,?5,?6)",
            rusqlite::params![macro_id, name, started_at, duration_ms as i64, loops as i64, status],
        );
    }
}

fn playback_loop(db_path: Option<PathBuf>, macro_id: i64, macro_name: String, events: Vec<MacroEvent>, window_title: String, relative_coords: bool, secrets: HashMap<i64, String>, repeat: u32, speed: f64, max_secs: u64) {
    let started_at = now_secs();
    let started = Instant::now();
    let mut loops_done: u32 = 0;
    let mut status = "completed";
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut held_keys: Vec<(u16, u16, bool)> = Vec::new();
    let mut held_buttons: Vec<String> = Vec::new();

    #[cfg(windows)]
    {
        let mut offset_x: i32 = 0;
        let mut offset_y: i32 = 0;
        let mut can_run = true;
        if relative_coords && !window_title.trim().is_empty() {
            match win::focus_window_rect(&window_title) {
                Some((ox, oy)) => { offset_x = ox; offset_y = oy; }
                None => { status = "window_not_found"; can_run = false; }
            }
        }
        let mut round: u32 = 0;
        'rounds: loop {
            if !can_run { break; }
            if PLAY_STOP.load(Ordering::SeqCst) { status = "stopped"; break; }
            if max_secs > 0 && started.elapsed() >= Duration::from_secs(max_secs) { status = "timeout"; break; }
            if repeat != 0 && round >= repeat { break; }
            let mut i = 0usize;
            let mut repeat_stack: Vec<(usize, u32)> = Vec::new();
            let mut foreach_stack: Vec<(usize, Vec<String>, usize, String)> = Vec::new();
            let mut skip_until_endif: u32 = 0;
            let mut skip_until_loop_end: u32 = 0;
            while i < events.len() {
                if PLAY_STOP.load(Ordering::SeqCst) { status = "stopped"; break 'rounds; }
                if max_secs > 0 && started.elapsed() >= Duration::from_secs(max_secs) { status = "timeout"; break 'rounds; }
                let ev = &events[i];
                if skip_until_loop_end > 0 {
                    match ev {
                        MacroEvent::RepeatStart { .. } | MacroEvent::ForEachFile { .. } => skip_until_loop_end += 1,
                        MacroEvent::RepeatEnd { .. } | MacroEvent::ForEachEnd { .. } => skip_until_loop_end -= 1,
                        _ => {}
                    }
                    i += 1; continue;
                }
                if skip_until_endif > 0 {
                    match ev {
                        MacroEvent::IfWindow { .. } | MacroEvent::IfPixel { .. } | MacroEvent::IfImage { .. } => skip_until_endif += 1,
                        MacroEvent::EndIf { .. } => skip_until_endif -= 1,
                        _ => {}
                    }
                    i += 1; continue;
                }
                if !sleep_scaled(ev.delay_ms(), speed) { status = "stopped"; break 'rounds; }
                match ev {
                    MacroEvent::Move { x, y, .. } => win::set_cursor(*x + offset_x, *y + offset_y),
                    MacroEvent::ButtonDown { button, x, y, .. } => {
                        win::set_cursor(*x + offset_x, *y + offset_y); win::mouse_button(button, true);
                        if !held_buttons.iter().any(|b| b == button) { held_buttons.push(button.clone()); }
                    }
                    MacroEvent::ButtonUp { button, x, y, .. } => {
                        win::set_cursor(*x + offset_x, *y + offset_y); win::mouse_button(button, false);
                        held_buttons.retain(|b| b != button);
                    }
                    MacroEvent::Wheel { delta, x, y, .. } => { win::set_cursor(*x + offset_x, *y + offset_y); win::mouse_wheel(*delta); }
                    MacroEvent::KeyDown { vk, scan, extended, .. } => {
                        win::key(*vk, *scan, *extended, false);
                        if !held_keys.iter().any(|(v, s, _)| v == vk && s == scan) { held_keys.push((*vk, *scan, *extended)); }
                    }
                    MacroEvent::KeyUp { vk, scan, extended, .. } => {
                        win::key(*vk, *scan, *extended, true);
                        held_keys.retain(|(v, s, _)| v != vk || s != scan);
                    }
                    MacroEvent::Wait { ms, .. } => { if !sleep_scaled(*ms, speed) { status = "stopped"; break 'rounds; } }
                    MacroEvent::Text { text, .. } => win::type_text(&expand_vars(text, &vars)),
                    MacroEvent::TypeSecret { secret_id, .. } => {
                        if let Some(password) = secrets.get(secret_id) { win::type_text(password); }
                    }
                    MacroEvent::OpenUrl { url, .. } => {
                        let u = expand_vars(url, &vars);
                        let mut cmd = Command::new("rundll32.exe");
                        cmd.args(["url.dll,FileProtocolHandler", &u]);
                        crate::shell::hide_console(&mut cmd);
                        let _ = cmd.spawn();
                    }
                    MacroEvent::Launch { path, .. } => {
                        let p = expand_vars(path, &vars);
                        let mut cmd = Command::new("cmd");
                        cmd.args(["/C", "start", "", &p]);
                        crate::shell::hide_console(&mut cmd);
                        let _ = cmd.spawn();
                    }
                    MacroEvent::FocusWindow { title, .. } => { win::focus_window(&expand_vars(title, &vars)); }
                    MacroEvent::SetVar { name, value, .. } => { vars.insert(name.clone(), expand_vars(value, &vars)); }
                    MacroEvent::CalcVar { name, expr, .. } => {
                        if let Some(v) = eval_calc(expr, &vars) { vars.insert(name.clone(), format!("{v}")); }
                    }
                    MacroEvent::RepeatStart { count, .. } => {
                        if *count == 0 { skip_until_loop_end = 1; }
                        else if *count > 1 { repeat_stack.push((i + 1, *count - 1)); }
                    }
                    MacroEvent::RepeatEnd { .. } => {
                        if let Some((start, rem)) = repeat_stack.pop() {
                            if rem > 0 { repeat_stack.push((start, rem - 1)); i = start; continue; }
                        }
                    }
                    MacroEvent::ForEachFile { folder, pattern, var_name, .. } => {
                        let files = collect_files(&expand_vars(folder, &vars), &expand_vars(pattern, &vars));
                        if files.is_empty() { skip_until_loop_end = 1; }
                        else {
                            vars.insert(var_name.clone(), files[0].clone());
                            foreach_stack.push((i + 1, files, 0, var_name.clone()));
                        }
                    }
                    MacroEvent::ForEachEnd { .. } => {
                        if let Some((start, files, idx, var_name)) = foreach_stack.pop() {
                            if idx + 1 < files.len() {
                                vars.insert(var_name.clone(), files[idx + 1].clone());
                                foreach_stack.push((start, files, idx + 1, var_name));
                                i = start; continue;
                            }
                        }
                    }
                    MacroEvent::IfWindow { title, negate, .. } => {
                        let active = win::foreground_title().to_lowercase();
                        let ok = active.contains(&expand_vars(title, &vars).to_lowercase());
                        if !(if *negate { !ok } else { ok }) { skip_until_endif = 1; }
                    }
                    MacroEvent::IfPixel { x, y, color, tolerance, negate, .. } => {
                        let ok = win::pixel_matches(*x, *y, &expand_vars(color, &vars), *tolerance);
                        if !(if *negate { !ok } else { ok }) { skip_until_endif = 1; }
                    }
                    MacroEvent::IfImage { path, tolerance, negate, .. } => {
                        let ok = image_contains(&expand_vars(path, &vars), *tolerance);
                        if !(if *negate { !ok } else { ok }) { skip_until_endif = 1; }
                    }
                    MacroEvent::Hotkey { keys, .. } => win::send_hotkey(&expand_vars(keys, &vars)),
                    MacroEvent::WindowLayout { title, x, y, width, height, .. } => {
                        win::move_window(&expand_vars(title, &vars), *x, *y, *width as i32, *height as i32);
                    }
                    MacroEvent::EndIf { .. } => {}
                }
                i += 1;
            }
            round = round.saturating_add(1);
            loops_done = round;
            if let Ok(mut pi) = play_info().lock() { pi.done_loops = loops_done; }
        }
        for (vk, scan, extended) in held_keys.into_iter().rev() { win::key(vk, scan, extended, true); }
        for button in held_buttons { win::mouse_button(&button, false); }
    }
    #[cfg(not(windows))]
    {
        let _ = (&events, &window_title, relative_coords, &secrets, repeat, speed, &mut held_keys, &mut held_buttons, &mut loops_done, &mut vars);
    }
    let duration_ms = started.elapsed().as_millis() as u64;
    record_run(db_path.as_deref(), macro_id, &macro_name, started_at, duration_ms, loops_done, status);
    let status_ru = match status {
        "completed" => "завершён",
        "stopped" => "остановлен",
        "timeout" => "остановлен по лимиту времени",
        "window_not_found" => "окно не найдено",
        _ => status,
    };
    notify_finished("DeskPilot — макрос", &format!("{}: {} · циклов {}", macro_name, status_ru, loops_done));
    PLAYING.store(false, Ordering::SeqCst);
    PAUSED.store(false, Ordering::SeqCst);
    PLAY_STOP.store(false, Ordering::SeqCst);
    if let Ok(mut pi) = play_info().lock() {
        pi.current_id = None; pi.repeat = 0; pi.done_loops = loops_done;
    }
}

fn start_recording_inner() -> Result<MacroStatus, String> {
    if PLAYING.load(Ordering::SeqCst) { return Err("Сейчас идёт воспроизведение макроса — сначала остановите его".into()); }
    start_hooks();
    if !HOOK_INSTALLED.load(Ordering::SeqCst) {
        for _ in 0..50 { if HOOK_INSTALLED.load(Ordering::SeqCst) { break; } std::thread::sleep(Duration::from_millis(10)); }
    }
    if !HOOK_INSTALLED.load(Ordering::SeqCst) { return Err("Не удалось запустить глобальный перехват ввода (Windows hook)".into()); }
    let (title, origin) = { #[cfg(windows)] { (win::foreground_title(), win::window_rect()) } #[cfg(not(windows))] { (String::new(), None) } };
    let now = now_ms();
    {
        let mut st = recorder().lock().unwrap_or_else(|e| e.into_inner());
        st.events.clear(); st.recording = true; st.last_event_ms = None; st.last_move_ms = 0;
        st.ignore_until_ms = now + RECORD_COUNTDOWN_MS;
        st.window_title = title;
        st.has_origin = origin.is_some();
        st.origin_x = origin.map(|o| o.0).unwrap_or(0);
        st.origin_y = origin.map(|o| o.1).unwrap_or(0);
    }
    RECORDING.store(true, Ordering::SeqCst);
    Ok(status_inner())
}

fn gesture_keys(gesture: &str) -> Vec<u16> {
    let mut out = Vec::new();
    for part in gesture.split('+') {
        let p = part.trim().to_ascii_lowercase();
        match p.as_str() {
            "ctrl" | "control" => out.push(0x11), "alt" | "menu" => out.push(0x12),
            "shift" => out.push(0x10), "super" | "win" => out.push(0x5B),
            _ if p.len() == 1 => { if let Some(c) = p.chars().next() { out.push(c.to_ascii_uppercase() as u16); } }
            _ => { if let Some(n) = p.strip_prefix('f').and_then(|s| s.parse::<u16>().ok()) { if (1..=24).contains(&n) { out.push(0x70 + n - 1); } } }
        }
    }
    out
}
fn trim_trailing_hotkey(events: &mut Vec<MacroEvent>, hotkeys: &[String]) {
    let mut keys: Vec<u16> = Vec::new();
    for hk in hotkeys { keys.extend(gesture_keys(hk)); }
    if keys.is_empty() { return; }
    let mut removed = 0;
    while removed < 12 {
        let Some(last) = events.last() else { break };
        let vk = match last { MacroEvent::KeyDown { vk, .. } | MacroEvent::KeyUp { vk, .. } => *vk, _ => break };
        if keys.contains(&vk) { events.pop(); removed += 1; } else { break; }
    }
}

fn stop_recording_inner(state: &AppState, trim_hotkey: bool) -> Result<MacroSummary, String> {
    RECORDING.store(false, Ordering::SeqCst);
    let (mut events, window_title, relative, ox, oy) = {
        let mut st = recorder().lock().unwrap_or_else(|e| e.into_inner());
        st.recording = false;
        (std::mem::take(&mut st.events), st.window_title.clone(), st.has_origin, st.origin_x, st.origin_y)
    };
    if relative {
        shift_mouse_coords(&mut events, -ox, -oy);
    }
    if trim_hotkey {
        let (rec_hk, stop_hk) = {
            let s = state.settings.lock().unwrap_or_else(|e| e.into_inner());
            (s.hotkey_macro_record.clone(), s.hotkey_macro_stop.clone())
        };
        trim_trailing_hotkey(&mut events, &[rec_hk, stop_hk]);
    }
    if events.is_empty() { return Err("Ничего не записано — макрос пуст".into()); }
    let name = next_macro_name(state);
    insert_macro(state, &name, &events, &window_title, relative)
}

fn play_macro_inner(state: &AppState, pm: Option<&crate::shell::passwords::PmState>, id: i64, repeat: u32, speed: f64, max_secs: Option<u64>) -> Result<MacroStatus, String> {
    if RECORDING.load(Ordering::SeqCst) { return Err("Сначала остановите запись макроса".into()); }
    if PLAYING.load(Ordering::SeqCst) { return Err("Воспроизведение уже запущено".into()); }
    let detail = load_macro(state, id)?;
    let (name, events, window_title, relative_coords) = (detail.name, detail.events, detail.window_title, detail.relative_coords);
    if events.is_empty() { return Err("В макросе нет событий".into()); }
    let mut secrets: HashMap<i64, String> = HashMap::new();
    for ev in &events {
        if let MacroEvent::TypeSecret { secret_id, .. } = ev {
            if !secrets.contains_key(secret_id) {
                let password = pm.and_then(|s| crate::shell::passwords::macro_password(s, *secret_id));
                match password {
                    Some(p) => { secrets.insert(*secret_id, p); }
                    None => return Err(format!("Не удалось взять пароль из сейфа (ID {}). Разблокируйте сейф паролей.", secret_id)),
                }
            }
        }
    }
    let repeat = repeat.min(100_000);
    let speed = speed.clamp(0.25, 4.0);
    PLAY_STOP.store(false, Ordering::SeqCst);
    PAUSED.store(false, Ordering::SeqCst);
    PLAYING.store(true, Ordering::SeqCst);
    if let Ok(mut pi) = play_info().lock() { pi.current_id = Some(id); pi.repeat = repeat; pi.done_loops = 0; }
    let db_path = Path::new(&state.paths.data_directory).join("deskpilot.db");
    std::thread::spawn(move || playback_loop(Some(db_path), id, name, events, window_title, relative_coords, secrets, repeat, speed, max_secs.unwrap_or(0)));
    Ok(status_inner())
}

// ================= Команды Tauri =================

#[tauri::command]
pub fn cmd_macro_list(state: State<'_, Arc<AppState>>, query: Option<String>, favorite_only: Option<bool>) -> Vec<MacroSummary> {
    list_macros_inner(state.inner(), query.as_deref(), favorite_only.unwrap_or(false))
}
#[tauri::command]
pub fn cmd_macro_status() -> MacroStatus { status_inner() }
#[tauri::command]
pub fn cmd_macro_record_start() -> Result<MacroStatus, String> { start_recording_inner() }
#[tauri::command]
pub fn cmd_macro_record_stop(state: State<'_, Arc<AppState>>) -> Result<MacroSummary, String> { stop_recording_inner(state.inner(), false) }
#[tauri::command]
pub fn cmd_macro_record_cancel() -> MacroStatus {
    RECORDING.store(false, Ordering::SeqCst);
    let mut st = recorder().lock().unwrap_or_else(|e| e.into_inner());
    st.recording = false; st.events.clear(); st.last_event_ms = None;
    drop(st);
    status_inner()
}
#[tauri::command]
pub fn cmd_macro_play(state: State<'_, Arc<AppState>>, pm: State<'_, crate::shell::passwords::PmState>, id: i64, repeat: Option<u32>, speed: Option<f64>, max_secs: Option<u64>) -> Result<MacroStatus, String> {
    play_macro_inner(state.inner(), Some(pm.inner()), id, repeat.unwrap_or(1), speed.unwrap_or(1.0), max_secs)
}
#[tauri::command]
pub fn cmd_macro_stop() -> MacroStatus {
    PLAY_STOP.store(true, Ordering::SeqCst);
    status_inner()
}
#[tauri::command]
pub fn cmd_macro_pause() -> MacroStatus {
    if PLAYING.load(Ordering::SeqCst) { PAUSED.store(true, Ordering::SeqCst); }
    status_inner()
}
#[tauri::command]
pub fn cmd_macro_resume() -> MacroStatus {
    PAUSED.store(false, Ordering::SeqCst);
    status_inner()
}
#[tauri::command]
pub fn cmd_macro_get(state: State<'_, Arc<AppState>>, id: i64) -> Option<MacroDetail> { load_macro(state.inner(), id).ok() }
#[tauri::command]
pub fn cmd_macro_rename(state: State<'_, Arc<AppState>>, id: i64, name: String) -> Result<Vec<MacroSummary>, String> {
    let name = name.trim();
    if name.is_empty() { return Err("Название макроса не может быть пустым".into()); }
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        conn.execute("UPDATE macros SET name = ?2, updated_at = ?3 WHERE id = ?1", rusqlite::params![id, name, now_secs()])
            .map_err(|e| format!("Не удалось переименовать макрос: {e}"))?;
    }
    Ok(list_macros_inner(state.inner(), None, false))
}
#[tauri::command]
pub fn cmd_macro_update(
    app: AppHandle, state: State<'_, Arc<AppState>>, id: i64, name: String, events: Vec<MacroEvent>,
    folder: Option<String>, tags: Option<String>, favorite: Option<bool>, hotkey: Option<String>,
) -> Result<Vec<MacroSummary>, String> {
    let name = if name.trim().is_empty() { format!("Макрос {id}") } else { name.trim().to_string() };
    if events.len() > MAX_EVENTS { return Err("Слишком много шагов в макросе".into()); }
    let detail = load_macro(state.inner(), id)?;
    save_backup(state.inner(), id, &detail.name, &detail.events);
    let json = serde_json::to_string(&events).map_err(|e| e.to_string())?;
    let duration: u64 = events.iter().map(|e| e.delay_ms() as u64).sum();
    let folder = folder.unwrap_or(detail.folder);
    let tags = tags.unwrap_or(detail.tags);
    let favorite = favorite.unwrap_or(detail.favorite);
    let hotkey = hotkey.unwrap_or(detail.hotkey).trim().to_string();
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        conn.execute(
            "UPDATE macros SET name=?2, events_json=?3, event_count=?4, duration_ms=?5,
                    updated_at=?6, folder=?7, tags=?8, favorite=?9, hotkey=?10 WHERE id=?1",
            rusqlite::params![id, name, json, events.len() as i64, duration as i64, now_secs(), folder, tags, if favorite {1i64} else {0i64}, hotkey],
        ).map_err(|e| format!("Не удалось сохранить макрос: {e}"))?;
    }
    save_backup(state.inner(), id, &name, &events);
    let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let _ = crate::shell::hotkey::apply_all(&app, &settings);
    Ok(list_macros_inner(state.inner(), None, false))
}
#[tauri::command]
pub fn cmd_macro_duplicate(state: State<'_, Arc<AppState>>, id: i64) -> Result<Vec<MacroSummary>, String> {
    let d = load_macro(state.inner(), id)?;
    let name = format!("{} (копия)", d.name);
    insert_macro(state.inner(), &name, &d.events, &d.window_title, d.relative_coords)?;
    Ok(list_macros_inner(state.inner(), None, false))
}
#[tauri::command]
pub fn cmd_macro_merge(state: State<'_, Arc<AppState>>, ids: Vec<i64>, name: Option<String>) -> Result<Vec<MacroSummary>, String> {
    if ids.len() < 2 { return Err("Выберите хотя бы два макроса".into()); }
    let mut all: Vec<MacroEvent> = Vec::new();
    for id in &ids {
        let d = load_macro(state.inner(), *id)?;
        all.extend(d.events);
    }
    if all.len() > MAX_EVENTS { return Err("Слишком много шагов в объединённом макросе".into()); }
    let title = name.unwrap_or_else(|| format!("Объединённый макрос {}", ids.len()));
    insert_macro(state.inner(), &title, &all, "", false)?;
    Ok(list_macros_inner(state.inner(), None, false))
}
#[tauri::command]
pub fn cmd_macro_delete(app: AppHandle, state: State<'_, Arc<AppState>>, id: i64) -> Vec<MacroSummary> {
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        let _ = conn.execute("DELETE FROM macros WHERE id = ?1", rusqlite::params![id]);
    }
    let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let _ = crate::shell::hotkey::apply_all(&app, &settings);
    list_macros_inner(state.inner(), None, false)
}
#[tauri::command]
pub fn cmd_macro_toggle_favorite(state: State<'_, Arc<AppState>>, id: i64) -> Vec<MacroSummary> {
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        ensure_schema(&conn);
        let _ = conn.execute("UPDATE macros SET favorite = CASE WHEN favorite=0 THEN 1 ELSE 0 END WHERE id=?1", rusqlite::params![id]);
    }
    list_macros_inner(state.inner(), None, false)
}
#[tauri::command]
pub fn cmd_macro_export_json(state: State<'_, Arc<AppState>>, id: i64) -> Result<String, String> {
    let d = load_macro(state.inner(), id)?;
    serde_json::to_string_pretty(&serde_json::json!({
        "format": "deskpilot-macro", "version": 2, "name": d.name, "folder": d.folder,
        "tags": d.tags, "hotkey": d.hotkey, "relative_coords": d.relative_coords,
        "events": d.events, "window_title": d.window_title
    })).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_macro_import_json(state: State<'_, Arc<AppState>>, json: String) -> Result<Vec<MacroSummary>, String> {
    let value: serde_json::Value = serde_json::from_str(&json).map_err(|e| format!("Некорректный JSON: {e}"))?;
    let list = if value.is_array() { value.as_array().cloned().unwrap_or_default() } else { vec![value] };
    if list.is_empty() { return Err("Нет макросов для импорта".into()); }
    let mut count = 0;
    for item in list {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("Импортированный макрос").trim().to_string();
        let events_val = item.get("events").cloned().ok_or("В макросе нет поля events")?;
        let events: Vec<MacroEvent> = serde_json::from_value(events_val).map_err(|e| format!("Ошибка в шагах макроса: {e}"))?;
        if events.len() > MAX_EVENTS { return Err("Слишком много шагов".into()); }
        let rel = item.get("relative_coords").and_then(|v| v.as_bool()).unwrap_or(false);
        let s = insert_macro(state.inner(), &name, &events, item.get("window_title").and_then(|v| v.as_str()).unwrap_or(""), rel)?;
        if let (Some(folder), Some(tags)) = (item.get("folder").and_then(|v| v.as_str()), item.get("tags").and_then(|v| v.as_str())) {
            let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
            let _ = conn.execute("UPDATE macros SET folder=?2, tags=?3 WHERE id=?1", rusqlite::params![s.id, folder, tags]);
        }
        count += 1;
    }
    let _ = count;
    Ok(list_macros_inner(state.inner(), None, false))
}
#[tauri::command]
pub fn cmd_macro_runs(state: State<'_, Arc<AppState>>) -> Vec<MacroRun> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT id, macro_id, name, started_at, duration_ms, loops, status FROM macro_runs ORDER BY id DESC LIMIT 60") {
        if let Ok(rows) = stmt.query_map([], |r| Ok(MacroRun {
            id: r.get(0)?, macro_id: r.get(1)?, name: r.get(2)?, started_at: r.get(3)?,
            duration_ms: r.get::<_, i64>(4)?.max(0) as u64, loops: r.get::<_, i64>(5)?.max(0) as u32, status: r.get(6)?,
        })) { out.extend(rows.flatten()); }
    }
    out
}
#[tauri::command]
pub fn cmd_macro_open_folder(state: State<'_, Arc<AppState>>, path: Option<String>) -> bool {
    let target = path.filter(|p| !p.trim().is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        let dir = Path::new(&state.paths.data_directory).join("macro-backups");
        let _ = std::fs::create_dir_all(&dir);
        dir
    });
    #[cfg(windows)]
    {
        let mut cmd = Command::new("explorer.exe");
        cmd.arg(&target);
        crate::shell::hide_console(&mut cmd);
        let _ = cmd.spawn();
        true
    }
    #[cfg(not(windows))]
    { let _ = target; false }
}

#[cfg(windows)]
fn virtual_screen_origin() -> (i32, i32) {
    #[link(name = "user32")]
    extern "system" { fn GetSystemMetrics(index: i32) -> i32; }
    unsafe { (GetSystemMetrics(76), GetSystemMetrics(77)) }
}
#[cfg(not(windows))]
fn virtual_screen_origin() -> (i32, i32) { (0, 0) }

/// Снимок области экрана (X/Y — абсолютные координаты виртуального рабочего стола,
/// включая все мониторы): сохраняет PNG в «Изображения\DeskPilot» и возвращает путь.
#[tauri::command]
pub fn cmd_macro_screenshot_region(x: i32, y: i32, width: u32, height: u32) -> Result<String, String> {
    if width == 0 || height == 0 { return Err("Ширина и высота области должны быть больше нуля".into()); }
    let full = crate::shell::commands::screenshot_to_pictures()?;
    let img = image::open(&full).map_err(|e| format!("Не удалось открыть снимок экрана: {e}"))?;
    let iw = img.width() as i32;
    let ih = img.height() as i32;
    let (vx, vy) = virtual_screen_origin();
    let rx = (x - vx).max(0).min(iw.saturating_sub(1));
    let ry = (y - vy).max(0).min(ih.saturating_sub(1));
    let rw = (width as i32).min(iw - rx).max(1) as u32;
    let rh = (height as i32).min(ih - ry).max(1) as u32;
    let cropped = img.crop_imm(rx as u32, ry as u32, rw, rh);
    let out = Path::new(&full).with_file_name(format!("region_{}.png", now_ms()));
    cropped.save(&out).map_err(|e| format!("Не удалось сохранить фрагмент: {e}"))?;
    let _ = std::fs::remove_file(&full);
    Ok(out.to_string_lossy().to_string())
}

/// Разовая очистка: старые записи истории буфера и старые изображения/скриншоты.
#[tauri::command]
pub fn cmd_macro_cleanup(state: State<'_, Arc<AppState>>, days: Option<u32>) -> String {
    let days = days.unwrap_or(30) as i64;
    let cutoff = now_secs().saturating_sub(days.max(0) * 86_400);
    let mut removed_clip = 0usize;
    {
        let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
        removed_clip = conn.execute(
            "DELETE FROM clipboard WHERE pinned = 0 AND CAST(strftime('%s', ts) AS INTEGER) <= ?1",
            rusqlite::params![cutoff],
        ).unwrap_or(0);
    }
    let cutoff_ms = now_ms().saturating_sub((days.max(0) as u64) * 86_400_000);
    let mut files = 0usize;
    let mut bytes = 0u64;
    let profile = std::env::var("USERPROFILE").unwrap_or_default();
    let dirs = vec![
        Path::new(&profile).join("Pictures").join("DeskPilot"),
        Path::new(&state.paths.data_directory).join("clip"),
    ];
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() { continue; }
            let Ok(meta) = entry.metadata() else { continue };
            let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
            if mtime <= cutoff_ms && std::fs::remove_file(&p).is_ok() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    format!("Удалено из истории буфера: {}. Удалено старых изображений/скриншотов: {} ({} КБ).", removed_clip, files, bytes / 1024)
}

// ================= Горячие клавиши =================

/// Пары (id макроса, сочетание) для регистрации персональных хоткеев.
pub fn macro_hotkeys(state: &AppState) -> Vec<(i64, String)> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_schema(&conn);
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT id, hotkey FROM macros WHERE TRIM(COALESCE(hotkey,'')) <> ''") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
            out.extend(rows.flatten());
        }
    }
    out
}

pub fn play_macro_by_id<R: Runtime>(app: &AppHandle<R>, id: i64) {
    if RECORDING.load(Ordering::SeqCst) || PLAYING.load(Ordering::SeqCst) { return; }
    let state = app.state::<Arc<AppState>>().inner().clone();
    let pm = app.state::<crate::shell::passwords::PmState>();
    let _ = play_macro_inner(&state, Some(pm.inner()), id, 1, 1.0, Some(3600));
}

pub fn hotkey_toggle_record<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    if RECORDING.load(Ordering::SeqCst) { let _ = stop_recording_inner(&state, true); }
    else if !PLAYING.load(Ordering::SeqCst) { let _ = start_recording_inner(); }
}
pub fn hotkey_play_recent<R: Runtime>(app: &AppHandle<R>) {
    if RECORDING.load(Ordering::SeqCst) || PLAYING.load(Ordering::SeqCst) { return; }
    let state = app.state::<Arc<AppState>>().inner().clone();
    let list = list_macros_inner(&state, None, false);
    let pm = app.state::<crate::shell::passwords::PmState>();
    if let Some(first) = list.first() { let _ = play_macro_inner(&state, Some(pm.inner()), first.id, 1, 1.0, None); }
}
pub fn hotkey_stop<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    if RECORDING.load(Ordering::SeqCst) { let _ = stop_recording_inner(&state, true); }
    else { PLAY_STOP.store(true, Ordering::SeqCst); }
}
