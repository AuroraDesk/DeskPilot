//! Небольшой HTTP-клиент поверх системного curl (как в updater.rs):
//! GET/POST JSON, произвольный POST и multipart для распознавания музыки и голоса.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn curl_bin() -> String {
    let sys = r"C:\Windows\System32\curl.exe";
    if Path::new(sys).is_file() {
        sys.to_string()
    } else {
        "curl.exe".to_string()
    }
}

/// Уникальная метка времени для временных файлов.
pub fn now_stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn temp_path(prefix: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("deskpilot-{prefix}-{}.tmp", now_stamp()))
}

/// Понятное описание сетевой ошибки curl (код возврата + последняя строка stderr).
/// Для известных кодов (таймаут, нет соединения, DNS, SSL) возвращает русский текст,
/// чтобы в интерфейсе не показывалась сырая строка вида «curl: (28) Operation timed out…».
fn curl_error_text(code: Option<i32>, raw: &str) -> String {
    let hint = match code {
        Some(6) => Some("Не удалось найти сервер по адресу (проверьте подключение к интернету или адрес)"),
        Some(7) => Some("Не удалось подключиться к серверу — он не запущен или недоступен"),
        Some(28) => Some("Сервер не ответил вовремя — превышено время ожидания"),
        Some(35) | Some(60) => Some("Ошибка защищённого соединения (SSL-сертификат сервера)"),
        Some(52) => Some("Сервер закрыл соединение, не прислав ответ"),
        Some(56) => Some("Сервер разорвал соединение при передаче данных"),
        _ => None,
    };
    match hint {
        Some(h) => h.to_string(),
        None if raw.is_empty() => "Сетевая ошибка".to_string(),
        None => raw.to_string(),
    }
}

fn run(mut cmd: std::process::Command) -> Result<Vec<u8>, String> {
    crate::shell::hide_console(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let raw = err.lines().last().unwrap_or("").trim().to_string();
        return Err(curl_error_text(out.status.code(), &raw));
    }
    Ok(out.stdout)
}

fn parse_json(bytes: &[u8]) -> Result<serde_json::Value, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("Некорректный ответ сервера: {e}"))
}

/// GET с query-параметрами и заголовками; ответ разбирается как JSON.
pub fn get_json(
    url: &str,
    query: &[(&str, &str)],
    headers: &[(&str, &str)],
    max_time: &str,
) -> Result<serde_json::Value, String> {
    let mut cmd = std::process::Command::new(curl_bin());
    cmd.args(["-sS", "--max-time", max_time, "--connect-timeout", "10", "-G", url]);
    for (k, v) in query {
        cmd.arg("--data-urlencode").arg(format!("{k}={v}"));
    }
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    parse_json(&run(cmd)?)
}

/// POST с произвольными байтами тела; возвращает сырой ответ.
/// Тело пишется во временный файл, чтобы не упираться в ограничения командной строки.
pub fn post_raw(
    url: &str,
    headers: &[(&str, String)],
    content_type: &str,
    data: &[u8],
    max_time: &str,
) -> Result<Vec<u8>, String> {
    let path = temp_path("req");
    std::fs::write(&path, data).map_err(|e| format!("Не удалось подготовить запрос: {e}"))?;
    let mut cmd = std::process::Command::new(curl_bin());
    cmd.args(["-sS", "--max-time", max_time, "--connect-timeout", "10", "-X", "POST"]);
    if !content_type.is_empty() {
        cmd.arg("-H").arg(format!("Content-Type: {content_type}"));
    }
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    cmd.arg("--data-binary").arg(format!("@{}", path.display())).arg(url);
    let res = run(cmd);
    let _ = std::fs::remove_file(&path);
    res
}

/// POST JSON-тела; ответ разбирается как JSON.
pub fn post_json(
    url: &str,
    headers: &[(&str, String)],
    body: &serde_json::Value,
    max_time: &str,
) -> Result<serde_json::Value, String> {
    let text = serde_json::to_vec(body).map_err(|e| e.to_string())?;
    let out = post_raw(url, headers, "application/json", &text, max_time)?;
    parse_json(&out)
}

/// POST multipart/form-data: текстовые поля и один файл.
pub fn post_multipart_json(
    url: &str,
    fields: &[(&str, &str)],
    file_field: &str,
    file_path: &Path,
    max_time: &str,
) -> Result<serde_json::Value, String> {
    let mut cmd = std::process::Command::new(curl_bin());
    cmd.args(["-sS", "--max-time", max_time, "--connect-timeout", "10"]);
    for (k, v) in fields {
        cmd.arg("-F").arg(format!("{k}={v}"));
    }
    if !file_field.is_empty() {
        cmd.arg("-F").arg(format!("{file_field}=@{}", file_path.display()));
    }
    cmd.arg(url);
    parse_json(&run(cmd)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curl_binary_is_available() {
        let bin = curl_bin();
        assert!(Path::new(&bin).is_file() || bin == "curl.exe");
        assert!(now_stamp() > 0);
    }

    #[test]
    fn curl_errors_are_translated_to_russian() {
        let timeout = curl_error_text(Some(28), "curl: (28) Operation timed out after 60006 milliseconds with 0 bytes received");
        assert!(timeout.contains("время ожидания"), "timeout: {timeout}");
        let refused = curl_error_text(Some(7), "curl: (7) Failed to connect to localhost port 11434");
        assert!(refused.contains("подключиться"), "refused: {refused}");
        let unknown = curl_error_text(Some(99), "curl: (99) something odd");
        assert_eq!(unknown, "curl: (99) something odd");
        assert_eq!(curl_error_text(None, ""), "Сетевая ошибка");
    }
}
