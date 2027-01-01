//! Клиент «Мастерской» Aurora Desk для DeskPilot.
//! Скачивание идёт через системный curl.exe (как в автообновлении), без новых зависимостей.

use crate::data::AppState;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

const DEFAULT_URL: &str = "https://aurora-desk-store.onrender.com";

fn data_dir(state: &AppState) -> PathBuf {
    PathBuf::from(&state.paths.data_directory)
}

fn curl_bin() -> String {
    let sys = r"C:\Windows\System32\curl.exe";
    if std::path::Path::new(sys).is_file() { sys.to_string() } else { "curl.exe".to_string() }
}

fn valid_url(raw: &str) -> Option<String> {
    let u = raw.trim().trim_end_matches('/');
    let ok = !u.is_empty()
        && u.len() <= 300
        && (u.starts_with("https://") || u.starts_with("http://localhost") || u.starts_with("http://127.0.0.1"))
        && !u.chars().any(|c| c.is_whitespace() || c.is_control());
    if ok { Some(u.to_string()) } else { None }
}

fn base_url(state: &AppState) -> String {
    let file = data_dir(state).join("workshop-url.txt");
    if let Ok(s) = std::fs::read_to_string(&file) {
        if let Some(u) = valid_url(&s) { return u; }
    }
    if let Ok(env) = std::env::var("DESKPILOT_WORKSHOP_URL") {
        if let Some(u) = valid_url(&env) { return u; }
    }
    DEFAULT_URL.to_string()
}

fn client_id(state: &AppState) -> String {
    let file = data_dir(state).join("workshop-client.txt");
    if let Ok(s) = std::fs::read_to_string(&file) {
        let s = s.trim().to_string();
        if s.len() >= 6 { return s; }
    }
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("dp-{:x}-{:x}", nanos, std::process::id());
    let _ = std::fs::create_dir_all(data_dir(state));
    let _ = std::fs::write(&file, &id);
    id
}

fn urlenc(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn run_curl(args: &[String]) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(curl_bin());
    cmd.args(["-sS", "-L", "--connect-timeout", "10", "-A", "DeskPilot-Workshop"]);
    cmd.args(args);
    cmd.arg("-w").arg("\n%{http_code}");
    crate::shell::hide_console(&mut cmd);
    let out = cmd.output().map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    if out.stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Нет связи с мастерской: {}", err.lines().last().unwrap_or("ошибка сети").trim()));
    }
    let mut stdout = out.stdout;
    let pos = stdout.iter().rposition(|b| *b == b'\n').unwrap_or(0);
    let body = stdout.drain(..pos).collect::<Vec<u8>>();
    if pos < stdout.len() { stdout.remove(0); }
    let code: u16 = String::from_utf8_lossy(&stdout).trim().parse().unwrap_or(0);
    if code == 0 {
        return Err("Некорректный ответ мастерской".into());
    }
    if !(200..300).contains(&code) {
        let msg = serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v.get("error").and_then(|x| x.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| format!("Мастерская ответила ошибкой {code}"));
        return Err(format!("{msg} (код {code})"));
    }
    Ok(body)
}

fn get_bytes(url: &str, max_time: &str) -> Result<Vec<u8>, String> {
    run_curl(&["--max-time".into(), max_time.into(), url.into()])
}

fn get_json(url: &str) -> Result<Value, String> {
    let bytes = get_bytes(url, "30")?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Некорректный ответ мастерской: {e}"))
}

fn post_json(url: &str, body: &Value) -> Result<Value, String> {
    let text = serde_json::to_string(body).map_err(|e| e.to_string())?;
    let tmp = std::env::temp_dir().join(format!("deskpilot-workshop-{}-{}.json", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::write(&tmp, text).map_err(|e| format!("Не удалось подготовить запрос: {e}"))?;
    let res = run_curl(&[
        "--max-time".into(), "90".into(), "-X".into(), "POST".into(),
        "-H".into(), "Content-Type: application/json".into(),
        "--data-binary".into(), format!("@{}", tmp.display()),
        url.into(),
    ]);
    let _ = std::fs::remove_file(&tmp);
    let bytes = res?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Некорректный ответ мастерской: {e}"))
}

#[tauri::command]
pub fn cmd_workshop_get_url(state: State<'_, Arc<AppState>>) -> String {
    base_url(state.inner())
}

#[tauri::command]
pub fn cmd_workshop_set_url(state: State<'_, Arc<AppState>>, url: String) -> Result<String, String> {
    let Some(clean) = valid_url(&url) else {
        return Err("Адрес должен начинаться с https:// (или http://localhost для теста)".into());
    };
    let _ = std::fs::create_dir_all(data_dir(state.inner()));
    std::fs::write(data_dir(state.inner()).join("workshop-url.txt"), &clean).map_err(|e| e.to_string())?;
    Ok(clean)
}

#[tauri::command]
pub fn cmd_workshop_site_url(state: State<'_, Arc<AppState>>) -> String {
    format!("{}/workshop", base_url(state.inner()))
}

#[tauri::command]
pub fn cmd_workshop_list(
    state: State<'_, Arc<AppState>>,
    app: Option<String>,
    kind: Option<String>,
    sort: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Value, String> {
    let base = base_url(state.inner());
    let client = client_id(state.inner());
    let mut query = format!("client_id={}&limit={}&offset={}", urlenc(&client),
        limit.unwrap_or(30).clamp(1, 60), offset.unwrap_or(0).clamp(0, 10_000));
    let app_filter = app.unwrap_or_else(|| "deskpilot".into());
    if !app_filter.trim().is_empty() { query.push_str(&format!("&app={}", urlenc(app_filter.trim()))); }
    if let Some(k) = kind.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) { query.push_str(&format!("&kind={}", urlenc(&k))); }
    if let Some(q) = q.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) { query.push_str(&format!("&q={}", urlenc(&q))); }
    query.push_str(&format!("&sort={}", urlenc(sort.as_deref().unwrap_or("new"))));
    get_json(&format!("{base}/api/workshop/items?{query}"))
}

#[tauri::command]
pub fn cmd_workshop_like(state: State<'_, Arc<AppState>>, id: String) -> Result<Value, String> {
    if !valid_id(&id) { return Err("Некорректный идентификатор работы".into()); }
    let base = base_url(state.inner());
    post_json(&format!("{base}/api/workshop/items/{id}/like"), &json!({ "client_id": client_id(state.inner()) }))
}

#[tauri::command]
pub fn cmd_workshop_download(state: State<'_, Arc<AppState>>, id: String) -> Result<Value, String> {
    if !valid_id(&id) { return Err("Некорректный идентификатор работы".into()); }
    let base = base_url(state.inner());
    let meta = get_json(&format!("{base}/api/workshop/items/{id}?client_id={}", urlenc(&client_id(state.inner()))))?;
    let item = meta.get("item").cloned().ok_or_else(|| "Работа не найдена в мастерской".to_string())?;
    if item.get("app").and_then(|v| v.as_str()) != Some("deskpilot") {
        return Err("Эта работа не предназначена для DeskPilot".into());
    }
    if item.get("status").and_then(|v| v.as_str()) != Some("approved") {
        return Err("Работа ещё не прошла модерацию".into());
    }
    let bytes = get_bytes(&format!("{base}/api/workshop/items/{id}/download"), "60")?;
    if bytes.len() > 4 * 1024 * 1024 { return Err("Пакет слишком большой".into()); }
    let pkg: Value = serde_json::from_slice(&bytes).map_err(|_| "Пакет повреждён (некорректный JSON)".to_string())?;
    if pkg.get("format").and_then(|v| v.as_str()) != Some("deskpilot.package/1") {
        return Err("Неизвестный формат пакета DeskPilot".into());
    }
    let pkg_kind = pkg.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    if pkg_kind != item.get("kind").and_then(|v| v.as_str()).unwrap_or("") {
        return Err("Тип пакета не совпадает с карточкой мастерской".into());
    }
    if pkg_kind == "theme" && !pkg.get("theme").map(|v| v.is_object()).unwrap_or(false) {
        return Err("В пакете темы нет объекта theme".into());
    }
    if pkg_kind == "macros" && !pkg.get("macros").map(|v| v.is_array()).unwrap_or(false) {
        return Err("В пакете нет массива macros".into());
    }
    Ok(json!({ "ok": true, "item": item, "package": pkg }))
}

#[tauri::command]
pub fn cmd_workshop_publish(state: State<'_, Arc<AppState>>, payload: Value) -> Result<Value, String> {
    if !payload.is_object() { return Err("Некорректные данные публикации".into()); }
    let base = base_url(state.inner());
    post_json(&format!("{base}/api/workshop/publish"), &payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_urls_and_ids() {
        assert_eq!(valid_url("https://example.com/"), Some("https://example.com".into()));
        assert!(valid_url("http://localhost:8080").is_some());
        assert!(valid_url("javascript:alert(1)").is_none());
        assert!(valid_id("wallscape-123"));
        assert!(!valid_id("../x"));
        assert_eq!(urlenc("тест 1"), "%D1%82%D0%B5%D1%81%D1%82%201");
    }
}
