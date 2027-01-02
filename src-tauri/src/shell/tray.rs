use std::sync::Arc;

use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Runtime};

use crate::core::config::AppSettings;
use crate::data::AppState;

use super::hotkey;
use super::panel;

const TRAY_ICON: &[u8] = include_bytes!("../../icons/deskpilot.png");

/// Флажки «только на рабочем столе» в меню трея.
pub struct TrayChecks {
    pub pet_desktop_only: CheckMenuItem<tauri::Wry>,
    pub battery_desktop_only: CheckMenuItem<tauri::Wry>,
}

fn current_settings(app: &AppHandle) -> Option<AppSettings> {
    let st = app.try_state::<Arc<AppState>>()?;
    let s = st
        .inner()
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    Some(s)
}

/// Синхронизирует флажки меню трея с настройками (после сохранения из окна настроек).
pub fn sync_layer_checks(app: &AppHandle, settings: &AppSettings) {
    if let Some(chk) = app.try_state::<TrayChecks>() {
        let _ = chk.pet_desktop_only.set_checked(settings.pet_desktop_only);
        let _ = chk
            .battery_desktop_only
            .set_checked(settings.battery_bar_desktop_only);
    }
}

fn sync_flags(app: &AppHandle, pet: Option<bool>, battery: Option<bool>) {
    if let Some(chk) = app.try_state::<TrayChecks>() {
        if let Some(v) = pet {
            let _ = chk.pet_desktop_only.set_checked(v);
        }
        if let Some(v) = battery {
            let _ = chk.battery_desktop_only.set_checked(v);
        }
    }
}

/// Создаёт иконку в системном трее с меню.
pub fn init_tray(app: &tauri::App) -> tauri::Result<()> {
    let (pet_do, batt_do) = current_settings(app.handle())
        .map(|s| (s.pet_desktop_only, s.battery_bar_desktop_only))
        .unwrap_or((true, true));

    let show_window = MenuItem::with_id(app, "show_window", "Открыть DeskPilot", true, None::<&str>)?;
    let open_palette = MenuItem::with_id(app, "open_palette", "Палитра поиска", true, None::<&str>)?;
    let radial_item = MenuItem::with_id(app, "radial_menu", "Круглое меню вокруг питомца", true, None::<&str>)?;
    let quicktools_item = MenuItem::with_id(app, "quick_tools", "Быстрые инструменты", true, None::<&str>)?;
    let voice_item = MenuItem::with_id(app, "voice_mode", "Голосовой режим / Voice Mode", true, None::<&str>)?;
    let shazam_item = MenuItem::with_id(app, "shazam", "Шазам: распознать музыку", true, None::<&str>)?;
    let voicefx_item = MenuItem::with_id(app, "voicefx", "Изменить голос", true, None::<&str>)?;
    let battery_item = MenuItem::with_id(app, "battery_bar", "Заряд устройств", true, None::<&str>)?;
    let pet_item = MenuItem::with_id(app, "pet_toggle", "Питомец на рабочем столе", true, None::<&str>)?;
    let separator = MenuItem::with_id(app, "sep1", "", false, None::<&str>)?;
    let pet_desktop_item = CheckMenuItem::with_id(
        app,
        "pet_desktop_only",
        "Питомец: только на рабочем столе",
        true,
        pet_do,
        None::<&str>,
    )?;
    let battery_desktop_item = CheckMenuItem::with_id(
        app,
        "battery_desktop_only",
        "Панель заряда: только на рабочем столе",
        true,
        batt_do,
        None::<&str>,
    )?;
    let separator2 = MenuItem::with_id(app, "sep2", "", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_window,
            &open_palette,
            &radial_item,
            &quicktools_item,
            &voice_item,
            &shazam_item,
            &voicefx_item,
            &battery_item,
            &pet_item,
            &separator,
            &pet_desktop_item,
            &battery_desktop_item,
            &separator2,
            &quit,
        ],
    )?;

    app.manage(TrayChecks {
        pet_desktop_only: pet_desktop_item.clone(),
        battery_desktop_only: battery_desktop_item.clone(),
    });

    let image = tauri::image::Image::from_bytes(TRAY_ICON)
        .map_err(|e| tauri::Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;

    TrayIconBuilder::with_id("deskpilot-tray")
        .icon(image)
        .menu(&menu)
        .tooltip("DeskPilot — локальный помощник рабочего стола")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                panel::toggle(tray.app_handle(), Some(panel::TrayRect::from_tauri(&rect)));
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open_palette" => hotkey::show_palette(app),
            "radial_menu" => super::radial::open_radial(app),
            "quick_tools" => super::radial::toggle_quick_tools(app),
            "voice_mode" => super::voice::open(app, true),
            "shazam" => super::music::shazam_open(app),
            "voicefx" => {
                super::voicefx::open(app);
            }
            "show_window" => show_main(app),
            "battery_bar" => super::battery::toggle_bar(app),
            "pet_toggle" => super::pet::toggle(app),
            "pet_desktop_only" => {
                let next = current_settings(app).map(|s| !s.pet_desktop_only).unwrap_or(true);
                let val = super::pet::set_desktop_only(app, next);
                sync_flags(app, Some(val), None);
            }
            "battery_desktop_only" => {
                let next = current_settings(app)
                    .map(|s| !s.battery_bar_desktop_only)
                    .unwrap_or(true);
                let val = super::battery::set_desktop_only(app, next);
                sync_flags(app, None, Some(val));
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

/// Показывает (или фокусирует) главное окно.
pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}
