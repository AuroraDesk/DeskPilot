//! Команды палитры и быстрые действия: питание, очистка, правила, терминал,
//! скриншот экрана, закрепление окна поверх и т.п.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use crate::data::AppState;
use crate::shell::panel;

fn toast<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str) {
    let source = if body.contains("ндекс") || body.contains("айдено") || body.contains("айлы") { "Индекс" } else { "DeskPilot" };
    crate::shell::widgets::feed_push(source, &format!("{title} — {body}"));
    let _ = app.notification().builder().title(title).body(body).show();
}

#[derive(Clone, Serialize)]
pub struct PaletteCommand {
    pub id: String,
    pub title: String,
    pub hint: String,
    pub keywords: String,
}

/// Список команд палитры (поиск по названию и ключевым словам).
pub fn palette_commands() -> Vec<PaletteCommand> {
    const LIST: &[(&str, &str, &str, &str)] = &[
        ("clipboard", "Буфер обмена", "История копирования", "буфер обмена clipboard история вставка"),
        ("settings", "Открыть настройки", "Оформление и параметры", "настройки settings параметры конфигурация"),
        ("minipanel", "Показать мини-панель", "Панель у трея", "панель мини minipanel трей"),
        ("terminal", "Открыть терминал", "Командная строка", "терминал командная строка cmd консоль terminal"),
        ("run_rules", "Запустить правила органайзера", "Переместить/переименовать файлы", "правила органайзер запустить run rules"),
        ("reindex", "Переиндексировать файлы", "Обновить поисковый индекс", "индекс переиндексация reindex поиск"),
        ("clean_temp", "Очистить временные файлы", "%TEMP%", "очистка temp временные файлы мусор cleanup"),
        ("screenshot", "Сделать скриншот экрана", "Снимок в «Изображения» и распознавание текста (OCR)", "скриншот снимок экран screenshot ocr текст распознать"),
        ("pinwindow", "Закрепить активное окно поверх", "Поверх всех окон (переключатель)", "поверх закрепить topmost pin окно"),
        ("sleep", "Спящий режим", "Перевести компьютер в сон", "сон спящий режим sleep питание"),
        ("lock", "Заблокировать компьютер", "Win+L", "блокировка lock экран"),
        ("reboot", "Перезагрузить компьютер", "Требует подтверждения", "перезагрузка reboot рестарт"),
        ("shutdown", "Выключить компьютер", "Требует подтверждения", "выключить shutdown питание"),
    ];
    LIST.iter()
        .map(|(id, title, hint, kw)| PaletteCommand {
            id: id.to_string(),
            title: title.to_string(),
            hint: hint.to_string(),
            keywords: kw.to_string(),
        })
        .collect()
}

/// Открывает URL в браузере по умолчанию.
pub fn open_url<R: Runtime>(app: &AppHandle<R>, url: &str) -> Result<(), String> {
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Не удалось открыть ссылку: {e}"))
}

/// Снимок экрана в «Изображения\\DeskPilot». Возвращает путь.
pub fn screenshot_to_pictures() -> Result<String, String> {
    let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    let dir = std::path::Path::new(&profile).join("Pictures").join("DeskPilot");
    let stamp = crate::data::repos::now_iso()
        .replace(['-', ':', 'T', 'Z'], "")
        .chars()
        .collect::<String>();
    let path = dir.join(format!("screenshot_{}.bmp", &stamp[..stamp.len().min(14)]));
    #[cfg(windows)]
    {
        crate::shell::clipboard::win_shim_screenshot(&path)?;
        Ok(path.to_string_lossy().to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Скриншот поддерживается только в Windows".into())
    }
}

/// OCR изображения через Windows.Media.Ocr (WinRT). Возвращает распознанный текст.
#[cfg(windows)]
pub fn ocr_image(path: &std::path::Path) -> Result<String, String> {
    use windows::core::HSTRING;
    use windows::Graphics::Imaging::{BitmapDecoder, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::{FileAccessMode, StorageFile};

    let wide = HSTRING::from(path.to_string_lossy().to_string());
    let file = StorageFile::GetFileFromPathAsync(&wide)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let stream = file
        .OpenAsync(FileAccessMode::Read)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let decoder = BitmapDecoder::CreateAsync(&stream)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let bitmap = decoder
        .GetSoftwareBitmapAsync()
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    // OCR работает с Bgra8/Premultiplied — при необходимости конвертируем.
    let bitmap = if bitmap.BitmapPixelFormat().ok() == Some(BitmapPixelFormat::Bgra8) {
        bitmap
    } else {
        SoftwareBitmap::Convert(&bitmap, BitmapPixelFormat::Bgra8).unwrap_or(bitmap)
    };
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| e.to_string())?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let lines = result.Lines().map_err(|e| e.to_string())?;
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        if let Ok(t) = line.Text() {
            out.push(t.to_string());
        }
    }
    Ok(out.join("\n"))
}

#[cfg(not(windows))]
pub fn ocr_image(_path: &std::path::Path) -> Result<String, String> {
    Err("OCR поддерживается только в Windows".into())
}

/// Распознаёт текст на изображении (команда из UI/палитры). Pro-функция.
#[tauri::command]
pub fn cmd_ocr_image(path: String) -> Result<String, String> {
    if !crate::core::license::is_pro() {
        return Err("OCR — Pro-функция. Активируйте лицензию в «Настройки → Лицензия».".into());
    }
    ocr_image(std::path::Path::new(&path))
}

/// После снимка экрана: OCR в фоне, текст — в .txt рядом (попадает в индекс),
/// уведомление с числом распознанных символов.
fn ocr_screenshot_in_background<R: Runtime>(app: &AppHandle<R>, image_path: &str) {
    let app = app.clone();
    let image_path = image_path.to_string();
    std::thread::spawn(move || {
        let p = std::path::Path::new(&image_path);
        match ocr_image(p) {
            Ok(text) if !text.trim().is_empty() => {
                let txt_path = p.with_extension("txt");
                let _ = std::fs::write(&txt_path, &text);
                let n = text.chars().count();
                toast(
                    &app,
                    "Скриншот сохранён · OCR",
                    &format!("Распознано {n} симв. Текст: {}", txt_path.to_string_lossy()),
                );
            }
            Ok(_) => toast(&app, "Скриншот сохранён", &image_path),
            Err(e) => toast(&app, "Скриншот сохранён (OCR не удался)", &format!("{e}")),
        }
    });
}

/// Выполняет команду палитры по идентификатору.
pub fn run<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<(), String> {
    match id {
        "sleep" => {
            let mut cmd = std::process::Command::new("rundll32.exe");
            cmd.args(["powrprof.dll,SetSuspendState", "0,1,0"]);
            crate::shell::hide_console(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        "lock" => {
            let mut cmd = std::process::Command::new("rundll32.exe");
            cmd.args(["user32.dll,LockWorkStation"]);
            crate::shell::hide_console(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        "reboot" => {
            let mut cmd = std::process::Command::new("shutdown");
            cmd.args(["/r", "/t", "0"]);
            crate::shell::hide_console(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        "shutdown" => {
            let mut cmd = std::process::Command::new("shutdown");
            cmd.args(["/s", "/t", "0"]);
            crate::shell::hide_console(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        "clean_temp" => {
            let r = crate::shell::cleanup::clean_user_temp();
            let msg = crate::shell::cleanup::format_result(&r);
            toast(app, "DeskPilot", &msg);
            Ok(())
        }
        "run_rules" => {
            let state = app.state::<Arc<AppState>>().inner().clone();
            let executor = app
                .state::<Arc<crate::rules::engine::RuleExecutor>>()
                .inner()
                .clone();
            let res = crate::rules::run_rules(&state, &executor, false);
            toast(app, "DeskPilot", &res.message);
            Ok(())
        }
        "reindex" => {
            let state = app.state::<Arc<AppState>>().inner().clone();
            let handle = app.clone();
            std::thread::spawn(move || {
                let n = crate::search::files::rebuild_index(&state);
                toast(&handle, "DeskPilot", &format!("Индекс обновлён: {n} файлов"));
            });
            Ok(())
        }
        "terminal" => {
            let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
            std::process::Command::new("cmd.exe")
                .current_dir(home)
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok(())
        }
        "settings" | "clipboard" => {
            if let Some(w) = app.get_webview_window("main") {
                let tab = if id == "clipboard" { "clipboard" } else { "settings" };
                let js = format!(
                    "try{{var i=document.querySelector('.nav-item[data-tab=\"{}\"]');if(i)i.click();}}catch(e){{}}",
                    tab
                );
                let _ = w.eval(&js);
                let _ = w.show();
                let _ = w.set_focus();
            }
            Ok(())
        }
        "minipanel" => {
            panel::toggle(app, None);
            Ok(())
        }
        "screenshot" => {
            let path = screenshot_to_pictures()?;
            let state = app.state::<Arc<AppState>>();
            crate::shell::clipboard::copy_screenshot(state.inner(), std::path::Path::new(&path));
            if crate::core::license::is_pro() {
                ocr_screenshot_in_background(app, &path);
            }
            Ok(())
        }
        "pinwindow" => {
            #[cfg(windows)]
            {
                crate::shell::clipboard::win_shim_toggle_topmost();
            }
            Ok(())
        }
        _ => Err("Неизвестная команда".into()),
    }
}

/// Команда: выполнить палитровую команду из фронтенда.
#[tauri::command]
pub fn cmd_command_run(app: AppHandle, id: String) -> Result<(), String> {
    run(&app, &id)
}

/// Акцентный цвет Windows (для настройки «Использовать акцент Windows»).
#[tauri::command]
pub fn cmd_windows_accent() -> Option<String> {
    #[cfg(windows)]
    {
        crate::shell::clipboard::win_shim_windows_accent()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Сделать скриншот по команде из UI.
#[tauri::command]
pub fn cmd_screenshot(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let path = screenshot_to_pictures()?;
    crate::shell::clipboard::copy_screenshot(state.inner(), std::path::Path::new(&path));
    ocr_screenshot_in_background(&app, &path);
    Ok(path)
}

/// Переключить «поверх всех окон» у активного окна.
#[tauri::command]
pub fn cmd_toggle_topmost() -> bool {
    #[cfg(windows)]
    {
        crate::shell::clipboard::win_shim_toggle_topmost()
    }
    #[cfg(not(windows))]
    {
        false
    }
}
