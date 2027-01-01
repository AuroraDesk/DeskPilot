//! Быстрые утилиты: цветовой пипет (пиксель под курсором) и заметки,
//! которые хранятся в `notes.json` рядом с остальными данными приложения.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

use crate::data::AppState;

#[derive(Serialize)]
pub struct PickedColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub hex: String,
    pub x: i32,
    pub y: i32,
}

#[cfg(windows)]
mod win {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetCursorPos(pt: *mut Point) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn GetDC(hwnd: *mut core::ffi::c_void) -> isize;
        fn ReleaseDC(hwnd: *mut core::ffi::c_void, dc: isize) -> i32;
        fn GetPixel(dc: isize, x: i32, y: i32) -> u32;
    }

    /// Возвращает (x, y, COLORREF 0x00BBGGRR) пикселя под курсором.
    pub fn pick_at_cursor() -> Option<(i32, i32, u32)> {
        unsafe {
            let mut pt = Point { x: 0, y: 0 };
            if GetCursorPos(&mut pt) == 0 {
                return None;
            }
            let dc = GetDC(std::ptr::null_mut());
            if dc == 0 {
                return None;
            }
            let px = GetPixel(dc, pt.x, pt.y);
            ReleaseDC(std::ptr::null_mut(), dc);
            if px == 0xFFFF_FFFF {
                return None;
            }
            Some((pt.x, pt.y, px))
        }
    }
}

/// Цвет пикселя под курсором в момент вызова.
#[tauri::command]
pub fn cmd_pick_pixel_color() -> Result<PickedColor, String> {
    #[cfg(windows)]
    {
        let (x, y, px) = win::pick_at_cursor().ok_or_else(|| "Не удалось определить цвет под курсором".to_string())?;
        let r = (px & 0xFF) as u8;
        let g = ((px >> 8) & 0xFF) as u8;
        let b = ((px >> 16) & 0xFF) as u8;
        Ok(PickedColor {
            r,
            g,
            b,
            hex: format!("#{r:02x}{g:02x}{b:02x}"),
            x,
            y,
        })
    }
    #[cfg(not(windows))]
    {
        Err("Пипет доступен только в Windows".into())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Note {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub updated_at: i64,
}

fn notes_path(state: &AppState) -> PathBuf {
    PathBuf::from(&state.paths.data_directory).join("notes.json")
}

/// Список заметок (не более 200; длинные тексты обрезаются до 200 000 символов).
#[tauri::command]
pub fn cmd_notes_load(state: State<'_, Arc<AppState>>) -> Vec<Note> {
    let Ok(text) = std::fs::read_to_string(notes_path(&state)) else {
        return Vec::new();
    };
    let mut notes: Vec<Note> = serde_json::from_str(&text).unwrap_or_default();
    notes.truncate(200);
    notes
}

/// Сохраняет весь список заметок.
#[tauri::command]
pub fn cmd_notes_save(state: State<'_, Arc<AppState>>, notes: Vec<Note>) -> bool {
    let mut list: Vec<Note> = notes.into_iter().take(200).collect();
    for n in list.iter_mut() {
        n.title = n.title.chars().take(200).collect();
        n.text = n.text.chars().take(200_000).collect();
        if n.id.trim().is_empty() {
            n.id = format!("n{}", n.updated_at);
        }
    }
    let Ok(json) = serde_json::to_string_pretty(&list) else {
        return false;
    };
    let path = notes_path(&state);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(path, json).is_ok()
}
