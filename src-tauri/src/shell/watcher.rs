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

/// Окно дебаунса: изменения копятся, пока не пройдёт пауза без новых событий.
const DEBOUNCE: Duration = Duration::from_secs(2);

/// Запускает наблюдение за корнями в фоне.
pub fn start(state: Arc<AppState>) {
    let roots = crate::search::files::scan_roots(&state);
    if roots.is_empty() {
        return;
    }

    let (tx, rx) = channel::<String>();

    for root in roots {
        let tx = tx.clone();
        std::thread::spawn(move || watch_root(&root, tx));
    }
    drop(tx);

    // Координатор: дебаунс и быстрая переиндексация.
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            let deadline = Instant::now() + DEBOUNCE;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                match rx.recv_timeout(left) {
                    Ok(_) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            let _ = crate::search::files::rebuild_index_quick(&state);
        }
    });
}

fn watch_root(root: &str, tx: Sender<String>) {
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
        if tx.send(root.to_string()).is_err() {
            break;
        }
    }

    unsafe {
        let _ = CloseHandle(handle);
    }
}
