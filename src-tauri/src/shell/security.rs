//! Проверка скачанных файлов через VirusTotal (по согласию пользователя):
//! следит за папкой «Загрузки», показывает поверх всех окон окно с предложением
//! проверить новый файл; при наличии API-ключа загружает файл через официальный
//! API и открывает отчёт в браузере. Без ключа открывает страницу загрузки
//! VirusTotal и копирует путь к файлу в буфер.

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::data::AppState;

#[derive(Clone, Serialize)]
pub struct PendingDownload {
    pub path: String,
    pub name: String,
}

static PENDING_DOWNLOAD: Mutex<Option<PendingDownload>> = Mutex::new(None);

fn downloads_dir() -> Option<PathBuf> {
    crate::core::folders::downloads_dir()
}

fn is_complete_download(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    let low = name.to_lowercase();
    if low.starts_with('.') || low.starts_with("~") {
        return false;
    }
    for ext in [".crdownload", ".part", ".tmp", ".download", ".partial", ".filepart"] {
        if low.ends_with(ext) {
            return false;
        }
    }
    match std::fs::metadata(path) {
        Ok(m) => m.is_file() && m.len() > 0,
        Err(_) => false,
    }
}

fn file_signature(path: &Path) -> Option<String> {
    let m = std::fs::metadata(path).ok()?;
    if !m.is_file() || m.len() == 0 {
        return None;
    }
    let modified = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some(format!("{}|{}|{}", path.to_string_lossy().to_lowercase(), m.len(), modified))
}

/// Показывает окно предложения проверки поверх всех окон и запоминает файл.
fn show_download_prompt<R: Runtime>(app: &AppHandle<R>, payload: PendingDownload) {
    {
        let mut p = PENDING_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
        *p = Some(payload.clone());
    }
    let Some(win) = app.get_webview_window("downloadcheck") else {
        return;
    };
    let size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(430, 178));
    if let Ok(Some(m)) = app.primary_monitor() {
        let work = m.work_area();
        let margin = 16i32;
        let x = work.position.x + work.size.width as i32 - size.width as i32 - margin;
        let y = work.position.y + work.size.height as i32 - size.height as i32 - margin;
        let _ = win.set_position(tauri::PhysicalPosition::new(x.max(work.position.x), y.max(work.position.y)));
    }
    let _ = win.set_always_on_top(true);
    let _ = win.show();
    let _ = win.emit("download-prompt", payload.clone());
    let _ = win.eval("window.dispatchEvent(new Event('download-prompt'))");
}

/// Фоновое наблюдение за «Загрузками»: при появлении нового готового файла
/// показывает поверх всех окон окно с предложением проверить его.
pub fn start_download_watcher<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let mut seen: HashSet<String> = HashSet::new();
        if let Some(dir) = downloads_dir() {
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let path = e.path();
                    if is_complete_download(&path) {
                        if let Some(sig) = file_signature(&path) {
                            seen.insert(sig);
                        }
                    }
                }
            }
        }
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let Some(dir) = downloads_dir() else { continue };
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            let mut current: HashSet<String> = HashSet::new();
            for e in rd.flatten() {
                let path = e.path();
                if !is_complete_download(&path) {
                    continue;
                }
                let Some(sig) = file_signature(&path) else { continue };
                current.insert(sig.clone());
                if !seen.contains(&sig) {
                    let len_before = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    // Небольшая задержка: файл мог ещё дописываться сразу после появления.
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                    let len_after = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    if len_after == len_before && is_complete_download(&path) {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                        show_download_prompt(
                            &app,
                            PendingDownload {
                                path: path.to_string_lossy().to_string(),
                                name,
                            },
                        );
                    }
                }
            }
            seen = current;
        }
    });
}

#[tauri::command]
pub fn cmd_security_pending_download() -> Option<PendingDownload> {
    PENDING_DOWNLOAD
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
pub fn cmd_security_dismiss_download(app: AppHandle) -> bool {
    {
        let mut p = PENDING_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
        *p = None;
    }
    if let Some(win) = app.get_webview_window("downloadcheck") {
        let _ = win.hide();
    }
    true
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("Ошибка чтения файла: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn curl_bin() -> String {
    let sys = r"C:\Windows\System32\curl.exe";
    if Path::new(sys).is_file() { sys.to_string() } else { "curl.exe".to_string() }
}

fn open_url(url: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
}

fn summarize_vt_report(v: &Value) -> (String, Value) {
    let attrs = v.pointer("/data/attributes").cloned().unwrap_or(Value::Null);
    let stats = attrs.get("last_analysis_stats").cloned().unwrap_or(Value::Null);
    let mal = stats.get("malicious").and_then(|x| x.as_u64()).unwrap_or(0);
    let sus = stats.get("suspicious").and_then(|x| x.as_u64()).unwrap_or(0);
    let harmless = stats.get("harmless").and_then(|x| x.as_u64()).unwrap_or(0);
    let undetected = stats.get("undetected").and_then(|x| x.as_u64()).unwrap_or(0);
    let total = mal + sus + harmless + undetected;
    let names: Vec<String> = attrs
        .get("last_analysis_results")
        .and_then(|r| r.as_object())
        .map(|map| {
            map.values()
                .filter_map(|e| {
                    let cat = e.get("category").and_then(|c| c.as_str()).unwrap_or("");
                    let res = e.get("result").and_then(|c| c.as_str()).unwrap_or("");
                    if (cat == "malicious" || cat == "suspicious") && !res.is_empty() {
                        Some(res.to_string())
                    } else {
                        None
                    }
                })
                .collect::<HashSet<_>>()
                .into_iter()
                .take(6)
                .collect()
        })
        .unwrap_or_default();
    let verdict = if total == 0 {
        "Отчёт VirusTotal пока не готов — обновите страницу через несколько секунд.".to_string()
    } else if mal > 0 {
        format!("VirusTotal: вредоносных {mal}, подозрительных {sus} из {total} движков")
    } else if sus > 0 {
        format!("VirusTotal: подозрительных {sus} из {total} движков (вредоносных нет)")
    } else {
        format!("VirusTotal: угроз не обнаружено (0 из {total} движков)")
    };
    (verdict, json!({ "malicious": mal, "suspicious": sus, "total": total, "threats": names }))
}

fn security_check_file_blocking(path: &str, key: &str, should_open: bool) -> Result<Value, String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err("Файл не найден".into());
    }
    let hash = sha256_file(p)?;
    let report_url = format!("https://www.virustotal.com/gui/file/{hash}");

    if key.is_empty() {
        crate::shell::clipboard::copy_text(path);
        if should_open {
            open_url("https://www.virustotal.com/gui/home/upload");
        }
        return Ok(json!({
            "uploaded": false,
            "opened": should_open,
            "hash": hash,
            "report_url": report_url,
            "message": "Ключ VirusTotal API не задан: открыта страница загрузки VirusTotal, путь к файлу скопирован в буфер. Вставьте его в поле выбора файла (браузер не позволяет приложению само выбрать файл)."
        }));
    }

    // 1) Ищем существующий отчёт по SHA-256 (файл не отправляется).
    let out = std::process::Command::new(curl_bin())
        .args([
            "-s",
            "--max-time",
            "25",
            "-H",
            &format!("x-apikey: {key}"),
            &format!("https://www.virustotal.com/api/v3/files/{hash}"),
        ])
        .output()
        .map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    let body = String::from_utf8_lossy(&out.stdout).to_string();
    if let Ok(v) = serde_json::from_str::<Value>(&body) {
        if v.get("data").is_some() {
            let (verdict, stats) = summarize_vt_report(&v);
            if should_open {
                open_url(&report_url);
            }
            return Ok(json!({
                "uploaded": false,
                "opened": should_open,
                "hash": hash,
                "report_url": report_url,
                "stats": stats,
                "message": format!("{verdict}. Открыт отчёт в браузере.")
            }));
        }
        if let Some(err) = v.get("error") {
            let code = err.get("code").and_then(|c| c.as_str()).unwrap_or("");
            if code != "NotFoundError" {
                let msg = err.get("message").and_then(|c| c.as_str()).unwrap_or("ошибка API");
                return Err(format!("VirusTotal: {msg}"));
            }
        }
    } else {
        return Err("VirusTotal вернул некорректный ответ".into());
    }

    // 2) Файла ещё нет в VirusTotal — загружаем через официальный API.
    let form = format!("file=@{}", path);
    let up = std::process::Command::new(curl_bin())
        .args([
            "-s",
            "--max-time",
            "180",
            "-X",
            "POST",
            "-H",
            &format!("x-apikey: {key}"),
            "-F",
            &form,
            "https://www.virustotal.com/api/v3/files",
        ])
        .output()
        .map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    let up_body = String::from_utf8_lossy(&up.stdout).to_string();
    match serde_json::from_str::<Value>(&up_body) {
        Ok(v) if v.get("data").is_some() => {
            if should_open {
                open_url(&report_url);
            }
            Ok(json!({
                "uploaded": true,
                "opened": should_open,
                "hash": hash,
                "report_url": report_url,
                "message": "Файл отправлен на VirusTotal и открыт отчёт в браузере. Анализ занимает несколько секунд — при необходимости обновите страницу."
            }))
        }
        Ok(v) => {
            let msg = v
                .pointer("/error/message")
                .and_then(|x| x.as_str())
                .unwrap_or("не удалось загрузить файл (проверьте API-ключ и размер файла)");
            Err(format!("VirusTotal: {msg}"))
        }
        Err(_) => Err("VirusTotal вернул некорректный ответ при загрузке".into()),
    }
}

/// Проверка файла на VirusTotal после согласия пользователя.
/// С ключом API — хеш-проверка и при неизвестном файле авто-загрузка, затем открытие отчёта.
/// Без ключа — открывает страницу загрузки VirusTotal и копирует путь файла в буфер.
#[tauri::command]
pub async fn cmd_security_check_file(
    state: State<'_, Arc<AppState>>,
    path: String,
    open: Option<bool>,
) -> Result<Value, String> {
    let key = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .vt_api_key
        .trim()
        .to_string();
    let should_open = open.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || security_check_file_blocking(&path, &key, should_open))
        .await
        .map_err(|e| format!("Ошибка проверки файла: {e}"))?
}
