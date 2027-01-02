//! Рабочий стол в стиле iTop Easy Desktop: боксы для иконок, классификация,
//! приватные боксы, порталы папок, виджеты, страницы и окно-оверлей рабочего стола.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::core::config::AppSettings;
use crate::data::AppState;

/// Пока окно рабочего стола временно активировано для диалога — не уводить его вниз.
static FOCUS_LOCK: AtomicBool = AtomicBool::new(false);

// ===========================================================================
// Модель документа рабочего стола
// ===========================================================================

#[derive(Clone, Serialize, Deserialize)]
pub struct DeskPage {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeskTab {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeskBox {
    pub id: String,
    #[serde(default)]
    pub page: String,
    pub name: String,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default = "default_box_w")]
    pub w: i32,
    #[serde(default = "default_box_h")]
    pub h: i32,
    #[serde(default)]
    pub collapsed: bool,
    /// Автосворачивание при уходе курсора: None — как в общих настройках,
    /// Some(true/false) — переопределить для этого бокса.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_collapse: Option<bool>,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default = "default_box_color")]
    pub color: String,
    #[serde(default = "default_font")]
    pub font: String,
    #[serde(default = "default_font_size")]
    pub font_size: u32,
    #[serde(default)]
    pub private: bool,
    #[serde(default = "default_sort")]
    pub sort: String,
    #[serde(default)]
    pub tabs: Vec<DeskTab>,
    #[serde(default)]
    pub active_tab: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeskItem {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default = "default_item_kind")]
    pub kind: String,
    #[serde(default)]
    pub box_id: String,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub usage: i64,
    #[serde(default)]
    pub last_used: i64,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mtime: i64,
    #[serde(default)]
    pub ext: String,
    #[serde(default)]
    pub missing: bool,
    #[serde(default)]
    pub portal: bool,
    #[serde(default)]
    pub tab: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeskWidget {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default = "default_widget_w")]
    pub w: i32,
    #[serde(default = "default_widget_h")]
    pub h: i32,
    #[serde(default = "default_widget_opacity")]
    pub opacity: f64,
    /// Автосворачивание при уходе курсора: None — как в общих настройках,
    /// Some(true/false) — переопределить для этого виджета.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_collapse: Option<bool>,
    /// Цвет акцента (HEX) — пустая строка означает стандартную тёмную панель.
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub data: Value,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeskRules {
    #[serde(default = "default_docs_ext")]
    pub docs: Vec<String>,
    #[serde(default = "default_images_ext")]
    pub images: Vec<String>,
    #[serde(default = "default_apps_ext")]
    pub apps: Vec<String>,
}

impl Default for DeskRules {
    fn default() -> Self {
        Self { docs: default_docs_ext(), images: default_images_ext(), apps: default_apps_ext() }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct DeskDoc {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub pages: Vec<DeskPage>,
    #[serde(default)]
    pub active_page: String,
    #[serde(default)]
    pub boxes: Vec<DeskBox>,
    #[serde(default)]
    pub items: Vec<DeskItem>,
    #[serde(default)]
    pub widgets: Vec<DeskWidget>,
    #[serde(default)]
    pub rules: DeskRules,
}

impl Default for DeskDoc {
    fn default() -> Self {
        Self {
            version: 1,
            pages: vec![DeskPage { id: "p1".into(), name: "Страница 1".into() }],
            active_page: "p1".into(),
            boxes: Vec::new(),
            items: Vec::new(),
            widgets: Vec::new(),
            rules: DeskRules::default(),
        }
    }
}

fn default_version() -> u32 { 1 }
fn default_box_w() -> i32 { 320 }
fn default_box_h() -> i32 { 300 }
fn default_widget_w() -> i32 { 260 }
fn default_widget_h() -> i32 { 200 }
fn default_widget_opacity() -> f64 { 0.92 }
fn default_opacity() -> f64 { 0.88 }
fn default_box_color() -> String { "#1e293b".into() }
fn default_font() -> String { "system".into() }
fn default_font_size() -> u32 { 13 }
fn default_sort() -> String { "name".into() }
fn default_item_kind() -> String { "file".into() }

fn default_docs_ext() -> Vec<String> {
    [".txt", ".md", ".pdf", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".csv", ".rtf", ".odt", ".json", ".xml"]
        .iter().map(|s| s.to_string()).collect()
}
fn default_images_ext() -> Vec<String> {
    [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".svg", ".ico", ".tif", ".tiff"]
        .iter().map(|s| s.to_string()).collect()
}
fn default_apps_ext() -> Vec<String> {
    [".exe", ".lnk", ".msi", ".bat", ".cmd", ".url", ".appref-ms"]
        .iter().map(|s| s.to_string()).collect()
}

// ===========================================================================
// Вспомогательные функции
// ===========================================================================

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// FNV-1a 64 для стабильных идентификаторов по пути.
fn fnv_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn item_id_for(path: &str) -> String {
    format!("d{}", fnv_hex(&path.to_lowercase()))
}

fn clean_text(s: &str, max: usize, def: &str) -> String {
    let t: String = s.trim().chars().take(max).collect();
    if t.is_empty() { def.to_string() } else { t }
}

fn valid_hex_color(s: &str) -> Option<String> {
    let t = s.trim().to_lowercase();
    if t.len() == 7 && t.starts_with('#') && t.chars().skip(1).all(|c| c.is_ascii_hexdigit()) {
        Some(t)
    } else {
        None
    }
}

fn hex_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 2);
    for b in data {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let val = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    for pair in bytes.chunks(2) {
        out.push(val(pair[0])? * 16 + val(pair[1])?);
    }
    Some(out)
}

// ===========================================================================
// WinAPI (окно рабочего стола, системные иконки, файловые операции)
// ===========================================================================

#[cfg(windows)]
mod win {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[repr(C)]
    pub struct ShFileOpStructW {
        pub hwnd: isize,
        pub w_func: u32,
        pub p_from: *const u16,
        pub p_to: *const u16,
        pub f_flags: u16,
        pub f_any_operations_aborted: i32,
        pub h_name_mappings: isize,
        pub lpsz_progress_title: *const u16,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        pub fn FindWindowExW(parent: isize, after: isize, class: *const u16, title: *const u16) -> isize;
        pub fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        pub fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        pub fn SetWindowLongPtrW(hwnd: isize, index: i32, val: isize) -> isize;
        pub fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        pub fn GetForegroundWindow() -> isize;
        pub fn SetForegroundWindow(hwnd: isize) -> i32;
        pub fn IsWindowVisible(hwnd: isize) -> i32;
        pub fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        pub fn GetCursorPos(pt: *mut Point) -> i32;
        pub fn SetCursorPos(x: i32, y: i32) -> i32;
        pub fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
        pub fn GetSystemMetrics(index: i32) -> i32;
        pub fn GetWindow(hwnd: isize, cmd: u32) -> isize;
        pub fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    }

    #[link(name = "shell32")]
    extern "system" {
        pub fn SHFileOperationW(op: *mut ShFileOpStructW) -> i32;
    }
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn virtual_screen() -> (i32, i32, i32, i32) {
    unsafe {
        let vx = win::GetSystemMetrics(76);
        let vy = win::GetSystemMetrics(77);
        let mut vw = win::GetSystemMetrics(78);
        let mut vh = win::GetSystemMetrics(79);
        if vw <= 0 || vh <= 0 {
            vw = win::GetSystemMetrics(0);
            vh = win::GetSystemMetrics(1);
        }
        (vx, vy, vw, vh)
    }
}

#[cfg(not(windows))]
fn virtual_screen() -> (i32, i32, i32, i32) {
    (0, 0, 1920, 1080)
}

/// Находит список иконок рабочего стола (SysListView32) за оболочкой Windows.
#[cfg(windows)]
fn find_desktop_listview() -> isize {
    unsafe {
        let cls_progman = to_wide("Progman");
        let cls_shell = to_wide("SHELLDLL_DefView");
        let cls_list = to_wide("SysListView32");
        let cls_worker = to_wide("WorkerW");
        let null = std::ptr::null();
        let mut lv = 0isize;
        let progman = win::FindWindowW(cls_progman.as_ptr(), null);
        if progman != 0 {
            let def = win::FindWindowExW(progman, 0, cls_shell.as_ptr(), null);
            if def != 0 {
                lv = win::FindWindowExW(def, 0, cls_list.as_ptr(), null);
            }
        }
        if lv == 0 {
            let mut w = 0isize;
            loop {
                w = win::FindWindowExW(0, w, cls_worker.as_ptr(), null);
                if w == 0 {
                    break;
                }
                let def = win::FindWindowExW(w, 0, cls_shell.as_ptr(), null);
                if def != 0 {
                    let list = win::FindWindowExW(def, 0, cls_list.as_ptr(), null);
                    if list != 0 {
                        lv = list;
                        break;
                    }
                }
            }
        }
        lv
    }
}

/// Скрывает или показывает стандартные иконки рабочего стола Windows.
pub fn set_native_icons_visible(visible: bool) {
    #[cfg(windows)]
    unsafe {
        let lv = find_desktop_listview();
        if lv != 0 {
            win::ShowWindow(lv, if visible { 5 } else { 0 });
        }
    }
    #[cfg(not(windows))]
    let _ = visible;
}

// ===========================================================================
// Хранилище в SQLite (JSON-документ и приватные боксы)
// ===========================================================================

fn ensure_store(conn: &rusqlite::Connection) {
    let _ = conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS desk_store (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS desk_private (
    box_id TEXT PRIMARY KEY,
    pw_hash TEXT NOT NULL,
    recovery_hash TEXT NOT NULL
);
"#,
    );
}

fn load_doc(conn: &rusqlite::Connection) -> DeskDoc {
    ensure_store(conn);
    let text: Option<String> = conn
        .query_row("SELECT value FROM desk_store WHERE key = 'doc'", [], |r| r.get(0))
        .ok();
    text.and_then(|t| serde_json::from_str::<DeskDoc>(&t).ok()).unwrap_or_default()
}

fn save_doc(conn: &rusqlite::Connection, doc: &DeskDoc) -> Result<(), String> {
    ensure_store(conn);
    let text = serde_json::to_string(doc).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO desk_store (key, value) VALUES ('doc', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![text],
    )
    .map_err(|e| format!("Не удалось сохранить рабочий стол: {e}"))?;
    Ok(())
}

fn has_private(conn: &rusqlite::Connection, box_id: &str) -> bool {
    conn.query_row(
        "SELECT COUNT(*) FROM desk_private WHERE box_id = ?1",
        rusqlite::params![box_id],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n > 0)
    .unwrap_or(false)
}

// ===========================================================================
// Приватные боксы: Argon2id-хэши пароля и кода восстановления
// ===========================================================================

fn hash_secret(secret: &str) -> String {
    use rand_core::RngCore;
    let mut salt = [0u8; 16];
    rand_core::OsRng.fill_bytes(&mut salt);
    let Ok(params) = argon2::Params::new(19456, 2, 1, Some(32)) else { return String::new() };
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut key = [0u8; 32];
    if argon.hash_password_into(secret.as_bytes(), &salt, &mut key).is_err() {
        return String::new();
    }
    format!("{}:{}", hex_encode(&salt), hex_encode(&key))
}

fn verify_secret(secret: &str, stored: &str) -> bool {
    let mut parts = stored.splitn(2, ':');
    let (Some(salt_hex), Some(key_hex)) = (parts.next(), parts.next()) else { return false };
    let (Some(salt), Some(key)) = (hex_decode(salt_hex), hex_decode(key_hex)) else { return false };
    if salt.len() != 16 || key.len() != 32 {
        return false;
    }
    let Ok(params) = argon2::Params::new(19456, 2, 1, Some(32)) else { return false };
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut got = [0u8; 32];
    argon.hash_password_into(secret.as_bytes(), &salt, &mut got).is_ok() && got[..] == key[..]
}

fn generate_recovery_code() -> String {
    use rand_core::RngCore;
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 16];
    rand_core::OsRng.fill_bytes(&mut bytes);
    let mut parts = Vec::new();
    for chunk in bytes.chunks(4) {
        let s: String = chunk.iter().map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char).collect();
        parts.push(s);
    }
    format!("DP-{}", parts.join("-"))
}

// ===========================================================================
// Классификация и синхронизация иконок рабочего стола
// ===========================================================================

fn desktop_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let mut push = |p: std::path::PathBuf| {
        if p.is_dir() && !dirs.iter().any(|d| d.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
            dirs.push(p);
        }
    };
    if let Ok(profile) = std::env::var("USERPROFILE") {
        push(std::path::Path::new(&profile).join("Desktop"));
        push(std::path::Path::new(&profile).join("OneDrive").join("Desktop"));
    }
    if let Ok(public) = std::env::var("PUBLIC") {
        push(std::path::Path::new(&public).join("Desktop"));
    }
    dirs
}

/// Тип файла для иконки и группировки: dir | app | image | doc | file.
fn kind_for(rules: &DeskRules, is_dir: bool, ext: &str) -> &'static str {
    if is_dir {
        return "dir";
    }
    let e = ext.trim().to_lowercase();
    if rules.apps.iter().any(|x| x == &e) {
        "app"
    } else if rules.images.iter().any(|x| x == &e) {
        "image"
    } else if rules.docs.iter().any(|x| x == &e) {
        "doc"
    } else {
        "file"
    }
}

/// Группа для одноклик-сортировки: docs | images | apps | folders.
fn classify_group(rules: &DeskRules, is_dir: bool, ext: &str) -> &'static str {
    if is_dir {
        return "folders";
    }
    let e = ext.trim().to_lowercase();
    if rules.apps.iter().any(|x| x == &e) {
        "apps"
    } else if rules.images.iter().any(|x| x == &e) {
        "images"
    } else {
        let _ = rules.docs.iter().any(|x| x == &e);
        "docs"
    }
}

/// Добавляет в документ новые иконки с рабочего стола и обновляет метаданные.
fn sync_desktop_items(doc: &mut DeskDoc) -> bool {
    let mut changed = false;
    let rules = doc.rules.clone();
    for dir in desktop_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path = entry.path();
            let pstr = path.to_string_lossy().to_string();
            let meta = entry.metadata().ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let ext = if is_dir {
                String::new()
            } else {
                path.extension().map(|x| format!(".{}", x.to_string_lossy().to_lowercase())).unwrap_or_default()
            };
            let kind = kind_for(&rules, is_dir, &ext).to_string();
            if let Some(it) = doc.items.iter_mut().find(|i| !i.portal && i.path.eq_ignore_ascii_case(&pstr)) {
                if it.name != name || it.size != size || it.mtime != mtime || it.ext != ext || it.kind != kind || it.missing {
                    it.name = name;
                    it.size = size;
                    it.mtime = mtime;
                    it.ext = ext;
                    it.kind = kind;
                    it.missing = false;
                    changed = true;
                }
            } else if !doc.items.iter().any(|i| i.path.eq_ignore_ascii_case(&pstr)) {
                doc.items.push(DeskItem {
                    id: item_id_for(&pstr),
                    name,
                    path: pstr,
                    kind,
                    box_id: String::new(),
                    x: 0,
                    y: 0,
                    usage: 0,
                    last_used: 0,
                    size,
                    mtime,
                    ext,
                    missing: false,
                    portal: false,
                    tab: String::new(),
                });
                changed = true;
            }
        }
    }
    for it in doc.items.iter_mut().filter(|i| !i.portal) {
        if !it.missing && !std::path::Path::new(&it.path).exists() {
            it.missing = true;
            changed = true;
        }
    }
    changed
}

fn normalize_exts(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in list {
        let t = raw.trim().to_lowercase();
        if t.is_empty() {
            continue;
        }
        let e = if t.starts_with('.') { t } else { format!(".{t}") };
        if e.len() < 2 || e.len() > 14 || e.chars().any(|c| c.is_whitespace() || c == '/' || c == '\\') {
            continue;
        }
        if !out.contains(&e) {
            out.push(e);
        }
        if out.len() >= 80 {
            break;
        }
    }
    out
}

fn normalize_rules(mut rules: DeskRules) -> DeskRules {
    rules.docs = normalize_exts(rules.docs);
    rules.images = normalize_exts(rules.images);
    rules.apps = normalize_exts(rules.apps);
    rules
}

/// Приводит документ к безопасному виду. Возвращает ошибку, если превышен лимит боксов.
fn sanitize_doc(mut doc: DeskDoc, conn: &rusqlite::Connection, is_pro: bool) -> Result<DeskDoc, String> {
    let limit = if is_pro { 50usize } else { 3usize };
    if doc.boxes.len() > limit {
        return Err(if is_pro {
            "Слишком много боксов (максимум 50)".into()
        } else {
            "Бесплатная версия позволяет не более 3 боксов. Оформите Pro в «Настройки → Лицензия».".into()
        });
    }
    // Страницы
    doc.pages.retain(|p| !p.id.trim().is_empty());
    doc.pages.truncate(10);
    if doc.pages.is_empty() {
        doc.pages.push(DeskPage { id: "p1".into(), name: "Страница 1".into() });
    }
    let mut seen_pages: Vec<String> = Vec::new();
    for (i, p) in doc.pages.iter_mut().enumerate() {
        if seen_pages.iter().any(|x| x == &p.id) {
            p.id = format!("p{}_{}", now_secs(), i);
        }
        p.id = clean_text(&p.id, 40, "p1");
        p.name = clean_text(&p.name, 40, "Страница");
        seen_pages.push(p.id.clone());
    }
    if !seen_pages.contains(&doc.active_page) {
        doc.active_page = doc.pages[0].id.clone();
    }
    // Боксы
    let mut seen_boxes: Vec<String> = Vec::new();
    for (i, b) in doc.boxes.iter_mut().enumerate() {
        if b.id.trim().is_empty() || seen_boxes.contains(&b.id) {
            b.id = format!("b{}_{}", now_secs(), i);
        }
        b.id = clean_text(&b.id, 60, "b");
        if !seen_pages.contains(&b.page) {
            b.page = doc.active_page.clone();
        }
        b.name = clean_text(&b.name, 60, "Бокс");
        b.x = b.x.clamp(-3000, 9000);
        b.y = b.y.clamp(-3000, 9000);
        b.w = b.w.clamp(180, 2000);
        b.h = b.h.clamp(70, 2000);
        if !b.opacity.is_finite() {
            b.opacity = default_opacity();
        }
        b.opacity = b.opacity.clamp(0.35, 1.0);
        b.color = valid_hex_color(&b.color).unwrap_or_else(default_box_color);
        if !matches!(b.font.as_str(), "system" | "segoe" | "georgia" | "consolas") {
            b.font = default_font();
        }
        b.font_size = b.font_size.clamp(10, 28);
        if !matches!(b.sort.as_str(), "name" | "size" | "date" | "usage") {
            b.sort = default_sort();
        }
        // Вкладки внутри бокса.
        b.tabs.truncate(12);
        let mut seen_tabs: Vec<String> = Vec::new();
        for (ti, t) in b.tabs.iter_mut().enumerate() {
            if t.id.trim().is_empty() || seen_tabs.contains(&t.id) {
                t.id = format!("t{}_{}", now_secs(), ti);
            }
            t.id = clean_text(&t.id, 60, "t");
            t.name = clean_text(&t.name, 40, "Вкладка");
            seen_tabs.push(t.id.clone());
        }
        if !b.tabs.iter().any(|t| t.id == b.active_tab) {
            b.active_tab = b.tabs.first().map(|t| t.id.clone()).unwrap_or_default();
        }
        b.private = b.private && has_private(conn, &b.id);
        seen_boxes.push(b.id.clone());
    }
    // Элементы
    doc.items.truncate(2000);
    let mut seen_items: Vec<String> = Vec::new();
    for (i, it) in doc.items.iter_mut().enumerate() {
        if it.id.trim().is_empty() || seen_items.contains(&it.id) {
            it.id = format!("i{}_{}", now_secs(), i);
        }
        it.id = clean_text(&it.id, 80, "i");
        it.name = clean_text(&it.name, 200, "Без имени");
        it.path = it.path.trim().chars().take(1000).collect();
        if !matches!(it.kind.as_str(), "file" | "dir" | "app" | "image" | "doc" | "other" | "portal") {
            it.kind = default_item_kind();
        }
        if it.portal {
            it.kind = "portal".into();
        }
        if !it.box_id.is_empty() && !seen_boxes.contains(&it.box_id) {
            it.box_id.clear();
        }
        if !it.box_id.is_empty() {
            it.tab = clean_text(&it.tab, 60, "");
            if let Some(bx) = doc.boxes.iter().find(|b| b.id == it.box_id) {
                let valid = !it.tab.is_empty() && bx.tabs.iter().any(|t| t.id == it.tab);
                if !valid {
                    it.tab = if !bx.active_tab.is_empty() && bx.tabs.iter().any(|t| t.id == bx.active_tab) {
                        bx.active_tab.clone()
                    } else {
                        bx.tabs.first().map(|t| t.id.clone()).unwrap_or_default()
                    };
                }
            }
        } else {
            it.tab.clear();
        }
        it.usage = it.usage.clamp(0, 1_000_000);
        seen_items.push(it.id.clone());
    }
    // Виджеты
    doc.widgets.truncate(60);
    let mut seen_widgets: Vec<String> = Vec::new();
    for (i, w) in doc.widgets.iter_mut().enumerate() {
        if w.id.trim().is_empty() || seen_widgets.contains(&w.id) {
            w.id = format!("w{}_{}", now_secs(), i);
        }
        w.id = clean_text(&w.id, 60, "w");
        if !matches!(
            w.kind.as_str(),
            "clock" | "calendar" | "notes" | "weather" | "pomodoro" | "quick" | "system" | "net" | "messages" | "player"
        ) {
            w.kind = "clock".into();
        }
        if !seen_pages.contains(&w.page) {
            w.page = doc.active_page.clone();
        }
        w.x = w.x.clamp(-3000, 9000);
        w.y = w.y.clamp(-3000, 9000);
        w.w = w.w.clamp(180, 900);
        w.h = w.h.clamp(100, 800);
        if !w.opacity.is_finite() {
            w.opacity = default_widget_opacity();
        }
        w.opacity = w.opacity.clamp(0.35, 1.0);
        w.color = valid_hex_color(&w.color).unwrap_or_default();
        if !w.data.is_object() {
            w.data = json!({});
        }
        if let Some(obj) = w.data.as_object_mut() {
            if let Some(serde_json::Value::String(t)) = obj.get("text") {
                if t.chars().count() > 50_000 {
                    let cut: String = t.chars().take(50_000).collect();
                    obj.insert("text".into(), serde_json::Value::String(cut));
                }
            }
        }
        seen_widgets.push(w.id.clone());
    }
    doc.rules = normalize_rules(std::mem::take(&mut doc.rules));
    Ok(doc)
}

fn state_payload(state: &AppState, doc: DeskDoc) -> Value {
    let _ = state;
    let is_pro = crate::core::license::is_pro();
    let max_boxes = if is_pro { 50usize } else { 3usize };
    json!({
        "doc": doc,
        "is_pro": is_pro,
        "max_boxes": max_boxes,
        "box_count": doc.boxes.len(),
    })
}

// ===========================================================================
// Команды документа рабочего стола
// ===========================================================================

#[tauri::command]
pub fn cmd_desk_state(state: State<'_, Arc<AppState>>) -> Value {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    if sync_desktop_items(&mut doc) {
        let _ = save_doc(&conn, &doc);
    }
    state_payload(state.inner(), doc)
}

#[tauri::command]
pub fn cmd_desk_save(state: State<'_, Arc<AppState>>, doc: DeskDoc) -> Result<Value, String> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let doc = sanitize_doc(doc, &conn, crate::core::license::is_pro())?;
    save_doc(&conn, &doc)?;
    Ok(state_payload(state.inner(), doc))
}

#[tauri::command]
pub fn cmd_desk_scan(state: State<'_, Arc<AppState>>) -> Value {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    let _ = sync_desktop_items(&mut doc);
    let _ = save_doc(&conn, &doc);
    state_payload(state.inner(), doc)
}

#[tauri::command]
pub fn cmd_desk_rules_set(state: State<'_, Arc<AppState>>, rules: DeskRules) -> Result<Value, String> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    doc.rules = normalize_rules(rules);
    sync_desktop_items(&mut doc);
    save_doc(&conn, &doc)?;
    Ok(state_payload(state.inner(), doc))
}

/// Одноклик-сортировка: раскладывает иконки по группам в боксы.
#[tauri::command]
pub fn cmd_desk_auto_sort(state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    sync_desktop_items(&mut doc);
    let is_pro = crate::core::license::is_pro();
    let limit = if is_pro { 50usize } else { 3usize };
    let page = doc.active_page.clone();
    // Группы: для бесплатной версии (лимит 3 бокса) «Папки» объединяются с «Документами».
    let groups: Vec<(&str, &str)> = if is_pro {
        vec![("docs", "Документы"), ("images", "Изображения"), ("apps", "Приложения"), ("folders", "Папки")]
    } else {
        vec![("docs", "Документы и папки"), ("images", "Изображения"), ("apps", "Приложения")]
    };
    let mut group_box: Vec<(String, String)> = Vec::new();
    for (key, name) in &groups {
        let existing = doc
            .boxes
            .iter()
            .find(|b| b.page == page && b.name.eq_ignore_ascii_case(name))
            .map(|b| b.id.clone());
        if let Some(id) = existing {
            group_box.push((key.to_string(), id));
            continue;
        }
        if doc.boxes.len() < limit {
            let idx = doc.boxes.len() as i32;
            let bx = 30 + (idx % 3) * 340;
            let by = 40 + (idx / 3) * 360;
            let box_id = format!("b{}_{}", now_secs(), idx);
            doc.boxes.push(DeskBox {
                id: box_id.clone(),
                page: page.clone(),
                name: name.to_string(),
                x: bx,
                y: by,
                w: 320,
                h: 320,
                collapsed: false,
                auto_collapse: None,
                opacity: default_opacity(),
                color: default_box_color(),
                font: default_font(),
                font_size: default_font_size(),
                private: false,
                sort: default_sort(),
                tabs: Vec::new(),
                active_tab: String::new(),
            });
            group_box.push((key.to_string(), box_id));
        } else if let Some(last) = doc.boxes.last().map(|b| b.id.clone()) {
            group_box.push((key.to_string(), last));
        }
    }
    let rules = doc.rules.clone();
    for it in doc.items.iter_mut() {
        if it.portal || it.missing {
            continue;
        }
        let group = classify_group(&rules, it.kind == "dir", &it.ext);
        let target = if !is_pro && group == "folders" { "docs" } else { group };
        if let Some((_, bid)) = group_box.iter().find(|(k, _)| k == target) {
            it.box_id = bid.clone();
        }
    }
    let doc = sanitize_doc(doc, &conn, is_pro)?;
    save_doc(&conn, &doc)?;
    Ok(state_payload(state.inner(), doc))
}

// ===========================================================================
// Приватные боксы
// ===========================================================================

#[tauri::command]
pub fn cmd_desk_private_set(
    state: State<'_, Arc<AppState>>,
    box_id: String,
    password: Option<String>,
) -> Result<Value, String> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    if !doc.boxes.iter().any(|b| b.id == box_id) {
        return Err("Бокс не найден".into());
    }
    match password {
        Some(pw) if !pw.is_empty() => {
            if pw.chars().count() < 4 {
                return Err("Пароль должен быть не короче 4 символов".into());
            }
            let code = generate_recovery_code();
            let pw_hash = hash_secret(&pw);
            let rec_hash = hash_secret(&code);
            conn.execute(
                "INSERT INTO desk_private (box_id, pw_hash, recovery_hash) VALUES (?1, ?2, ?3) ON CONFLICT(box_id) DO UPDATE SET pw_hash = excluded.pw_hash, recovery_hash = excluded.recovery_hash",
                rusqlite::params![box_id, pw_hash, rec_hash],
            )
            .map_err(|e| format!("Не удалось сохранить пароль: {e}"))?;
            if let Some(b) = doc.boxes.iter_mut().find(|b| b.id == box_id) {
                b.private = true;
            }
            let doc = sanitize_doc(doc, &conn, crate::core::license::is_pro())?;
            save_doc(&conn, &doc)?;
            Ok(json!({ "ok": true, "recovery_code": code, "state": state_payload(state.inner(), doc) }))
        }
        _ => {
            let _ = conn.execute("DELETE FROM desk_private WHERE box_id = ?1", rusqlite::params![box_id]);
            if let Some(b) = doc.boxes.iter_mut().find(|b| b.id == box_id) {
                b.private = false;
            }
            let doc = sanitize_doc(doc, &conn, crate::core::license::is_pro())?;
            save_doc(&conn, &doc)?;
            Ok(json!({ "ok": true, "recovery_code": Value::Null, "state": state_payload(state.inner(), doc) }))
        }
    }
}

#[tauri::command]
pub fn cmd_desk_private_unlock(state: State<'_, Arc<AppState>>, box_id: String, password: String) -> bool {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let Ok(hash) = conn.query_row(
        "SELECT pw_hash FROM desk_private WHERE box_id = ?1",
        rusqlite::params![box_id],
        |r| r.get::<_, String>(0),
    ) else {
        return false;
    };
    verify_secret(&password, &hash)
}

#[tauri::command]
pub fn cmd_desk_private_recover(
    state: State<'_, Arc<AppState>>,
    box_id: String,
    code: String,
    new_password: String,
) -> bool {
    if new_password.chars().count() < 4 {
        return false;
    }
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let Ok(rec) = conn.query_row(
        "SELECT recovery_hash FROM desk_private WHERE box_id = ?1",
        rusqlite::params![box_id],
        |r| r.get::<_, String>(0),
    ) else {
        return false;
    };
    if !verify_secret(code.trim(), &rec) {
        return false;
    }
    let new_hash = hash_secret(&new_password);
    conn.execute(
        "UPDATE desk_private SET pw_hash = ?2 WHERE box_id = ?1",
        rusqlite::params![box_id, new_hash],
    )
    .is_ok()
}

// ===========================================================================
// Порталы папок и файловые операции
// ===========================================================================

#[derive(Serialize)]
pub struct PortalEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: i64,
    pub ext: String,
}

/// Живое содержимое папки-портала (без копирования файлов).
#[tauri::command]
pub fn cmd_desk_portal_list(path: String) -> Result<Vec<PortalEntry>, String> {
    let dir = std::path::Path::new(&path);
    if !dir.is_dir() {
        return Err("Папка портала не найдена".into());
    }
    let mut out: Vec<PortalEntry> = Vec::new();
    let rd = std::fs::read_dir(dir).map_err(|e| format!("Не удалось открыть папку: {e}"))?;
    for e in rd.flatten().take(800) {
        let name = e.file_name().to_string_lossy().to_string();
        if name == "." || name == ".." {
            continue;
        }
        let p = e.path();
        let meta = e.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let ext = if is_dir {
            String::new()
        } else {
            p.extension().map(|x| format!(".{}", x.to_string_lossy().to_lowercase())).unwrap_or_default()
        };
        out.push(PortalEntry { name, path: p.to_string_lossy().to_string(), is_dir, size, mtime, ext });
    }
    out.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

/// Добавляет папку как портал в бокс.
#[tauri::command]
pub fn cmd_desk_portal_add(state: State<'_, Arc<AppState>>, box_id: String, path: String) -> Result<Value, String> {
    let p = std::path::Path::new(&path);
    if !p.is_dir() {
        return Err("Указанная папка не найдена".into());
    }
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    if !doc.boxes.iter().any(|b| b.id == box_id) {
        return Err("Бокс не найден".into());
    }
    let clean_path = path.trim_end_matches(['\\', '/']).to_string();
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| clean_path.clone());
    let already = doc.items.iter().any(|i| {
        i.portal && i.path.eq_ignore_ascii_case(&clean_path) && i.box_id == box_id
    });
    if !already {
        doc.items.push(DeskItem {
            id: format!("p{}", fnv_hex(&clean_path.to_lowercase())),
            name,
            path: clean_path,
            kind: "portal".into(),
            box_id,
            x: 0,
            y: 0,
            usage: 0,
            last_used: 0,
            size: 0,
            mtime: 0,
            ext: String::new(),
            missing: false,
            portal: true,
            tab: String::new(),
        });
    }
    let doc = sanitize_doc(doc, &conn, crate::core::license::is_pro())?;
    save_doc(&conn, &doc)?;
    Ok(state_payload(state.inner(), doc))
}

#[cfg(windows)]
fn pick_file_dialog() -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; $d.Title='Выберите файл для бокса'; if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){[Console]::Out.Write($d.FileName)}";
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-STA", "-Command", script]).creation_flags(0x08000000);
    let out = cmd.output().map_err(|e| format!("Не удалось открыть диалог выбора: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        Err("Выбор отменён".into())
    } else {
        Ok(text)
    }
}

#[cfg(not(windows))]
fn pick_file_dialog() -> Result<String, String> {
    Err("Выбор файла поддерживается только в Windows".into())
}

fn add_file_blocking(state: &AppState, box_id: &str) -> Result<Value, String> {
    let path = pick_file_dialog()?;
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err("Файл не найден".into());
    }
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    if !doc.boxes.iter().any(|b| b.id == box_id) {
        return Err("Бокс не найден".into());
    }
    if let Some(it) = doc.items.iter_mut().find(|i| i.path.eq_ignore_ascii_case(&path)) {
        it.box_id = box_id.to_string();
    } else {
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.clone());
        let ext = p.extension().map(|x| format!(".{}", x.to_string_lossy().to_lowercase())).unwrap_or_default();
        let meta = std::fs::metadata(p).ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let kind = kind_for(&doc.rules, false, &ext).to_string();
        doc.items.push(DeskItem {
            id: item_id_for(&path),
            name,
            path: path.clone(),
            kind,
            box_id: box_id.to_string(),
            x: 0,
            y: 0,
            usage: 0,
            last_used: 0,
            size,
            mtime,
            ext,
            missing: false,
            portal: false,
            tab: String::new(),
        });
    }
    let doc = sanitize_doc(doc, &conn, crate::core::license::is_pro())?;
    save_doc(&conn, &doc)?;
    Ok(state_payload(state, doc))
}

#[tauri::command]
pub async fn cmd_desk_add_file(state: State<'_, Arc<AppState>>, box_id: String) -> Result<Value, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || add_file_blocking(&st, &box_id))
        .await
        .map_err(|e| format!("Ошибка выбора файла: {e}"))?
}

#[tauri::command]
pub fn cmd_desk_fs_rename(path: String, new_name: String) -> Result<String, String> {
    let name = new_name.trim();
    if name.is_empty()
        || name.chars().count() > 200
        || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        || name == "."
        || name == ".."
    {
        return Err("Недопустимое имя файла".into());
    }
    let src = std::path::Path::new(&path);
    if !src.exists() {
        return Err("Файл или папка не найдены".into());
    }
    let parent = src.parent().ok_or_else(|| "Не удалось определить папку".to_string())?;
    let dst = parent.join(name);
    if dst.exists() {
        return Err("Файл с таким именем уже существует".into());
    }
    std::fs::rename(src, &dst).map_err(|e| format!("Не удалось переименовать: {e}"))?;
    Ok(dst.to_string_lossy().to_string())
}

fn trash_path(path: &str) -> bool {
    #[cfg(windows)]
    unsafe {
        let mut wide: Vec<u16> = path.encode_utf16().collect();
        wide.push(0);
        wide.push(0);
        let mut op = win::ShFileOpStructW {
            hwnd: 0,
            w_func: 3, // FO_DELETE
            p_from: wide.as_ptr(),
            p_to: std::ptr::null(),
            f_flags: 0x40 | 0x10 | 0x4 | 0x400, // ALLOWUNDO | NOCONFIRMATION | SILENT | NOERRORUI
            f_any_operations_aborted: 0,
            h_name_mappings: 0,
            lpsz_progress_title: std::ptr::null(),
        };
        if win::SHFileOperationW(&mut op) == 0 && !std::path::Path::new(path).exists() {
            return true;
        }
    }
    let p = std::path::Path::new(path);
    if p.is_dir() {
        std::fs::remove_dir_all(p).is_ok()
    } else {
        std::fs::remove_file(p).is_ok()
    }
}

/// Удаляет файл/папку (в корзину) и убирает элемент из документа рабочего стола.
#[tauri::command]
pub fn cmd_desk_fs_delete(state: State<'_, Arc<AppState>>, path: String) -> Result<bool, String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err("Файл или папка уже не существуют".into());
    }
    if !trash_path(&path) {
        return Err("Не удалось удалить файл".into());
    }
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    let before = doc.items.len();
    doc.items.retain(|i| !i.path.eq_ignore_ascii_case(&path));
    if doc.items.len() != before {
        let _ = save_doc(&conn, &doc);
    }
    Ok(true)
}

/// Отмечает использование элемента (для сортировки по частоте использования).
#[tauri::command]
pub fn cmd_desk_touch(state: State<'_, Arc<AppState>>, path: String) -> bool {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    ensure_store(&conn);
    let mut doc = load_doc(&conn);
    let now = now_secs();
    let mut changed = false;
    for it in doc.items.iter_mut() {
        if !it.portal && it.path.eq_ignore_ascii_case(&path) {
            it.usage = it.usage.saturating_add(1);
            it.last_used = now;
            changed = true;
        }
    }
    if changed {
        let _ = save_doc(&conn, &doc);
    }
    changed
}

// ===========================================================================
// Окно рабочего стола: показ на заднем плане, фокус, сторож z-порядка
// ===========================================================================

fn desk_hwnd<R: Runtime>(app: &AppHandle<R>) -> Option<isize> {
    app.get_webview_window("desk").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize)
}

/// Переводит плавающее окно (питомец, панель заряда) на уровень рабочего стола
/// (не поверх обычных окон, но выше окна рабочего стола DeskPilot) или возвращает
/// его поверх всех окон.
pub fn apply_window_layer<R: Runtime>(app: &AppHandle<R>, label: &str, desktop_only: bool) {
    let Some(w) = app.get_webview_window(label) else { return };
    if desktop_only {
        let _ = w.set_always_on_top(false);
        #[cfg(windows)]
        if let Ok(h) = w.hwnd() {
            let h = h.0 as isize;
            let desk = desk_hwnd(app).filter(|d| unsafe { win::IsWindowVisible(*d) != 0 });
            unsafe {
                let ex = win::GetWindowLongPtrW(h, -20);
                // WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW: клик не активирует и не поднимает окно поверх других.
                win::SetWindowLongPtrW(h, -20, ex | 0x08000000 | 0x00000080);
                let after = match desk {
                    Some(d) => d,
                    None => 1, // HWND_BOTTOM
                };
                win::SetWindowPos(h, after, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
            }
        }
    } else {
        #[cfg(windows)]
        if let Ok(h) = w.hwnd() {
            let h = h.0 as isize;
            unsafe {
                let ex = win::GetWindowLongPtrW(h, -20);
                win::SetWindowLongPtrW(h, -20, ex & !0x08000000isize);
            }
        }
        let _ = w.set_always_on_top(true);
    }
}

/// Применяет настройки рабочего стола: показывает/скрывает окно и системные иконки.
pub fn apply<R: Runtime>(app: &AppHandle<R>, settings: &AppSettings) {
    let Some(w) = app.get_webview_window("desk") else { return };
    if !settings.desk_enabled {
        let _ = w.hide();
        set_native_icons_visible(true);
        return;
    }
    if let Ok(Some(m)) = w.primary_monitor() {
        let a = m.work_area();
        let _ = w.set_size(tauri::PhysicalSize::new(a.size.width, a.size.height));
        let _ = w.set_position(tauri::PhysicalPosition::new(a.position.x, a.position.y));
    }
    #[cfg(windows)]
    if let Some(h) = desk_hwnd(app) {
        unsafe {
            let ex = win::GetWindowLongPtrW(h, -20);
            win::SetWindowLongPtrW(h, -20, ex | 0x08000000 | 0x00000080);
            win::ShowWindow(h, 4); // SW_SHOWNOACTIVATE
            win::SetWindowPos(h, 1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010); // HWND_BOTTOM
        }
    }
    set_native_icons_visible(false);
    let _ = w.emit("desk-refresh", ());
}

/// Фоновый сторож: держит окно рабочего стола внизу z-порядка и следит за иконками Windows.
pub fn start_guard(app: AppHandle) {
    std::thread::spawn(move || {
        let mut tick: u32 = 0;
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            tick = tick.wrapping_add(1);
            let enabled = app
                .try_state::<Arc<AppState>>()
                .map(|s| s.settings.lock().unwrap_or_else(|e| e.into_inner()).desk_enabled)
                .unwrap_or(false);
            if !enabled || FOCUS_LOCK.load(Ordering::Relaxed) {
                // Когда рабочий стол выключен — не дёргаем систему лишний раз.
                if !enabled {
                    std::thread::sleep(Duration::from_millis(1500));
                }
                continue;
            }
            #[cfg(windows)]
            if let Some(h) = desk_hwnd(&app) {
                unsafe {
                    if win::IsWindowVisible(h) != 0 {
                        win::SetWindowPos(h, 1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
                    }
                }
            }
            if tick % 6 == 0 {
                set_native_icons_visible(false);
            }
        }
    });
}

/// Временно активирует окно рабочего стола (для ввода текста в диалогах) и возвращает вниз.
#[tauri::command]
pub fn cmd_desk_focus(app: AppHandle, active: bool) -> bool {
    FOCUS_LOCK.store(active, Ordering::Relaxed);
    #[cfg(windows)]
    if let Some(h) = desk_hwnd(&app) {
        unsafe {
            if active {
                let ex = win::GetWindowLongPtrW(h, -20);
                win::SetWindowLongPtrW(h, -20, ex & !0x08000000isize);
                win::SetWindowPos(h, 0, 0, 0, 0, 0, 0x0001 | 0x0002); // HWND_TOP
                win::ShowWindow(h, 5);
                win::SetForegroundWindow(h);
            } else {
                let ex = win::GetWindowLongPtrW(h, -20);
                win::SetWindowLongPtrW(h, -20, ex | 0x08000000isize);
                win::SetWindowPos(h, 1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010); // HWND_BOTTOM
            }
        }
        return true;
    }
    let _ = (&app, active);
    false
}

// ===========================================================================
// Автоцвет по обоям Windows
// ===========================================================================

/// Путь к текущему файлу обоев: сначала реестр, затем кэш темы Windows
/// (кэш актуален и для слайд-шоу; файл без расширения — формат по содержимому).
fn wallpaper_path() -> Option<std::path::PathBuf> {
    if let Ok(key) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Control Panel\\Desktop")
    {
        if let Ok(raw) = key.get_value::<String, _>("WallPaper") {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                let p = std::path::PathBuf::from(trimmed);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let appdata = std::env::var("APPDATA").ok()?;
    let dir = std::path::Path::new(&appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Themes");
    for name in [
        "TranscodedWallpaper",
        "TranscodedWallpaper.jpg",
        "TranscodedWallpaper.png",
        "TranscodedWallpaper.bmp",
    ] {
        let p = dir.join(name);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// Подбирает цвет-акцент по пикселям обоев: взвешенное среднее самых
/// насыщенных пикселей (серые и почти чёрные почти не влияют); если насыщенных
/// нет — обычный средний цвет.
pub fn dominant_tint(pixels: &[[u8; 3]]) -> String {
    if pixels.is_empty() {
        return default_box_color();
    }
    let mut wr: u64 = 0;
    let mut wg: u64 = 0;
    let mut wb: u64 = 0;
    let mut ws: u64 = 0;
    let mut sr: u64 = 0;
    let mut sg: u64 = 0;
    let mut sb: u64 = 0;
    for &[r, g, b] in pixels {
        sr += r as u64;
        sg += g as u64;
        sb += b as u64;
        let mx = r.max(g).max(b) as i32;
        let mn = r.min(g).min(b) as i32;
        let chroma = mx - mn;
        if chroma >= 24 {
            let w = (chroma * chroma) as u64;
            wr += r as u64 * w;
            wg += g as u64 * w;
            wb += b as u64 * w;
            ws += w;
        }
    }
    let (r, g, b) = if ws > 0 {
        ((wr / ws) as u8, (wg / ws) as u8, (wb / ws) as u8)
    } else {
        let n = pixels.len() as u64;
        ((sr / n) as u8, (sg / n) as u8, (sb / n) as u8)
    };
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Цвет-акцент по текущим обоям Windows — для «автоцвета» боксов и виджетов.
#[tauri::command]
pub fn cmd_desk_wallpaper_color() -> Option<String> {
    let path = wallpaper_path()?;
    let bytes = std::fs::read(&path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let small = img.thumbnail(48, 48).to_rgb8();
    let pixels: Vec<[u8; 3]> = small.pixels().map(|p| [p[0], p[1], p[2]]).collect();
    Some(dominant_tint(&pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_groups_and_normalizes_exts() {
        let rules = DeskRules::default();
        assert_eq!(classify_group(&rules, true, ""), "folders");
        assert_eq!(classify_group(&rules, false, ".pdf"), "docs");
        assert_eq!(classify_group(&rules, false, ".PNG"), "images");
        assert_eq!(classify_group(&rules, false, ".lnk"), "apps");
        assert_eq!(classify_group(&rules, false, ".xyz"), "docs");
        let n = normalize_exts(vec!["PDF".into(), " .pdf ".into(), ".jpg".into(), "".into(), "../x".into()]);
        assert_eq!(n, vec![".pdf".to_string(), ".jpg".to_string()]);
    }

    #[test]
    fn private_hash_roundtrip() {
        let h = hash_secret("пароль");
        assert!(verify_secret("пароль", &h));
        assert!(!verify_secret("другой", &h));
        let code = generate_recovery_code();
        assert!(code.starts_with("DP-") && code.len() == 22);
    }

    #[test]
    fn dominant_tint_prefers_saturated_pixels() {
        let mut px = vec![[40u8, 40, 40]; 80];
        px.extend(vec![[45u8, 212, 191]; 20]);
        assert_eq!(dominant_tint(&px), "#2dd4bf");
        let grey = vec![[100u8, 100, 100], [200, 200, 200]];
        assert_eq!(dominant_tint(&grey), "#969696");
        assert_eq!(dominant_tint(&[]), "#1e293b");
    }
}


