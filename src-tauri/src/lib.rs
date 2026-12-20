mod core;
mod data;
mod rules;
mod search;
mod shell;

use std::sync::Arc;

use tauri::Manager;

use data::AppState;

/// Запускается из main.rs: собирает приложение Tauri с треем и инициализирует модули.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Повторный запуск: показать главное окно.
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let state = Arc::new(AppState::init(&app)?);
            let executor = Arc::new(rules::engine::RuleExecutor::new(state.clone()));
            app.manage(state);
            app.manage(executor);
            shell::tray::init_tray(app)?;
            let _ = shell::hotkey::register_default(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            core::config::cmd_settings,
            core::cmd_app_info,
            data::repos::cmd_roots,
            data::repos::cmd_get_settings,
            data::repos::cmd_save_settings,
            data::repos::cmd_recent,
            data::repos::cmd_activate,
            data::repos::cmd_open_containing_folder,
            rules::cmd_rules,
            rules::cmd_save_rule,
            rules::cmd_delete_rule,
            rules::cmd_set_rule_enabled,
            rules::cmd_run_rules,
            rules::cmd_journal,
            rules::cmd_undo,
            search::cmd_search,
            shell::integration::cmd_integration_get,
            shell::integration::cmd_integration_set,
            shell::integration::cmd_copy_path,
            shell::autostart::cmd_autostart_get,
            shell::autostart::cmd_autostart_set,
            cmd_hide_palette,
            cmd_hide_main,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, _event| {});
}

#[tauri::command]
fn cmd_hide_palette(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("palette") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn cmd_hide_main(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}