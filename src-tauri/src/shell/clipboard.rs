//! Расширенный менеджер буфера обмена: история (текст, ссылки, файлы, изображения),
//! закрепление, сниппеты, поиск, копирование обратно и вставка в активное окно.
//!
//! Прослушивание системного буфера — через скрытое окно с `AddClipboardFormatListener`
//! (WM_CLIPBOARDUPDATE). Всё хранится локально в SQLite.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::params;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::data::AppState;

/// Сколько миллисекунд игнорировать изменения буфера после нашей же записи.
const SELF_WRITE_IGNORE_MS: u64 = 600;

static IGNORE_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static LISTENER_STATE: OnceLock<Arc<AppState>> = OnceLock::new();
static LISTENER_NOTIFY: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Сообщает окнам, что история буфера обмена пополнилась (мгновенное обновление UI).
pub fn notify_updated() {
    if let Some(f) = LISTENER_NOTIFY.get() {
        f();
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// FNV-1a 64: быстрый хэш для дедупликации записей.
fn hash_str(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

#[derive(Clone, Serialize)]
pub struct ClipItemDto {
    pub id: i64,
    pub ts: String,
    pub kind: String,
    pub text: String,
    pub sub: String,
    pub files: Vec<String>,
    pub has_image: bool,
    pub pinned: bool,
}

fn row_to_dto(
    id: i64,
    ts: String,
    kind: String,
    text: String,
    sub: String,
    files: String,
    image_path: String,
    pinned: i64,
) -> ClipItemDto {
    let files_vec: Vec<String> = if files.is_empty() {
        vec![]
    } else {
        files.lines().map(String::from).collect()
    };
    ClipItemDto {
        id,
        ts,
        kind,
        text,
        sub,
        files: files_vec,
        has_image: !image_path.is_empty(),
        pinned: pinned != 0,
    }
}

/// Список истории (новые сверху, закреплённые — в начале). query — подстрока.
pub fn list_items(state: &AppState, query: Option<&str>, limit: usize) -> Vec<ClipItemDto> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(mut stmt) = conn.prepare(
        "SELECT id, ts, kind, text, sub, files, image_path, pinned FROM clipboard ORDER BY pinned DESC, id DESC LIMIT 2000",
    ) else {
        return vec![];
    };
    let q = query.unwrap_or("").trim().to_lowercase();
    let rows = stmt.query_map([], |r| {
        Ok(row_to_dto(
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
            r.get(6)?,
            r.get(7)?,
        ))
    });
    let Ok(rows) = rows else { return vec![] };
    let mut out: Vec<ClipItemDto> = Vec::new();
    for item in rows.flatten() {
        if !q.is_empty() {
            let hay = format!("{}\n{}", item.text, item.files.join("\n")).to_lowercase();
            if !hay.contains(&q) {
                continue;
            }
        }
        out.push(item);
        if out.len() >= limit {
            break;
        }
    }
    out
}

fn get_item(state: &AppState, id: i64) -> Option<ClipItemDto> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    conn.query_row(
        "SELECT id, ts, kind, text, sub, files, image_path, pinned FROM clipboard WHERE id = ?1",
        params![id],
        |r| {
            Ok(row_to_dto(
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        },
    )
    .ok()
}

fn image_path_of(state: &AppState, id: i64) -> Option<String> {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let p: String = conn
        .query_row("SELECT image_path FROM clipboard WHERE id = ?1", params![id], |r| r.get(0))
        .ok()?;
    if p.is_empty() { None } else { Some(p) }
}

/// Сохраняет запись в историю с дедупликацией и автоочисткой.
fn store_item(
    state: &AppState,
    kind: &str,
    text: &str,
    files: &[String],
    image_path: &str,
    sub: &str,
) {
    let hash = hash_str(&format!("{}|{}|{}", kind, text, files.join("|")));
    let want = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clip_limit;
    // В бесплатной версии история ограничена 100 записями; Pro (лицензия/триал) — до 2000.
    let limit = if crate::core::license::is_pro() {
        want.clamp(50, 2000)
    } else {
        want.clamp(50, 100)
    } as i64;

    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let last_hash: Option<String> = conn
        .query_row("SELECT hash FROM clipboard ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
        .ok();
    if last_hash.as_deref() == Some(hash.as_str()) {
        return;
    }
    let ts = crate::data::repos::now_iso();
    let _ = conn.execute(
        "INSERT INTO clipboard (ts, kind, text, sub, files, image_path, hash, pinned) VALUES (?1,?2,?3,?4,?5,?6,?7,0)",
        params![ts, kind, text, sub, files.join("\n"), image_path, hash],
    );
    let _ = conn.execute(
        "DELETE FROM clipboard WHERE pinned = 0 AND id NOT IN
            (SELECT id FROM clipboard WHERE pinned = 0 ORDER BY id DESC LIMIT ?1)",
        params![limit],
    );
    drop(conn);
    notify_updated();
}

// ===========================================================================
// Win32: буфер обмена, прослушивание, GDI-снимок, ввод
// ===========================================================================

#[cfg(windows)]
mod win {
    use super::*;

    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
        IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassExW,
        TranslateMessage, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSEXW,
    };
    use windows::core::{w, PCWSTR};

    const CF_UNICODETEXT: u32 = 13;
    const CF_HDROP: u32 = 15;
    const CF_DIB: u32 = 8;
    const WM_CLIPBOARDUPDATE: u32 = 0x031D;

    fn hglobal_from_handle(h: HANDLE) -> Option<HGLOBAL> {
        if h.0.is_null() { None } else { Some(HGLOBAL(h.0)) }
    }

    fn lock_bytes<F: FnOnce(*const u8, usize)>(h: HANDLE, f: F) {
        let Some(hg) = hglobal_from_handle(h) else { return };
        unsafe {
            let ptr = GlobalLock(hg) as *const u8;
            if ptr.is_null() {
                return;
            }
            let len = GlobalSize(hg);
            f(ptr, len);
            let _ = GlobalUnlock(hg);
        }
    }

    /// Разбор DROPFILES: список путей (UTF-16).
    fn parse_hdrop(data: &[u8]) -> Vec<String> {
        if data.len() < 20 {
            return vec![];
        }
        let offset = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let wide = i32::from_le_bytes([data[16], data[17], data[18], data[19]]) != 0;
        if offset >= data.len() {
            return vec![];
        }
        let mut out = Vec::new();
        if wide {
            let mut buf: Vec<u16> = Vec::new();
            let mut i = offset;
            while i + 1 < data.len() {
                let ch = u16::from_le_bytes([data[i], data[i + 1]]);
                i += 2;
                if ch == 0 {
                    if buf.is_empty() {
                        break;
                    }
                    out.push(String::from_utf16_lossy(&buf));
                    buf.clear();
                } else {
                    buf.push(ch);
                }
            }
        } else {
            let mut buf: Vec<u8> = Vec::new();
            let mut i = offset;
            while i < data.len() {
                let ch = data[i];
                i += 1;
                if ch == 0 {
                    if buf.is_empty() {
                        break;
                    }
                    out.push(String::from_utf8_lossy(&buf).to_string());
                    buf.clear();
                } else {
                    buf.push(ch);
                }
            }
        }
        out
    }

    /// DIB (CF_DIB) → байты BMP-файла. Возвращает (байты, ширина, высота).
    fn dib_to_bmp(dib: &[u8]) -> Option<(Vec<u8>, i32, i32)> {
        if dib.len() < 40 {
            return None;
        }
        let header_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]) as usize;
        if header_size < 40 || header_size > dib.len() {
            return None;
        }
        let width = i32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]);
        let height = i32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]);
        let bit_count = u16::from_le_bytes([dib[14], dib[15]]);
        let compression = u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]);
        let clr_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]) as usize;

        let mut extra = 0usize;
        if compression == 3 {
            // BI_BITFIELDS — маски после заголовка.
            extra += 12;
        }
        let palette_colors = if bit_count <= 8 {
            if clr_used > 0 { clr_used } else { 1usize << bit_count }
        } else {
            0
        };
        let off_bits = 14 + header_size + extra + palette_colors * 4;
        let file_size = 14 + dib.len();

        let mut out = Vec::with_capacity(file_size);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(file_size as u32).to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.extend_from_slice(&(off_bits as u32).to_le_bytes());
        out.extend_from_slice(dib);
        Some((out, width, height.abs()))
    }

    fn capture_clipboard(state: &AppState) {
        if now_ms() < IGNORE_UNTIL_MS.load(Ordering::Relaxed) {
            return;
        }
        unsafe {
            // Другая программа может держать буфер открытым — пробуем несколько раз,
            // чтобы не терять копии и не ждать таймера.
            let mut opened = false;
            for _ in 0..8 {
                if OpenClipboard(None).is_ok() {
                    opened = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(12));
            }
            if !opened {
                return;
            }
            let mut kind = "";
            let mut text = String::new();
            let mut files: Vec<String> = Vec::new();
            let mut bmp: Option<(Vec<u8>, i32, i32)> = None;

            // 1. Файлы.
            if IsClipboardFormatAvailable(CF_HDROP).is_ok() {
                if let Ok(h) = GetClipboardData(CF_HDROP) {
                    lock_bytes(h, |ptr, len| {
                        let slice = std::slice::from_raw_parts(ptr, len);
                        files = parse_hdrop(slice);
                    });
                }
            }

            if !files.is_empty() {
                kind = "files";
                text = files.join("\n");
            } else if IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok() {
                if let Ok(h) = GetClipboardData(CF_UNICODETEXT) {
                    lock_bytes(h, |ptr, len| {
                        let units = std::slice::from_raw_parts(ptr as *const u16, len / 2);
                        let n = units.iter().position(|&c| c == 0).unwrap_or(units.len());
                        text = String::from_utf16_lossy(&units[..n]);
                    });
                }
                if !text.trim().is_empty() {
                    let t = text.trim().to_lowercase();
                    kind = if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("www.") {
                        "link"
                    } else {
                        "text"
                    };
                } else {
                    text.clear();
                }
            } else if IsClipboardFormatAvailable(CF_DIB).is_ok() {
                if let Ok(h) = GetClipboardData(CF_DIB) {
                    lock_bytes(h, |ptr, len| {
                        if len <= 8 * 1024 * 1024 {
                            let slice = std::slice::from_raw_parts(ptr, len);
                            bmp = dib_to_bmp(slice);
                        }
                    });
                }
                if bmp.is_some() {
                    kind = "image";
                }
            }

            let _ = CloseClipboard();

            if kind.is_empty() {
                return;
            }

            match kind {
                "image" => {
                    let Some((bytes, w, h)) = bmp else { return };
                    let dir = std::path::Path::new(&state.paths.data_directory).join("clip");
                    let _ = std::fs::create_dir_all(&dir);
                    let hash = hash_str(&format!("img|{}|{}|{}", w, h, bytes.len()));
                    let path = dir.join(format!("clip_{}.bmp", &hash[..12]));
                    if !path.exists() {
                        let _ = std::fs::write(&path, &bytes);
                    }
                    store_item(state, "image", &format!("Изображение {}×{}", w, h), &[], &path.to_string_lossy(), &format!("{}×{}", w, h));
                }
                "files" => {
                    let sub = format!("{} файл(ов)", files.len());
                    store_item(state, "files", &text, &files, "", &sub);
                }
                "link" => {
                    let sub = "Ссылка".to_string();
                    store_item(state, "link", &text, &[], "", &sub);
                }
                _ => {
                    let chars = text.chars().count();
                    let sub = format!("{} симв.", chars);
                    store_item(state, "text", &text, &[], "", &sub);
                }
            }
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_CLIPBOARDUPDATE {
            if let Some(st) = LISTENER_STATE.get() {
                capture_clipboard(st);
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run_listener() {
        unsafe {
            let class_name = w!("DeskPilotClipboardListener");
            let hinstance = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: Default::default(),
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance.into(),
                hIcon: Default::default(),
                hCursor: Default::default(),
                hbrBackground: Default::default(),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: class_name,
                hIconSm: Default::default(),
            };
            let _ = RegisterClassExW(&wc);
            let Ok(hwnd) = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
                class_name,
                WINDOW_STYLE(0),
                0, 0, 0, 0,
                Some(HWND_MESSAGE),
                None,
                Some(hinstance.into()),
                None,
            ) else {
                return;
            };
            if AddClipboardFormatListener(hwnd).is_err() {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    /// Записывает текст в системный буфер (с подавлением эхо-захвата).
    pub fn set_text(s: &str) {
        IGNORE_UNTIL_MS.store(now_ms() + SELF_WRITE_IGNORE_MS, Ordering::Relaxed);
        unsafe {
            if OpenClipboard(None).is_err() {
                return;
            }
            let _ = EmptyClipboard();
            let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = wide.len() * 2;
            if let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
                let ptr = GlobalLock(hg) as *mut u16;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                    let _ = GlobalUnlock(hg);
                    let _ = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hg.0)));
                }
            }
            let _ = CloseClipboard();
        }
    }

    /// Записывает список файлов (CF_HDROP) в системный буфер.
    pub fn set_files(paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        IGNORE_UNTIL_MS.store(now_ms() + SELF_WRITE_IGNORE_MS, Ordering::Relaxed);
        unsafe {
            if OpenClipboard(None).is_err() {
                return;
            }
            let _ = EmptyClipboard();
            let mut data: Vec<u8> = vec![0u8; 20];
            data[0..4].copy_from_slice(&20u32.to_le_bytes()); // pFiles
            data[16..20].copy_from_slice(&1i32.to_le_bytes()); // fWide = TRUE
            for p in paths {
                for u in p.encode_utf16().chain(std::iter::once(0)) {
                    data.extend_from_slice(&u.to_le_bytes());
                }
            }
            data.extend_from_slice(&0u16.to_le_bytes());
            if let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE, data.len()) {
                let ptr = GlobalLock(hg) as *mut u8;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
                    let _ = GlobalUnlock(hg);
                    let _ = SetClipboardData(CF_HDROP, Some(HANDLE(hg.0)));
                }
            }
            let _ = CloseClipboard();
        }
    }

    /// Записывает изображение (BMP-файл) обратно в буфер как CF_DIB.
    pub fn set_image_file(path: &str) -> bool {
        let Ok(bytes) = std::fs::read(path) else { return false };
        if bytes.len() < 14 + 40 || &bytes[0..2] != b"BM" {
            return false;
        }
        let dib = &bytes[14..];
        IGNORE_UNTIL_MS.store(now_ms() + SELF_WRITE_IGNORE_MS, Ordering::Relaxed);
        unsafe {
            if OpenClipboard(None).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let mut ok = false;
            if let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE, dib.len()) {
                let ptr = GlobalLock(hg) as *mut u8;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr, dib.len());
                    let _ = GlobalUnlock(hg);
                    if SetClipboardData(CF_DIB, Some(HANDLE(hg.0))).is_ok() {
                        ok = true;
                    }
                }
            }
            let _ = CloseClipboard();
            ok
        }
    }

    /// Отправляет Ctrl+V в активное окно.
    pub fn send_ctrl_v() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS};
        const VK_CONTROL: u8 = 0x11;
        const VK_V: u8 = 0x56;
        const KEYUP: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(0x0002);
        unsafe {
            keybd_event(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(VK_V, 0, KEYBD_EVENT_FLAGS(0), 0);
            std::thread::sleep(Duration::from_millis(30));
            keybd_event(VK_V, 0, KEYUP, 0);
            keybd_event(VK_CONTROL, 0, KEYUP, 0);
        }
    }

    /// Переключает «поверх всех окон» для активного (не нашего) окна.
    pub fn toggle_foreground_topmost() -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST,
            HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, WS_EX_TOPMOST,
        };
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return false;
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let is_topmost = (ex as u32 & WS_EX_TOPMOST.0) != 0;
            let insert = if is_topmost { HWND_NOTOPMOST } else { HWND_TOPMOST };
            let _ = SetWindowPos(hwnd, Some(insert), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            !is_topmost
        }
    }

    /// Снимок экрана (GDI BitBlt) в BMP-файл. Возвращает путь к файлу.
    pub fn screenshot(path: &std::path::Path) -> Result<(), String> {
        use windows::Win32::Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
            GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS,
            SRCCOPY,
        };
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        unsafe {
            let w = GetSystemMetrics(SM_CXSCREEN);
            let h = GetSystemMetrics(SM_CYSCREEN);
            if w <= 0 || h <= 0 {
                return Err("Не удалось получить размер экрана".into());
            }
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let old = SelectObject(mem_dc, bmp.into());
            let _ = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), 0, 0, SRCCOPY);

            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: 0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels: Vec<u8> = vec![0u8; (w as usize) * (h as usize) * 4];
            let lines = GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bi,
                DIB_RGB_COLORS,
            );
            SelectObject(mem_dc, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
            if lines == 0 {
                return Err("Не удалось получить пиксели экрана".into());
            }

            let file_size = 54 + pixels.len();
            let mut out = Vec::with_capacity(file_size);
            out.extend_from_slice(b"BM");
            out.extend_from_slice(&(file_size as u32).to_le_bytes());
            out.extend_from_slice(&[0u8; 4]);
            out.extend_from_slice(&54u32.to_le_bytes());
            out.extend_from_slice(&bi.bmiHeader.biSize.to_le_bytes());
            out.extend_from_slice(&w.to_le_bytes());
            out.extend_from_slice(&(-h).to_le_bytes());
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&32u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
            out.extend_from_slice(&2835i32.to_le_bytes());
            out.extend_from_slice(&2835i32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&pixels);

            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(path, out).map_err(|e| e.to_string())
        }
    }

    /// Акцентный цвет Windows из реестра (DWM\AccentColor, 0xAABBGGRR).
    pub fn windows_accent() -> Option<String> {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey(r"Software\Microsoft\Windows\DWM").ok()?;
        let v: u32 = key.get_value("AccentColor").ok()?;
        let r = v & 0xFF;
        let g = (v >> 8) & 0xFF;
        let b = (v >> 16) & 0xFF;
        Some(format!("#{:02x}{:02x}{:02x}", r, g, b))
    }
}

// ===========================================================================
// Запуск прослушивания и публичные helper'ы
// ===========================================================================

/// Запускает фоновый поток-слушатель буфера обмена.
pub fn start<R: Runtime>(app: &AppHandle<R>, state: Arc<AppState>) {
    let _ = LISTENER_STATE.set(state);
    let handle = app.clone();
    let _ = LISTENER_NOTIFY.set(Box::new(move || {
        use tauri::Emitter;
        let _ = handle.emit("clip-updated", ());
    }));
    #[cfg(windows)]
    std::thread::spawn(|| {
        win::run_listener();
    });
}

/// Копирует текст в системный буфер.
pub fn copy_text(s: &str) {
    #[cfg(windows)]
    win::set_text(s);
    #[cfg(not(windows))]
    let _ = s;
}

/// Отправляет Ctrl+V в активное окно (быстрая вставка пароля).
pub fn send_paste() {
    #[cfg(windows)]
    win::send_ctrl_v();
}

#[cfg(windows)]
pub fn win_shim_screenshot(path: &std::path::Path) -> Result<(), String> {
    win::screenshot(path)
}

#[cfg(windows)]
pub fn win_shim_toggle_topmost() -> bool {
    win::toggle_foreground_topmost()
}

#[cfg(windows)]
pub fn win_shim_windows_accent() -> Option<String> {
    win::windows_accent()
}

// ===========================================================================
// Tauri-команды
// ===========================================================================

#[tauri::command]
pub fn cmd_clip_list(state: State<'_, Arc<AppState>>, query: Option<String>) -> Vec<ClipItemDto> {
    list_items(state.inner(), query.as_deref(), 300)
}

#[tauri::command]
pub fn cmd_clip_delete(state: State<'_, Arc<AppState>>, id: i64) -> bool {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    conn.execute("DELETE FROM clipboard WHERE id = ?1", params![id]).is_ok()
}

#[tauri::command]
pub fn cmd_clip_clear(state: State<'_, Arc<AppState>>, keep_pinned: Option<bool>) -> usize {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let keep = keep_pinned.unwrap_or(true);
    let sql = if keep {
        "DELETE FROM clipboard WHERE pinned = 0"
    } else {
        "DELETE FROM clipboard"
    };
    conn.execute(sql, []).unwrap_or(0)
}

#[tauri::command]
pub fn cmd_clip_pin(state: State<'_, Arc<AppState>>, id: i64, pinned: bool) -> bool {
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    conn.execute(
        "UPDATE clipboard SET pinned = ?1 WHERE id = ?2",
        params![if pinned { 1 } else { 0 }, id],
    )
    .is_ok()
}

#[tauri::command]
pub fn cmd_clip_add_snippet(state: State<'_, Arc<AppState>>, text: String) -> i64 {
    let t = text.trim();
    if t.is_empty() {
        return 0;
    }
    let chars = t.chars().count();
    store_item(state.inner(), "text", t, &[], "", &format!("Сниппет · {} симв.", chars));
    // Сразу закрепляем новую запись, чтобы сниппет не удалился автоочисткой.
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    let id: i64 = conn
        .query_row("SELECT id FROM clipboard ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
        .unwrap_or(0);
    if id > 0 {
        let _ = conn.execute("UPDATE clipboard SET pinned = 1 WHERE id = ?1", params![id]);
    }
    id
}

#[tauri::command]
pub fn cmd_clip_image_data(state: State<'_, Arc<AppState>>, id: i64) -> Option<String> {
    let path = image_path_of(state.inner(), id)?;
    let bytes = std::fs::read(path).ok()?;
    Some(format!("data:image/bmp;base64,{}", base64_encode(&bytes)))
}

/// OCR картинки из записи буфера: распознаёт текст, кладёт его в историю и буфер обмена.
#[tauri::command]
pub fn cmd_clip_ocr(state: State<'_, Arc<AppState>>, id: i64) -> Result<String, String> {
    let path = image_path_of(state.inner(), id).ok_or_else(|| "Изображение не найдено".to_string())?;
    let text = crate::shell::commands::ocr_image(std::path::Path::new(&path))?;
    let trimmed = text.trim().to_string();
    if !trimmed.is_empty() {
        let chars = trimmed.chars().count();
        store_item(
            state.inner(),
            "text",
            &trimmed,
            &[],
            "",
            &format!("OCR · {chars} симв."),
        );
        copy_text(&trimmed);
    }
    Ok(text)
}

/// Копирует запись обратно в буфер; `paste=true` — вставляет в активное окно (Ctrl+V).
#[tauri::command]
pub fn cmd_clip_copy(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: i64,
    paste: Option<bool>,
) -> bool {
    let Some(item) = get_item(state.inner(), id) else {
        return false;
    };
    let ok = match item.kind.as_str() {
        "files" => {
            #[cfg(windows)]
            {
                win::set_files(&item.files);
                true
            }
            #[cfg(not(windows))]
            {
                let _ = &item.files;
                false
            }
        }
        "image" => {
            #[cfg(windows)]
            {
                image_path_of(state.inner(), id)
                    .map(|p| win::set_image_file(&p))
                    .unwrap_or(false)
            }
            #[cfg(not(windows))]
            {
                false
            }
        }
        _ => {
            copy_text(&item.text);
            true
        }
    };
    if paste.unwrap_or(false) {
        // Прячем окна, возвращая фокус предыдущему приложению, и шлём Ctrl+V.
        if let Some(w) = app.get_webview_window("palette") {
            let _ = w.hide();
        }
        if let Some(w) = app.get_webview_window("minipanel") {
            let _ = w.hide();
        }
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(200));
            #[cfg(windows)]
            win::send_ctrl_v();
        });
    }
    ok
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}
