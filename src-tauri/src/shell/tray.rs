use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Runtime};

use super::hotkey;
use super::panel;

const TRAY_ICON: &[u8] = include_bytes!("../../icons/deskpilot.png");

/// Создаёт иконку в системном трее с меню.
pub fn init_tray<R: Runtime>(app: &tauri::App<R>) -> tauri::Result<()> {
    let show_window = MenuItem::with_id(app, "show_window", "Открыть DeskPilot", true, None::<&str>)?;
    let open_palette = MenuItem::with_id(app, "open_palette", "Палитра поиска", true, None::<&str>)?;
    let battery_item = MenuItem::with_id(app, "battery_bar", "Заряд устройств", true, None::<&str>)?;
    let pet_item = MenuItem::with_id(app, "pet_toggle", "Питомец на рабочем столе", true, None::<&str>)?;
    let separator = MenuItem::with_id(app, "sep1", "", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&show_window, &open_palette, &battery_item, &pet_item, &separator, &quit],
    )?;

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
            "show_window" => show_main(app),
            "battery_bar" => super::battery::toggle_bar(app),
            "pet_toggle" => super::pet::toggle(app),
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