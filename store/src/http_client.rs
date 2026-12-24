use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn curl_bin() -> String {
    let sys = r"C:\Windows\System32\curl.exe";
    if Path::new(sys).is_file() {
        sys.to_string()
    } else {
        "curl.exe".to_string()
    }
}

/// Выполняет HTTP-запрос через системный curl и возвращает `(HTTP status, body)`.
/// Тело передаётся через stdin, чтобы не упираться в ограничения командной строки
/// и не зависеть от кодовой страницы Windows.
pub fn curl_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&str>,
    max_time: &str,
) -> Result<(u16, String), String> {
    let mut cmd = Command::new(curl_bin());
    cmd.args([
        "-sS",
        "--max-time",
        max_time,
        "--connect-timeout",
        "15",
        "-X",
        method,
        "-w",
        "\n%{http_code}",
    ]);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    if body.is_some() {
        cmd.arg("--data-binary").arg("@-");
        cmd.stdin(Stdio::piped());
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.arg(url);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    if let Some(b) = body {
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(b.as_bytes())
                .map_err(|e| format!("Не удалось передать тело запроса: {e}"))?;
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("Ошибка ожидания curl: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let Some(pos) = stdout.rfind('\n') else {
        return Err(format!("Некорректный ответ curl: {stderr}"));
    };
    let (body_part, code_part) = stdout.split_at(pos);
    let code: u16 = code_part.trim().parse().unwrap_or(0);
    if code == 0 {
        return Err(if stderr.is_empty() {
            "curl не смог выполнить запрос".to_string()
        } else {
            format!("curl: {stderr}")
        });
    }
    Ok((code, body_part.to_string()))
}

pub fn curl_json(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&Value>,
    max_time: &str,
) -> Result<(u16, Value), String> {
    let body_str = body.map(|v| v.to_string());
    let mut all_headers = headers.to_vec();
    if body.is_some() && !all_headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
        all_headers.push(("Content-Type".into(), "application/json".into()));
    }
    let (code, text) = curl_request(method, url, &all_headers, body_str.as_deref(), max_time)?;
    let value: Value = if text.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }))
    };
    Ok((code, value))
}

pub fn abs_url(base: &str, url: &str) -> String {
    let u = url.trim();
    if u.starts_with("http://") || u.starts_with("https://") {
        u.to_string()
    } else if u.is_empty() {
        base.trim_end_matches('/').to_string()
    } else if u.starts_with('/') {
        format!("{}{}", base.trim_end_matches('/'), u)
    } else {
        format!("{}/{}", base.trim_end_matches('/'), u)
    }
}
