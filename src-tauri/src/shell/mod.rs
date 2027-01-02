pub mod ai;
pub mod audio;
pub mod autostart;
pub mod battery;
pub mod cleanup;
pub mod clipboard;
pub mod commands;
pub mod cursors;
pub mod desk;
pub mod desk_shots;
pub mod desktop_sort;
pub mod fullscreen;
pub mod health;
pub mod hid_battery;
pub mod hotkey;
pub mod icons;
pub mod integration;
pub mod jumplist;
pub mod macros;
pub mod music;
pub mod net;
pub mod optimizer;
pub mod panel;
pub mod passwords;
pub mod pet;
pub mod power_sched;
pub mod radial;
pub mod process;
pub mod safe;
pub mod seclog;
pub mod security;
pub mod tray;
pub mod updater;
pub mod utilities;
pub mod voice;
pub mod voicefx;
pub mod watcher;
pub mod widgets;
pub mod workshop;

/// Скрывает окно консоли у внешнего консольного процесса (Windows: CREATE_NO_WINDOW).
/// Вызывается перед `.spawn()` / `.output()` / `.status()`.
pub fn hide_console(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}