//! Автообновление приложения.
//!
//! Проверяет JSON-манифест (`latest.json`) или GitHub API последнего релиза
//! (в том числе приватного репозитория — с токеном доступа), сравнивает версию,
//! скачивает новый `deskpilot.exe`, проверяет SHA-256 и заменяет текущий
//! исполняемый файл через PowerShell-скрипт после выхода приложения.
//! Переустановка не требуется; приложение автоматически перезапускается.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, State};

use crate::data::AppState;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

static APPLYING: AtomicBool = AtomicBool::new(false);

fn curl_bin() -> String {
    let sys = r"C:\Windows\System32\curl.exe";
    if Path::new(sys).is_file() {
        sys.to_string()
    } else {
        "curl.exe".to_string()
    }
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

fn parse_version(v: &str) -> Option<Vec<u64>> {
    let t = v.trim().trim_start_matches(['v', 'V']);
    let core = t.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }
    let parts: Vec<u64> = core
        .split('.')
        .map(|p| p.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.is_empty() || parts.len() > 4 {
        None
    } else {
        Some(parts)
    }
}

fn is_newer(latest: &str, current: &str) -> Result<bool, String> {
    let a = parse_version(latest)
        .ok_or_else(|| format!("Некорректная версия в манифесте обновлений: {latest}"))?;
    let b = parse_version(current).unwrap_or_else(|| vec![0]);
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return Ok(x > y);
        }
    }
    Ok(false)
}

fn valid_feed_url(url: &str) -> bool {
    let u = url.trim();
    u.starts_with("https://")
        || u.starts_with("http://127.0.0.1")
        || u.starts_with("http://localhost")
}

fn github_hint(url: &str, token: &str) -> &'static str {
    if token.trim().is_empty()
        && (url.contains("github.com") || url.contains("githubusercontent.com"))
    {
        " (для приватного репозитория укажите токен GitHub в настройках обновлений)"
    } else {
        ""
    }
}

fn fetch_bytes(
    url: &str,
    token: &str,
    accept: Option<&str>,
    max_time: &str,
) -> Result<Vec<u8>, String> {
    let mut cmd = std::process::Command::new(curl_bin());
    cmd.args([
        "-fsSL",
        "--max-time",
        max_time,
        "--connect-timeout",
        "10",
        "-A",
        "DeskPilot-Updater",
    ]);
    let tok = token.trim();
    if !tok.is_empty() {
        cmd.arg("-H").arg(format!("Authorization: Bearer {tok}"));
    }
    if let Some(acc) = accept {
        cmd.arg("-H").arg(format!("Accept: {acc}"));
    }
    cmd.arg(url);
    crate::shell::hide_console(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let raw = err.lines().last().unwrap_or("").trim();
        let msg = if raw.is_empty() {
            "Не удалось загрузить данные обновления".to_string()
        } else if raw.contains("401") || raw.contains("403") {
            format!("Доступ запрещён ({raw}). Проверьте токен GitHub и права на чтение репозитория")
        } else if raw.contains("404") {
            format!("Ресурс не найден ({raw}){}", github_hint(url, token))
        } else {
            format!("Ошибка загрузки обновления: {raw}{}", github_hint(url, token))
        };
        return Err(msg);
    }
    Ok(out.stdout)
}

fn fetch_json(url: &str, token: &str, accept: Option<&str>) -> Result<Value, String> {
    let body = fetch_bytes(url, token, accept, "25")?;
    serde_json::from_slice::<Value>(&body)
        .map_err(|e| format!("Некорректный JSON манифеста обновлений: {e}"))
}

struct UpdateInfo {
    latest: String,
    notes: String,
    pub_date: String,
    url: String,
    sha256: String,
    /// URL — это API-ассет GitHub (нужен Accept: application/octet-stream).
    api_asset: bool,
}

fn parse_manifest(manifest: &Value) -> Result<(UpdateInfo, bool), String> {
    let latest = manifest
        .get("version")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if latest.is_empty() {
        return Err("В манифесте обновлений не указана версия (version)".into());
    }
    let available = is_newer(&latest, CURRENT_VERSION)?;
    let url_asset = manifest
        .get("url")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let sha256 = manifest
        .get("sha256")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if available {
        if !valid_feed_url(&url_asset) {
            return Err("В манифесте не указан корректный URL файла обновления".into());
        }
        if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("В манифесте отсутствует корректный SHA-256 файла обновления".into());
        }
    }
    Ok((
        UpdateInfo {
            latest,
            notes: manifest
                .get("notes")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            pub_date: manifest
                .get("pub_date")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            url: url_asset,
            sha256,
            api_asset: false,
        },
        available,
    ))
}

/// Поддерживает два формата ответа:
/// 1) напрямую `latest.json` (`version`, `notes`, `url`, `sha256`);
/// 2) GitHub API `GET /repos/{owner}/{repo}/releases/latest` — тогда `latest.json`
///    берётся из ассетов релиза, а `deskpilot.exe` скачивается через API-ассет.
fn check_update_for(url: &str, token: &str) -> Result<(UpdateInfo, bool), String> {
    if !valid_feed_url(url) {
        return Err("Адрес обновлений должен начинаться с https:// (или http://localhost для теста)".into());
    }
    let root = fetch_json(url, token, Some("application/vnd.github+json"))?;
    let is_github_release = root.get("tag_name").is_some() && root.get("assets").is_some();
    if !is_github_release {
        return parse_manifest(&root);
    }

    let assets = root
        .get("assets")
        .and_then(|a| a.as_array())
        .ok_or_else(|| "В ответе GitHub нет списка ассетов релиза".to_string())?;
    let manifest_asset = assets
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("latest.json"))
        .ok_or_else(|| "В последнем релизе GitHub нет ассета latest.json — добавьте его в релиз".to_string())?;
    let manifest_api_url = manifest_asset
        .get("url")
        .and_then(|u| u.as_str())
        .ok_or_else(|| "У ассета latest.json нет URL в GitHub API".to_string())?;
    let manifest = fetch_json(manifest_api_url, token, Some("application/octet-stream"))?;
    let (mut info, available) = parse_manifest(&manifest)?;
    if !available {
        return Ok((info, false));
    }

    // В приватном репозитории надёжнее скачивать exe через API-ассет,
    // а не по публичной ссылке releases/download (она требует авторизации).
    let exe_asset = assets
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some("deskpilot.exe"))
        .ok_or_else(|| "В релизе GitHub нет ассета deskpilot.exe".to_string())?;
    let exe_api_url = exe_asset
        .get("url")
        .and_then(|u| u.as_str())
        .ok_or_else(|| "У ассета deskpilot.exe нет URL в GitHub API".to_string())?;
    info.url = exe_api_url.to_string();
    info.api_asset = true;
    Ok((info, true))
}

fn resolve_feed_url(state: &State<'_, Arc<AppState>>, override_url: Option<String>) -> String {
    match override_url {
        Some(u) if !u.trim().is_empty() => u.trim().to_string(),
        _ => state
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_feed_url
            .trim()
            .to_string(),
    }
}

fn resolve_token(state: &State<'_, Arc<AppState>>, override_token: Option<String>) -> String {
    match override_token {
        Some(t) => t.trim().to_string(),
        None => state
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update_token
            .trim()
            .to_string(),
    }
}

/// Проверка обновлений. Возвращает `available`, версии, заметки и параметры файла.
#[tauri::command]
pub async fn cmd_updater_check(
    state: State<'_, Arc<AppState>>,
    url: Option<String>,
    token: Option<String>,
) -> Result<Value, String> {
    let feed = resolve_feed_url(&state, url);
    if feed.is_empty() {
        return Err("Не задан адрес манифеста обновлений".into());
    }
    let tok = resolve_token(&state, token);
    let feed_for_result = feed.clone();
    let res = tauri::async_runtime::spawn_blocking(move || check_update_for(&feed, &tok))
        .await
        .map_err(|e| format!("Ошибка проверки обновлений: {e}"))??;
    let (info, available) = res;
    Ok(json!({
        "available": available,
        "current_version": CURRENT_VERSION,
        "latest_version": info.latest,
        "notes": info.notes,
        "pub_date": info.pub_date,
        "url": info.url,
        "sha256": info.sha256,
        "feed_url": feed_for_result,
    }))
}

const UPDATE_SCRIPT: &str = r#"param(
  [Parameter(Mandatory=$true)][string]$Target,
  [Parameter(Mandatory=$true)][string]$New,
  [Parameter(Mandatory=$true)][int]$WaitPid
)
$ErrorActionPreference = 'Stop'
for ($i = 0; $i -lt 180; $i++) {
  if (-not (Get-Process -Id $WaitPid -ErrorAction SilentlyContinue)) { break }
  Start-Sleep -Milliseconds 500
}
Start-Sleep -Milliseconds 400
$backup = $Target + '.old'
Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
try {
  Move-Item -LiteralPath $Target -Destination $backup -Force
  Move-Item -LiteralPath $New -Destination $Target -Force
  if (Test-Path -LiteralPath $Target) {
    Start-Process -FilePath $Target -WorkingDirectory (Split-Path -LiteralPath $Target -Parent)
  }
} catch {
  if ((-not (Test-Path -LiteralPath $Target)) -and (Test-Path -LiteralPath $backup)) {
    Move-Item -LiteralPath $backup -Destination $Target -Force -ErrorAction SilentlyContinue
  }
}
Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
"#;

#[cfg(windows)]
fn spawn_updater_script(
    script: &Path,
    target: &Path,
    staged: &Path,
    pid: u32,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-WindowStyle")
        .arg("Hidden")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-File")
        .arg(script)
        .arg("-Target")
        .arg(target)
        .arg("-New")
        .arg(staged)
        .arg("-WaitPid")
        .arg(pid.to_string());
    // CREATE_NO_WINDOW, чтобы окно PowerShell не мелькало при перезапуске.
    cmd.creation_flags(0x08000000);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Не удалось запустить скрипт обновления: {e}"))
}

#[cfg(not(windows))]
fn spawn_updater_script(
    _script: &Path,
    _target: &Path,
    _staged: &Path,
    _pid: u32,
) -> Result<(), String> {
    Err("Автообновление пока поддерживается только в Windows".into())
}

fn download_to_file(
    url: &str,
    dest: &Path,
    token: &str,
    api_asset: bool,
) -> Result<(), String> {
    let mut cmd = std::process::Command::new(curl_bin());
    cmd.args([
        "-fsSL",
        "--max-time",
        "600",
        "--connect-timeout",
        "15",
        "--retry",
        "2",
        "-A",
        "DeskPilot-Updater",
    ]);
    let tok = token.trim();
    if !tok.is_empty() {
        cmd.arg("-H").arg(format!("Authorization: Bearer {tok}"));
    }
    if api_asset {
        cmd.arg("-H").arg("Accept: application/octet-stream");
    }
    cmd.arg("-o").arg(dest).arg(url);
    crate::shell::hide_console(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let raw = err.lines().last().unwrap_or("").trim();
        let msg = if raw.is_empty() {
            "Не удалось скачать файл обновления".to_string()
        } else if raw.contains("401") || raw.contains("403") {
            format!("Доступ запрещён ({raw}). Проверьте токен GitHub и права на чтение репозитория")
        } else if raw.contains("404") {
            format!("Файл обновления не найден ({raw}){}", github_hint(url, token))
        } else {
            format!("Не удалось скачать файл обновления: {raw}")
        };
        return Err(msg);
    }
    Ok(())
}

fn do_install(
    app: &AppHandle,
    data_dir: &str,
    feed_url: &str,
    token: &str,
) -> Result<Value, String> {
    if APPLYING.swap(true, Ordering::SeqCst) {
        return Err("Обновление уже устанавливается".into());
    }
    let result = (|| -> Result<Value, String> {
        let (info, available) = check_update_for(feed_url, token)?;
        if !available {
            return Err(format!(
                "Установлена актуальная версия v{CURRENT_VERSION} — обновление не требуется"
            ));
        }

        let updates = PathBuf::from(data_dir).join("updates");
        std::fs::create_dir_all(&updates)
            .map_err(|e| format!("Не удалось создать папку обновлений: {e}"))?;
        let safe_ver: String = info
            .latest
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect();
        let tmp = updates.join(format!(
            "deskpilot-{}.download.exe",
            if safe_ver.is_empty() { "update" } else { &safe_ver }
        ));
        let _ = std::fs::remove_file(&tmp);

        if let Err(e) = download_to_file(&info.url, &tmp, token, info.api_asset) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }

        let actual = sha256_file(&tmp)?;
        if actual.to_lowercase() != info.sha256 {
            let _ = std::fs::remove_file(&tmp);
            return Err("Проверка SHA-256 не пройдена: файл обновления повреждён или подменён".into());
        }
        let mut magic = [0u8; 2];
        let is_pe = std::fs::File::open(&tmp)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_ok()
            && &magic == b"MZ";
        if !is_pe {
            let _ = std::fs::remove_file(&tmp);
            return Err("Скачанный файл не похож на исполняемый файл Windows".into());
        }

        let target = std::env::current_exe()
            .map_err(|e| format!("Не удалось определить путь приложения: {e}"))?;
        let parent = target
            .parent()
            .ok_or_else(|| "Не удалось определить папку приложения".to_string())?;
        let file_name = target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("deskpilot.exe");
        let staged = parent.join(format!("{file_name}.new"));
        let _ = std::fs::remove_file(&staged);
        std::fs::copy(&tmp, &staged).map_err(|e| {
            format!("Не удалось записать обновление рядом с приложением (нет прав на запись?): {e}")
        })?;
        let _ = std::fs::remove_file(&tmp);

        let script = updates.join("apply-update.ps1");
        std::fs::write(&script, UPDATE_SCRIPT)
            .map_err(|e| format!("Не удалось записать скрипт обновления: {e}"))?;
        let pid = std::process::id();
        if let Err(e) = spawn_updater_script(&script, &target, &staged, pid) {
            let _ = std::fs::remove_file(&staged);
            let _ = std::fs::remove_file(&script);
            return Err(e);
        }

        let app_exit = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            app_exit.exit(0);
        });

        Ok(json!({
            "ok": true,
            "version": info.latest,
            "message": format!("Обновление v{} загружено. Приложение перезапустится автоматически.", info.latest),
        }))
    })();
    if result.is_err() {
        APPLYING.store(false, Ordering::SeqCst);
    }
    result
}

/// Скачать и установить обновление без переустановки. После успешного ответа
/// приложение завершится и автоматически запустится уже новой версией.
#[tauri::command]
pub async fn cmd_updater_install(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: Option<String>,
    token: Option<String>,
) -> Result<Value, String> {
    let data_dir = state.paths.data_directory.clone();
    let feed = resolve_feed_url(&state, url);
    if feed.is_empty() {
        return Err("Не задан адрес манифеста обновлений".into());
    }
    let tok = resolve_token(&state, token);
    let app_for_task = app.clone();
    tauri::async_runtime::spawn_blocking(move || do_install(&app_for_task, &data_dir, &feed, &tok))
        .await
        .map_err(|e| format!("Ошибка установки обновления: {e}"))?
}
