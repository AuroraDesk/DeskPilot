pub mod core;
mod data;
mod rules;
mod search;
mod shell;

pub mod cli;

use std::sync::Arc;

use tauri::Manager;
use tauri::State;

use data::AppState;

/// Пишет падения в `%LOCALAPPDATA%\DeskPilot\app.log` (локально, никуда не отправляется).
fn install_panic_logger() {
    let path = std::env::var("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("DeskPilot").join("app.log"))
        .unwrap_or_else(|_| std::path::PathBuf::from("app.log"));
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let location = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_default();
            let _ = writeln!(f, "[{ts}] PANIC {location}: {info}");
        }
    }));
}

/// Запускается из main.rs: собирает приложение Tauri с треем и инициализирует модули.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[cfg(windows)]
fn enable_dpi_awareness() {
    #[link(name = "user32")]
    extern "system" {
        fn SetProcessDpiAwarenessContext(value: isize) -> i32;
    }
    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
    unsafe { let _ = SetProcessDpiAwarenessContext(-4); }
}
#[cfg(not(windows))]
fn enable_dpi_awareness() {}

pub fn run() {
    enable_dpi_awareness();
    install_panic_logger();
    // Состояние регистрируем ДО создания окон: webview стартует сразу при
    // создании окна и вызывает команды (в т.ч. cmd_get_settings), поэтому
    // manage() в setup() опаздывал («state not managed» → пустые разделы).
    let state = match AppState::init_paths() {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("DeskPilot: ошибка инициализации состояния: {e}");
            return;
        }
    };
    let executor = Arc::new(rules::engine::RuleExecutor::new(state.clone()));

    let app = tauri::Builder::default()
        .manage(state)
        .manage(executor)
        .manage(shell::passwords::PmState::default())
        .manage(Arc::new(shell::safe::SafeState::default()))
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // Повторный запуск: --url → палитра поиска, иначе — главное окно.
            if args.iter().any(|a| a == "--url") {
                shell::hotkey::show_palette(app);
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .on_window_event(|window, event| match event {
            // Мини-панель скрывается при потере фокуса (клик вне панели).
            tauri::WindowEvent::Focused(false) if window.label() == shell::panel::PANEL_WINDOW => {
                shell::panel::on_focus_lost(window.app_handle());
            }
            // Радиальное меню вокруг питомца и быстрые инструменты закрываются при уходе фокуса (клик мимо).
            tauri::WindowEvent::Focused(false) if window.label() == "radial" => {
                shell::radial::close_radial(window.app_handle());
            }
            tauri::WindowEvent::Focused(false) if window.label() == "quicktools" => {
                shell::radial::close_quick_tools(window.app_handle());
            }
            // Главное окно без рамки: на Windows 10 скругление регионом окна
            // нужно обновлять при изменении размера / разворачивании.
            tauri::WindowEvent::Resized(_) if window.label() == "main" => {
                if let Some(w) = window.app_handle().get_webview_window("main") {
                    let radius = if w.is_maximized().unwrap_or(false) {
                        0.0
                    } else {
                        shell::panel::MAIN_RADIUS
                    };
                    shell::panel::apply_window_rounding(&w, radius);
                }
            }
            // Окна не закрываются насовсем: главное прячется в трей,
            // панели — просто скрываются, чтобы трей и хоткеи продолжали работать.
            tauri::WindowEvent::CloseRequested { api, .. }
                if matches!(window.label(), "main" | "minipanel" | "palette" | "pet" | "batterybar" | "radial" | "quicktools" | "voice" | "voicefx") =>
            {
                api.prevent_close();
                if window.label() == "main" {
                    shell::safe::lock_from_app(window.app_handle());
                }
                if window.label() == "voicefx" {
                    shell::voicefx::stop_live();
                }
                let _ = window.hide();
            }
            _ => {}
        })
        .setup(|app| {
            // Фоновая индексация файлов (профиль + общие папки) + toast по завершении.
  let idx_state = app.state::<Arc<AppState>>().inner().clone();
  let handle = app.handle().clone();
  let idx_handle = handle.clone();
  shell::macros::set_app_handle(handle.clone());
  std::thread::spawn(move || {
                // Даём интерфейсу и окнам спокойно подняться, затем индексируем в фоне.
                std::thread::sleep(std::time::Duration::from_secs(4));
                let n = search::files::rebuild_index(&idx_state);
                show_toast(&idx_handle, "DeskPilot", &format!("Индекс обновлён: {n} файлов"));
            });

            // Наблюдение за изменениями ФС (ReadDirectoryChangesW) → быстрая переиндексация
            // и (по настройке) автоприменение правил к новым файлам.
            let watch_exec = app.state::<Arc<rules::engine::RuleExecutor>>().inner().clone();
            shell::watcher::start(app.state::<Arc<AppState>>().inner().clone(), watch_exec);

            // Наблюдение за «Загрузками»: предложение проверить новый файл на VirusTotal.
            shell::security::start_download_watcher(app.handle().clone());

            // Сейф: автоблокировка по бездействию, блокировке экрана и после сна.
            shell::safe::start_guard(app.handle().clone());

            // Плановое обслуживание ПК.
            shell::optimizer::start_maintenance_scheduler(app.handle().clone());

            // Планировщик сна, блокировки экрана и выключения компьютера.
            shell::power_sched::start_scheduler(handle.clone());

            // Сторож окна рабочего стола DeskPilot (нижний z-порядок, скрытие иконок Windows).
            shell::desk::start_guard(app.handle().clone());

            shell::tray::init_tray(app)?;
            {
                let hk_settings = app
                    .state::<Arc<AppState>>()
                    .inner()
                    .settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                shell::hotkey::apply_all(app.handle(), &hk_settings);
            }

            // Менеджер буфера обмена: фоновое прослушивание системного буфера.
            shell::clipboard::start(app.handle(), app.state::<Arc<AppState>>().inner().clone());

            // Макросы: глобальный перехват мыши/клавиатуры для записи.
            shell::macros::start_hooks();

            // Плановые задачи: правила по интервалу и резервные копии БД.
            let sched_state = app.state::<Arc<AppState>>().inner().clone();
            let sched_exec = app.state::<Arc<rules::engine::RuleExecutor>>().inner().clone();
            let sched_handle = app.handle().clone();
            std::thread::spawn(move || {
                let start = std::time::Instant::now();
                let mut last_rules = start;
                let mut last_backup = start;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    let (rule_h, bak_d, data_dir) = {
                        let s = sched_state.settings.lock().unwrap_or_else(|e| e.into_inner());
                        (s.rule_interval_hours as u64, s.backup_interval_days as u64, sched_state.paths.data_directory.clone())
                    };
                    if rule_h > 0 && last_rules.elapsed().as_secs() >= rule_h * 3600 {
                        last_rules = std::time::Instant::now();
                        // Автозапуск правил по расписанию — Pro-функция (триал или лицензия).
                        if core::license::is_pro() {
                            let res = rules::run_rules(&sched_state, &sched_exec, false);
                            if res.executable > 0 {
                                show_toast(&sched_handle, "DeskPilot", &format!("Правила: {}", res.message));
                            }
                        }
                    }
                    if bak_d > 0 && last_backup.elapsed().as_secs() >= bak_d * 86400 {
                        last_backup = std::time::Instant::now();
                        let src = std::path::Path::new(&data_dir).join("deskpilot.db");
                        let dir = std::path::Path::new(&data_dir).join("backups");
                        let _ = std::fs::create_dir_all(&dir);
                        let stamp = data::repos::now_iso().replace(['-', ':', 'T', 'Z'], "");
                        let dst = dir.join(format!("deskpilot-{}.db", &stamp[..stamp.len().min(14)]));
                        let _ = std::fs::copy(&src, &dst);
                    }
                }
            });

            // Питание: уведомление при переходе на батарею/сеть.
            #[cfg(windows)]
            {
                let pwr_handle = app.handle().clone();
                std::thread::spawn(move || {
                    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
                    let mut last_ac: i32 = -1;
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(20));
                        let mut st = SYSTEM_POWER_STATUS::default();
                        if unsafe { GetSystemPowerStatus(&mut st) }.is_ok() {
                            let ac = st.ACLineStatus as i32;
                            if last_ac != -1 && ac != last_ac && (ac == 0 || ac == 1) {
                                show_toast(
                                    &pwr_handle,
                                    "DeskPilot",
                                    if ac == 1 { "Питание: от сети" } else { "Питание: от батареи" },
                                );
                            }
                            last_ac = ac;
                        }
                    }
                });
            }

            // Главное окно без стандартной рамки: скруглённые углы (Win10 — регион, Win11 — DWM).
            if let Some(main) = app.get_webview_window("main") {
                shell::panel::apply_main_chrome(&main);
            }
            // Окно быстрой палитры — тоже скруглённое, без рамки DWM.
            if let Some(palette) = app.get_webview_window("palette") {
                shell::panel::apply_round_window(&palette, shell::panel::PANEL_RADIUS);
            }
            // Окно предложения проверить скачанный файл (поверх всех окон).
            if let Some(dl) = app.get_webview_window("downloadcheck") {
                shell::panel::apply_round_window(&dl, shell::panel::PANEL_RADIUS);
                let _ = dl.set_always_on_top(true);
            }

            // Сохранённые настройки оформления: размер мини-панели и фон окна.
            let saved = app
                .state::<Arc<AppState>>()
                .inner()
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            shell::panel::apply_panel_size(app.handle(), &saved);
            shell::battery::apply_bar(app.handle(), &saved);
            shell::pet::apply(app.handle(), &saved);
            shell::pet::start_hit_test_watcher(app.handle().clone());
            shell::radial::start_follow_watcher(app.handle().clone());
            shell::desk::apply(app.handle(), &saved);
            shell::battery::start(app.handle().clone());
            shell::fullscreen::start(app.handle().clone());
            if let Some(main) = app.get_webview_window("main") {
                if saved.backdrop != "off" {
                    let _ = shell::panel::set_backdrop(&main, &saved.backdrop);
                }
            }

            // Jump List (панель задач) + явный AppUserModelID процесса.
            shell::jumplist::set_app_user_model_id();
            let _ = shell::jumplist::setup();

            // Запуск с --url (например, из Jump List) — сразу показать палитру.
            if std::env::args().any(|a| a == "--url") {
                shell::hotkey::show_palette(app.handle());
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            core::config::cmd_settings,
            core::license::cmd_license_status,
            core::license::cmd_license_activate,
            core::license::cmd_license_deactivate,
            core::cmd_app_info,
            core::diag::cmd_diagnostics_info,
            core::diag::cmd_diagnostics_export,
            core::diag::cmd_changelog,
            data::repos::cmd_roots,
            data::repos::cmd_get_settings,
            data::repos::cmd_save_settings,
            data::repos::cmd_reset_settings,
            cmd_apply_zoom,
            data::repos::cmd_recent,
            data::repos::cmd_activate,
            data::repos::cmd_open_containing_folder,
            data::repos::cmd_export_settings,
            data::repos::cmd_import_settings,
            shell::clipboard::cmd_clip_list,
            shell::clipboard::cmd_clip_set_meta,
            shell::clipboard::cmd_clip_meta,
            shell::clipboard::cmd_clip_dedup,
            shell::clipboard::cmd_clip_delete_old_images,
            shell::clipboard::cmd_clip_delete,
            shell::clipboard::cmd_clip_clear,
            shell::clipboard::cmd_clip_pin,
            shell::clipboard::cmd_clip_add_snippet,
            shell::clipboard::cmd_clip_image_data,
            shell::clipboard::cmd_clip_thumb_data,
            shell::clipboard::cmd_clip_copy,
            shell::clipboard::cmd_clip_ocr,
            shell::macros::cmd_macro_list,
            shell::macros::cmd_macro_status,
            shell::macros::cmd_macro_record_start,
            shell::macros::cmd_macro_record_stop,
            shell::macros::cmd_macro_record_cancel,
            shell::macros::cmd_macro_play,
            shell::macros::cmd_macro_stop,
            shell::macros::cmd_macro_get,
            shell::macros::cmd_macro_rename,
            shell::macros::cmd_macro_delete,
            shell::macros::cmd_macro_pause,
            shell::macros::cmd_macro_resume,
            shell::macros::cmd_macro_update,
            shell::macros::cmd_macro_duplicate,
            shell::macros::cmd_macro_merge,
            shell::macros::cmd_macro_toggle_favorite,
            shell::macros::cmd_macro_export_json,
            shell::macros::cmd_macro_import_json,
            shell::macros::cmd_macro_runs,
            shell::macros::cmd_macro_open_folder,
            shell::macros::cmd_macro_screenshot_region,
            shell::macros::cmd_macro_cleanup,
            cmd_set_win_v,
            shell::hotkey::cmd_hotkeys_apply,
            shell::desktop_sort::cmd_desktop_sort_preview,
            shell::desktop_sort::cmd_desktop_sort_apply,
            shell::desktop_sort::cmd_desktop_sort_undo,
            shell::security::cmd_security_check_file,
            shell::security::cmd_security_pending_download,
            shell::security::cmd_security_dismiss_download,
            shell::security::cmd_security_quarantine_file,
            shell::security::cmd_security_quarantine_list,
            shell::security::cmd_security_quarantine_restore,
            shell::security::cmd_security_quarantine_delete,
            shell::seclog::cmd_seclog_list,
            shell::seclog::cmd_seclog_clear,
            shell::safe::cmd_safe_status,
            shell::safe::cmd_safe_create,
            shell::safe::cmd_safe_unlock,
            shell::safe::cmd_safe_recover,
            shell::safe::cmd_safe_lock,
            shell::safe::cmd_safe_list,
            shell::safe::cmd_safe_add,
            shell::safe::cmd_safe_extract,
            shell::safe::cmd_safe_delete,
            shell::safe::cmd_safe_set_auto_lock,
            shell::safe::cmd_safe_pin_set,
            shell::safe::cmd_safe_verify_pin,
            shell::safe::cmd_safe_set_hidden,
            shell::safe::cmd_safe_pick_file,
            shell::safe::cmd_safe_pick_folder,
            shell::optimizer::cmd_opt_startup_list,
            shell::optimizer::cmd_opt_startup_set,
            shell::optimizer::cmd_opt_startup_pick,
            shell::optimizer::cmd_opt_startup_add,
            shell::optimizer::cmd_opt_cleanup_scan,
            shell::optimizer::cmd_opt_cleanup_apply,
            shell::optimizer::cmd_opt_disk_scan,
            shell::optimizer::cmd_opt_drives,
            shell::optimizer::cmd_opt_duplicates_scan,
            shell::optimizer::cmd_opt_duplicates_delete,
            shell::optimizer::cmd_opt_processes,
            shell::optimizer::cmd_opt_process_kill,
            shell::optimizer::cmd_opt_autostart_analysis,
            shell::optimizer::cmd_opt_disk_health,
            shell::optimizer::cmd_opt_boot_report,
            shell::optimizer::cmd_opt_power_info,
            shell::optimizer::cmd_opt_power_set,
            shell::optimizer::cmd_opt_visual_set,
            shell::optimizer::cmd_opt_programs_list,
            shell::optimizer::cmd_opt_program_uninstall,
            shell::optimizer::cmd_opt_program_leftovers,
            shell::optimizer::cmd_opt_maintenance_info,
            shell::optimizer::cmd_opt_maintenance_set,
            shell::optimizer::cmd_opt_maintenance_run,
            shell::optimizer::cmd_opt_profile_status,
            shell::optimizer::cmd_opt_profile_apply,
            shell::optimizer::cmd_opt_profile_rollback,
            shell::power_sched::cmd_power_list,
            shell::power_sched::cmd_power_add,
            shell::power_sched::cmd_power_cancel,
            shell::power_sched::cmd_power_cancel_all,
            shell::power_sched::cmd_power_now,
            shell::power_sched::cmd_power_cancel_system_shutdown,
    cmd_client_log,
    shell::cursors::cmd_cursor_packs_list,
    shell::cursors::cmd_cursor_pack_apply,
    shell::cursors::cmd_cursor_pack_save_custom,
    shell::cursors::cmd_cursor_pack_import,
    shell::cursors::cmd_cursor_restore_system,
    shell::cursors::cmd_cursor_state_get,
    shell::cursors::cmd_cursor_set_size,
    shell::cursors::cmd_cursor_pack_assets,
    shell::cursors::cmd_cursor_reset_app,
            shell::updater::cmd_updater_check,
            shell::updater::cmd_updater_install,
            shell::workshop::cmd_workshop_get_url,
            shell::workshop::cmd_workshop_set_url,
            shell::workshop::cmd_workshop_site_url,
            shell::workshop::cmd_workshop_list,
            shell::workshop::cmd_workshop_like,
            shell::workshop::cmd_workshop_download,
            shell::workshop::cmd_workshop_publish,
            shell::passwords::cmd_pm_status,
            shell::passwords::cmd_pm_create,
            shell::passwords::cmd_pm_unlock,
            shell::passwords::cmd_pm_lock,
            shell::passwords::cmd_pm_list,
            shell::passwords::cmd_pm_save,
            shell::passwords::cmd_pm_delete,
            shell::passwords::cmd_pm_reveal,
            shell::passwords::cmd_pm_copy,
            shell::passwords::cmd_pm_use,
            shell::passwords::cmd_pm_has_password,
            shell::commands::cmd_command_run,
            shell::commands::cmd_windows_accent,
            shell::commands::cmd_screenshot,
            shell::commands::cmd_ocr_image,
            shell::utilities::cmd_pick_pixel_color,
            shell::utilities::cmd_notes_load,
            shell::utilities::cmd_notes_save,
            shell::commands::cmd_toggle_topmost,
            rules::cmd_rules,
            rules::cmd_plugins,
            rules::cmd_save_rule,
            rules::cmd_delete_rule,
            rules::cmd_set_rule_enabled,
            rules::cmd_run_rules,
            rules::cmd_journal,
            rules::cmd_undo,
            search::cmd_search,
            cmd_reindex,
            shell::integration::cmd_integration_get,
            shell::integration::cmd_integration_set,
            shell::integration::cmd_copy_path,
            shell::autostart::cmd_autostart_get,
            shell::autostart::cmd_autostart_set,
            cmd_hide_palette,
            cmd_hide_main,
            cmd_hide_mini,
            cmd_set_backdrop,
            cmd_window_minimize,
            cmd_window_toggle_maximize,
            cmd_window_close,
            cmd_window_start_drag,
            cmd_window_is_maximized,
            cmd_platform_info,
            cmd_notify,
            cmd_clean_temp,
mini_open_full,
mini_open_tab,
cmd_show_window,
            shell::health::cmd_health_dashboard,
            shell::battery::cmd_battery_list,
            shell::battery::cmd_battery_refresh,
            shell::battery::cmd_battery_history,
            shell::battery::cmd_battery_history_clear,
            shell::battery::cmd_battery_open_settings,
            shell::battery::cmd_battery_bar_position,
            shell::battery::cmd_battery_bar_save_position,
            shell::battery::cmd_battery_bar_resize,
            shell::battery::cmd_battery_bar_reset,
            shell::battery::cmd_battery_bar_collapse,
            shell::pet::cmd_pet_toggle,
            shell::pet::cmd_pet_move,
            shell::pet::cmd_pet_position,
            shell::pet::cmd_pet_bounds,
            shell::pet::cmd_pet_save_position,
            shell::pet::cmd_pet_reset_position,
            shell::pet::cmd_pet_upload_image,
            shell::pet::cmd_pet_set_mask,
            shell::pet::cmd_pet_set_dragging,
            shell::radial::cmd_radial_open,
            shell::radial::cmd_radial_close,
            shell::radial::cmd_quick_tools_open,
            shell::radial::cmd_quick_tools_close,
            shell::radial::cmd_quick_tools_toggle,
            shell::radial::cmd_quick_action,
            shell::music::cmd_music_search_text,
            shell::music::cmd_music_recognize,
            shell::music::cmd_music_open_shazam,
            shell::voice::cmd_voice_open,
            shell::voice::cmd_voice_close,
            shell::voice::cmd_voice_listen,
            shell::voice::cmd_voice_ask,
            shell::voice::cmd_voice_speak,
shell::voicefx::cmd_voicefx_open,
shell::voicefx::cmd_voicefx_close,
shell::voicefx::cmd_voicefx_presets,
shell::voicefx::cmd_voicefx_start,
shell::voicefx::cmd_voicefx_stop,
shell::voicefx::cmd_voicefx_set_params,
shell::voicefx::cmd_voicefx_record_start,
shell::voicefx::cmd_voicefx_record_stop,
shell::voicefx::cmd_voicefx_status,
shell::voicefx::cmd_voicefx_outputs,
        shell::voicefx::cmd_voicefx_vbcable_status,
        shell::voicefx::cmd_voicefx_vbcable_install,
        shell::voicefx::cmd_voicefx_save_preset,
        shell::voicefx::cmd_voicefx_delete_preset,
        shell::voicefx::cmd_voicefx_process_file,
        shell::voicefx::cmd_voicefx_pick_file,
        shell::voicefx::cmd_voicefx_play_file,
        shell::voicefx::cmd_voicefx_reveal_file,
            shell::ai::cmd_ai_chat,
            shell::desk::cmd_desk_state,
            shell::desk::cmd_desk_save,
            shell::desk::cmd_desk_scan,
            shell::desk::cmd_desk_auto_sort,
            shell::desk::cmd_desk_rules_set,
            shell::desk::cmd_desk_private_set,
            shell::desk::cmd_desk_private_unlock,
            shell::desk::cmd_desk_private_recover,
            shell::desk::cmd_desk_portal_add,
            shell::desk::cmd_desk_portal_list,
            shell::desk::cmd_desk_add_file,
            shell::desk::cmd_desk_fs_rename,
            shell::desk::cmd_desk_fs_delete,
            shell::desk::cmd_desk_touch,
            shell::desk::cmd_desk_wallpaper_color,
            shell::desk::cmd_desk_focus,
            shell::icons::cmd_desk_icons,
            shell::widgets::cmd_desk_feed,
            shell::widgets::cmd_widget_system,
            shell::widgets::cmd_widget_net,
            shell::widgets::cmd_widget_media,
            shell::widgets::cmd_widget_media_action,
            shell::widgets::cmd_widget_media_volume,
            shell::desk_shots::cmd_shot_full,
            shell::desk_shots::cmd_shot_window,
            shell::desk_shots::cmd_shot_region_start,
            shell::desk_shots::cmd_shot_region_finish,
            shell::desk_shots::cmd_shot_scroll,
            shell::desk_shots::cmd_region_cancel,
            shell::desk_shots::cmd_region_info,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_, _| {});
}

/// Включает/выключает фон окна Mica/Acrylic: Windows 11 — DWM
/// (DwmSetWindowAttribute), Windows 10 — Acrylic через SetWindowCompositionAttribute.
/// `target` — метка окна (например, "main" при вызове из мини-панели).
/// Возвращает true, если эффект применён.
#[tauri::command]
fn cmd_set_backdrop(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    mode: String,
    target: Option<String>,
) -> bool {
    let win = target
        .as_deref()
        .and_then(|t| app.get_webview_window(t))
        .unwrap_or(window);
    let ok = shell::panel::set_backdrop(&win, &mode);
    // Если фон переключают из мини-панели, синхронизируем класс прозрачности
    // в главном окне (его body должен стать прозрачным под Mica/Acrylic).
    if win.label() == "main" {
        let js = format!(
            "document.body.classList.toggle('backdrop-transparent', {})",
            mode != "off"
        );
        let _ = win.eval(&js);
    }
    ok
}

/// Включить/выключить перехват Win+V (история буфера).
#[tauri::command]
fn cmd_set_win_v(app: tauri::AppHandle, state: State<'_, Arc<AppState>>, enabled: bool) -> bool {
    let mut settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    settings.win_v_clipboard = enabled;
    let statuses = shell::hotkey::apply_all(&app, &settings);
    statuses
        .iter()
        .find(|s| s.id == "win_v")
        .map(|s| s.ok && !s.active.is_empty())
        .unwrap_or(false)
}

/// Свернуть окно (кнопка в собственной шапке главного окна).
#[tauri::command]
fn cmd_window_minimize(window: tauri::WebviewWindow) {
    if window.label() == "main" {
        shell::safe::lock_from_app(window.app_handle());
    }
    let _ = window.minimize();
}

/// Развернуть / восстановить окно.
#[tauri::command]
fn cmd_window_toggle_maximize(window: tauri::WebviewWindow) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

/// Закрыть окно: оно скрывается (приложение остаётся в трее).
#[tauri::command]
fn cmd_window_close(window: tauri::WebviewWindow) {
    let _ = window.close();
}

/// Начать перетаскивание окна за собственную шапку.
#[tauri::command]
fn cmd_window_start_drag(window: tauri::WebviewWindow) {
    let _ = window.start_dragging();
}

/// Развёрнуто ли окно (для иконки «восстановить» в шапке).
#[tauri::command]
fn cmd_window_is_maximized(window: tauri::WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

/// Масштаб WebView для всех окон. Встроенный zoom не уменьшает 100vh,
/// поэтому внизу окна не появляется прозрачная полоса.
#[tauri::command]
fn cmd_apply_zoom(app: tauri::AppHandle, zoom: u32) -> bool {
    use tauri::Manager;
    let z = zoom.clamp(85, 135) as f64 / 100.0;
    let mut ok = true;
    for label in ["main", "minipanel", "palette", "downloadcheck"] {
        if let Some(w) = app.get_webview_window(label) {
            if w.set_zoom(z).is_err() {
                ok = false;
            }
        }
    }
    ok
}

/// Сведения о платформе для адаптации интерфейса (Windows 10 / Windows 11).
#[tauri::command]
fn cmd_platform_info() -> serde_json::Value {
    serde_json::json!({
        "windows11": shell::panel::is_windows11(),
        "build": shell::panel::windows_build(),
    })
}

/// Показать системное toast-уведомление (Windows 10/11).
fn show_toast(app: &tauri::AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let source = if body.to_lowercase().contains("индекс") { "Индекс" } else { "DeskPilot" };
    shell::widgets::feed_push(source, &format!("{title} — {body}"));
    let _ = app.notification().builder().title(title).body(body).show();
}

#[tauri::command]
fn cmd_notify(app: tauri::AppHandle, title: String, body: String) -> bool {
    use tauri_plugin_notification::NotificationExt;
    shell::widgets::feed_push("DeskPilot", &format!("{title} — {body}"));
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .is_ok()
}

/// Безопасная очистка временных файлов пользователя (%TEMP%).
#[tauri::command]
fn cmd_clean_temp() -> serde_json::Value {
    let r = shell::cleanup::clean_user_temp();
    serde_json::json!({
        "removed": r.removed,
        "freed_bytes": r.freed_bytes,
        "skipped": r.skipped,
        "message": shell::cleanup::format_result(&r),
    })
}

#[tauri::command]
fn cmd_hide_palette(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("palette") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn cmd_hide_main(app: tauri::AppHandle) {
    shell::safe::lock_from_app(&app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// Скрыть мини-панель (Esc или программно).
#[tauri::command]
fn cmd_hide_mini(app: tauri::AppHandle) {
    shell::panel::hide(&app);
}

#[tauri::command]
fn cmd_reindex(app: tauri::AppHandle, state: State<'_, Arc<AppState>>) -> i64 {
    use tauri::window::{ProgressBarState, ProgressBarStatus};
    let s = state.inner().clone();
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_progress_bar(ProgressBarState {
            status: Some(ProgressBarStatus::Indeterminate),
            progress: None,
        });
    }
    let app2 = app.clone();
    std::thread::spawn(move || {
        let _ = search::files::rebuild_index(&s);
        if let Some(w) = app2.get_webview_window("main") {
            let _ = w.set_progress_bar(ProgressBarState {
                status: Some(ProgressBarStatus::None),
                progress: None,
            });
        }
    });
    0
}

/// Показать окно по метке (palette, main и т.п.).
/// Для окна «desk» применяет настройки рабочего стола: размер рабочей области,
/// нижний z-порядок и скрытие системных иконок (без перехвата фокуса).
#[tauri::command]
fn cmd_show_window(app: tauri::AppHandle, state: State<'_, Arc<AppState>>, label: String) -> Result<(), String> {
    if label == "desk" {
        let s = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
        crate::shell::desk::apply(&app, &s);
        return Ok(());
    }
    if let Some(w) = app.get_webview_window(&label) {
        w.show().map_err(|e| e.to_string())?;
        let _ = w.set_focus();
    }
    Ok(())
}

/// Запись ошибки интерфейса в `%LOCALAPPDATA%\DeskPilot\ui-errors.log`.
#[tauri::command]
fn cmd_client_log(message: String) {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let dir = std::path::Path::new(&local).join("DeskPilot");
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("ui-errors.log")) {
            use std::io::Write;
            let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let _ = writeln!(f, "[{ts}] {message}");
        }
    }
}

/// Развернуть мини-панель в полное главное окно.
#[tauri::command]
fn mini_open_full(app: tauri::AppHandle) {
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.show();
        let _ = m.set_focus();
    }
    if let Some(p) = app.get_webview_window("minipanel") {
        let _ = p.hide();
    }
}

/// Быстрый переход из мини-панели на вкладку главного окна.
#[tauri::command]
fn mini_open_tab(app: tauri::AppHandle, tab: String) {
    if let Some(m) = app.get_webview_window("main") {
        let script = format!(
            "try{{var i=document.querySelector('[data-tab=\"{}\"]');if(i)i.click();}}catch(e){{}}",
            tab
        );
        let _ = m.eval(&script);
        let _ = m.show();
        let _ = m.set_focus();
    }
    if let Some(p) = app.get_webview_window("minipanel") {
        let _ = p.hide();
    }
}