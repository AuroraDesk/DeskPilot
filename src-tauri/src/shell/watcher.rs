//! Наблюдение за изменениями файлов через `ReadDirectoryChangesW`.
//!
//! Следит за разрешёнными корнями (теми же, что индексирует поиск) и после
//! изменений запускает фоновую быструю переиндексацию с дебаунсом.

use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadDirectoryChangesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

use crate::data::AppState;
use crate::rules::engine::RuleExecutor;

/// Окно дебаунса: изменения копятся, пока не пройдёт пауза без новых событий.
const DEBOUNCE: Duration = Duration::from_secs(2);

/// Запускает наблюдение за корнями в фоне.
pub fn start(state: Arc<AppState>, executor: Arc<RuleExecutor>) {
    let roots = crate::search::files::scan_roots(&state);
    if roots.is_empty() {
        return;
    }

    let (tx, rx) = channel::<Vec<String>>();

    for root in roots {
        let tx = tx.clone();
        std::thread::spawn(move || watch_root(&root, tx));
    }
    drop(tx);

    // Координатор: дебаунс, быстрая переиндексация и автоприменение правил.
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut changed: Vec<String> = first;
            let deadline = Instant::now() + DEBOUNCE;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                match rx.recv_timeout(left) {
                    Ok(mut more) => changed.append(&mut more),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            let _ = crate::search::files::rebuild_index_quick(&state);
            if changed.is_empty() {
                continue;
            }
            let watch_enabled = state
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .rules_watch_enabled;
            if watch_enabled && crate::core::license::is_pro() {
                let _ = crate::rules::run_rules_for_paths(&state, &executor, &changed, false);
            }
        }
    });
}

/// Разбирает буфер `ReadDirectoryChangesW` и возвращает полные пути файлов
/// для событий создания, изменения и переименования (новое имя).
fn parse_changes(root: &str, buffer: &[u8], bytes_returned: u32, out: &mut Vec<String>) {
    let total = (bytes_returned as usize).min(buffer.len());
    let mut off = 0usize;
    while off + 12 <= total {
        let next = u32::from_le_bytes([buffer[off], buffer[off + 1], buffer[off + 2], buffer[off + 3]]) as usize;
        let action = u32::from_le_bytes([buffer[off + 4], buffer[off + 5], buffer[off + 6], buffer[off + 7]]);
        let name_len = u32::from_le_bytes([buffer[off + 8], buffer[off + 9], buffer[off + 10], buffer[off + 11]]) as usize;
        let name_start = off + 12;
        let name_end = (name_start + name_len).min(total);
        if name_end > name_start + 1 {
            let units: Vec<u16> = buffer[name_start..name_end]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let name = String::from_utf16_lossy(&units);
            // 1 — файл создан, 3 — изменён, 5 — новое имя после переименования.
            if matches!(action, 1 | 3 | 5) && !name.trim().is_empty() {
                let full = format!(
                    "{}\\{}",
                    root.trim_end_matches(['\\', '/']),
                    name.trim_start_matches(['\\', '/']).replace('/', "\\")
                );
                out.push(full);
            }
        }
        if next == 0 {
            break;
        }
        off += next;
    }
}

fn watch_root(root: &str, tx: Sender<Vec<String>>) {
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    };
    let handle = match handle {
        Ok(h) => h,
        Err(_) => return,
    };

    let mut buffer = vec![0u8; 64 * 1024];
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_SIZE;

    loop {
        let mut bytes_returned: u32 = 0;
        let res = unsafe {
            ReadDirectoryChangesW(
                handle,
                buffer.as_mut_ptr() as *mut std::ffi::c_void,
                buffer.len() as u32,
                true,
                filter,
                Some(&mut bytes_returned as *mut u32),
                None,
                None,
            )
        };
        if res.is_err() {
            break;
        }
        let mut changed = Vec::new();
        parse_changes(root, &buffer, bytes_returned, &mut changed);
        if changed.is_empty() {
            continue;
        }
        if tx.send(changed).is_err() {
            break;
        }
    }

    unsafe {
        let _ = CloseHandle(handle);
    }
}
