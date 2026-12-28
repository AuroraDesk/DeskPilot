//! «Мастерская» Aurora Desk — пользовательские обои WallScape и темы/наборы
//! макросов DeskPilot. Пакеты хранятся как обычные файлы, метаданные — в SQLite.
//! Сервер не исполняет загруженный код: новые публикации проходят проверку формата
//! и попадают в каталог только после подтверждения администратором.

use crate::App;
use base64::Engine;
use rand_core::{OsRng, RngCore};
use rusqlite::{params, params_from_iter, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_WALLSCAPE: &str = "wallscape";
pub const APP_DESKPILOT: &str = "deskpilot";
pub const KIND_WALLPAPER: &str = "wallpaper";
pub const KIND_THEME: &str = "theme";
pub const KIND_MACROS: &str = "macros";

const COVER_MAX_BYTES: usize = 2 * 1024 * 1024;
const PRESET_MAX_BYTES: usize = 512 * 1024;
const WEB_BUNDLE_MAX_BYTES: usize = 16 * 1024 * 1024;
const DESKPILOT_THEME_MAX_BYTES: usize = 256 * 1024;
const DESKPILOT_MACROS_MAX_BYTES: usize = 2 * 1024 * 1024;

pub type ApiResult<T> = Result<T, (u16, String)>;

fn bad(msg: impl Into<String>) -> (u16, String) {
    (400, msg.into())
}

fn not_found() -> (u16, String) {
    (404, "Не найдено".into())
}

fn server_error(msg: impl Into<String>) -> (u16, String) {
    (500, msg.into())
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_client(client_id: &str) -> String {
    sha256_hex(format!("aurora-workshop-like:{client_id}").as_bytes())
}

pub fn allowed_kinds(app: &str) -> &'static [&'static str] {
    match app {
        APP_WALLSCAPE => &[KIND_WALLPAPER],
        APP_DESKPILOT => &[KIND_THEME, KIND_MACROS],
        _ => &[],
    }
}

pub fn kind_label(app: &str, kind: &str) -> &'static str {
    match (app, kind) {
        (APP_WALLSCAPE, KIND_WALLPAPER) => "Живые обои",
        (APP_DESKPILOT, KIND_THEME) => "Тема оформления",
        (APP_DESKPILOT, KIND_MACROS) => "Набор макросов",
        _ => "Дополнение",
    }
}

pub fn app_label(app: &str) -> &'static str {
    match app {
        APP_WALLSCAPE => "WallScape",
        APP_DESKPILOT => "DeskPilot",
        _ => "Aurora Desk",
    }
}

const ITEM_COLS: &str = "id, app, kind, title, description, author, tags, version, status, package_file, package_name, package_size, sha256, cover_file, downloads, likes, created_at, updated_at, published_at, manage_hash, moderation_note";

#[derive(Clone, Debug)]
struct Item {
    id: String,
    app: String,
    kind: String,
    title: String,
    description: String,
    author: String,
    tags: Vec<String>,
    version: String,
    status: String,
    package_file: String,
    package_name: String,
    package_size: i64,
    sha256: String,
    cover_file: String,
    downloads: i64,
    likes: i64,
    created_at: i64,
    updated_at: i64,
    published_at: Option<i64>,
    manage_hash: String,
    moderation_note: String,
}

impl Item {
    fn to_json(&self, admin: bool) -> Value {
        let mut obj = json!({
            "id": self.id,
            "app": self.app,
            "app_label": app_label(&self.app),
            "kind": self.kind,
            "kind_label": kind_label(&self.app, &self.kind),
            "title": self.title,
            "description": self.description,
            "author": self.author,
            "tags": self.tags,
            "version": self.version,
            "status": self.status,
            "package_name": self.package_name,
            "package_size": self.package_size,
            "sha256": self.sha256,
            "downloads": self.downloads,
            "likes": self.likes,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "published_at": self.published_at,
            "cover_url": if self.cover_file.is_empty() {
                Value::Null
            } else {
                json!(format!("/api/workshop/items/{}/cover?v={}", self.id, self.updated_at))
            },
            "download_url": format!("/api/workshop/items/{}/download", self.id),
        });
        if admin {
            obj["moderation_note"] = json!(self.moderation_note);
        }
        obj
    }
}

fn row_to_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    let tags_raw: String = row.get(6)?;
    let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();
    Ok(Item {
        id: row.get(0)?,
        app: row.get(1)?,
        kind: row.get(2)?,
        title: row.get(3)?,
        description: row.get(4)?,
        author: row.get(5)?,
        tags,
        version: row.get(7)?,
        status: row.get(8)?,
        package_file: row.get(9)?,
        package_name: row.get(10)?,
        package_size: row.get(11)?,
        sha256: row.get(12)?,
        cover_file: row.get(13)?,
        downloads: row.get(14)?,
        likes: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
        published_at: row.get(18)?,
        manage_hash: row.get(19)?,
        moderation_note: row.get(20)?,
    })
}

fn get_item_by_id(app: &App, id: &str) -> Option<Item> {
    let conn = app.db.lock_conn();
    conn.query_row(
        &format!("SELECT {ITEM_COLS} FROM workshop_items WHERE id = ?1"),
        params![id],
        row_to_item,
    )
    .optional()
    .ok()
    .flatten()
}

fn is_liked(app: &App, item_id: &str, client_hash: &str) -> bool {
    if client_hash.is_empty() {
        return false;
    }
    let conn = app.db.lock_conn();
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM workshop_likes WHERE item_id = ?1 AND client_hash = ?2",
            params![item_id, client_hash],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    found.is_some()
}

/// Возвращает (средняя оценка, число оценок, моя оценка).
fn rating_stats(app: &App, item_id: &str, client_hash: &str) -> (f64, i64, i64) {
    let conn = app.db.lock_conn();
    let (avg, count): (f64, i64) = conn
        .query_row(
            "SELECT COALESCE(AVG(rating), 0), COUNT(*) FROM workshop_ratings WHERE item_id = ?1",
            params![item_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap_or((0.0, 0));
    let mine = if client_hash.is_empty() {
        0
    } else {
        conn.query_row(
            "SELECT rating FROM workshop_ratings WHERE item_id = ?1 AND client_hash = ?2",
            params![item_id, client_hash],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
        .unwrap_or(0)
    };
    ((avg * 100.0).round() / 100.0, count, mine)
}

fn decorate_item(app: &App, item: &Item, client_hash: &str, admin: bool) -> Value {
    let mut v = item.to_json(admin);
    v["liked"] = json!(is_liked(app, &item.id, client_hash));
    let (avg, count, mine) = rating_stats(app, &item.id, client_hash);
    v["rating_avg"] = json!(avg);
    v["rating_count"] = json!(count);
    v["my_rating"] = json!(mine);
    v
}

const REPORT_REASONS: &[&str] = &["spam", "malware", "copyright", "adult", "other"];

fn report_reason_label(code: &str) -> &'static str {
    match code {
        "spam" => "Спам или реклама",
        "malware" => "Вирусы или вредоносный код",
        "copyright" => "Нарушение авторских прав",
        "adult" => "Нежелательный контент",
        "other" => "Другое",
        _ => "Жалоба",
    }
}

fn verify_manage(item: &Item, body: &Value) -> ApiResult<()> {
    let token = body.get("manage_token").and_then(|v| v.as_str()).unwrap_or("").trim();
    if token.is_empty() {
        return Err((403, "Нужен токен управления".into()));
    }
    if item.manage_hash.is_empty() || item.manage_hash != sha256_hex(token.as_bytes()) {
        return Err((403, "Неверный токен управления".into()));
    }
    Ok(())
}

fn clean_text(body: &Value, key: &str, label: &str, min: usize, max: usize, multiline: bool) -> ApiResult<String> {
    let raw = body.get(key).and_then(|v| v.as_str()).unwrap_or("").trim();
    let cleaned: String = raw
        .chars()
        .filter(|c| {
            if *c == '\n' || *c == '\r' || *c == '\t' {
                multiline && *c != '\r'
            } else {
                !c.is_control()
            }
        })
        .take(max)
        .collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.chars().count() < min {
        return Err(bad(format!("Поле «{label}» обязательно (не короче {min} символов)")));
    }
    Ok(cleaned)
}

fn clean_tags(body: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |raw: &str| {
        let tag: String = raw
            .trim()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
            .take(24)
            .collect();
        let tag = tag.trim().to_string();
        if !tag.is_empty() && !out.contains(&tag) && out.len() < 8 {
            out.push(tag);
        }
    };
    match body.get("tags") {
        Some(Value::Array(arr)) => {
            for v in arr {
                if let Some(s) = v.as_str() {
                    push(s);
                }
            }
        }
        Some(Value::String(s)) => {
            for part in s.split(',') {
                push(part);
            }
        }
        _ => {}
    }
    out
}

fn clean_version(body: &Value) -> String {
    let raw = body.get("version").and_then(|v| v.as_str()).unwrap_or("1.0.0").trim();
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
        .take(24)
        .collect();
    if cleaned.is_empty() {
        "1.0.0".into()
    } else {
        cleaned
    }
}

fn sanitize_file_name(raw: &str, fallback: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '<' | '>' | '|' | '?' | '*' | ':'))
        .take(90)
        .collect();
    let cleaned = cleaned.trim_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

fn decode_base64(raw: &str, label: &str) -> ApiResult<Vec<u8>> {
    let payload = raw.split_once(',').map(|(_, b)| b).unwrap_or(raw).trim();
    if payload.is_empty() {
        return Err(bad(format!("Пустой файл: {label}")));
    }
    base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| bad(format!("Некорректные данные {label}: {e}")))
}

fn detect_image(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] {
        return Some(("png", "image/png"));
    }
    if bytes.len() >= 3 && bytes[..3] == [0xff, 0xd8, 0xff] {
        return Some(("jpg", "image/jpeg"));
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("webp", "image/webp"));
    }
    None
}

fn is_hex_color(v: &Value) -> bool {
    let Some(s) = v.as_str() else { return false; };
    let s = s.trim();
    (s.len() == 7 || s.len() == 4)
        && s.starts_with('#')
        && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn number_in_range(obj: &serde_json::Map<String, Value>, key: &str, min: f64, max: f64) -> bool {
    match obj.get(key) {
        None | Some(Value::Null) => true,
        Some(v) => v.as_f64().map(|n| n.is_finite() && n >= min && n <= max).unwrap_or(false),
    }
}

fn validate_wallscape_package(bytes: &[u8]) -> ApiResult<&'static str> {
    if bytes.len() > WEB_BUNDLE_MAX_BYTES {
        return Err(bad("Пакет WallScape больше 16 МБ"));
    }
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|_| bad("Пакет WallScape должен быть JSON-файлом .wsw"))?;
    let obj = value.as_object().ok_or_else(|| bad("Некорректный пакет WallScape"))?;
    let format = obj.get("format").and_then(|v| v.as_str()).unwrap_or("");
    match format {
        "wallscape.wallpaper/1" => {
            if bytes.len() > PRESET_MAX_BYTES {
                return Err(bad("Пресет обоев больше 512 КБ"));
            }
            if obj.get("kind").and_then(|v| v.as_str()).unwrap_or("") != "preset" {
                return Err(bad("В пакете WallScape должен быть kind = preset"));
            }
            let preset = obj
                .get("preset")
                .and_then(|v| v.as_object())
                .ok_or_else(|| bad("В пакете WallScape нет объекта preset"))?;
            let effect = preset.get("effect").and_then(|v| v.as_str()).unwrap_or("");
            let allowed = [
                "aurora", "blobs", "stars", "particles", "waves", "rain", "matrix",
            ];
            if !allowed.contains(&effect) {
                return Err(bad("Неизвестный эффект обоев в preset.effect"));
            }
            for key in ["bg", "c1", "c2", "c3"] {
                if !preset.get(key).map(is_hex_color).unwrap_or(false) {
                    return Err(bad(format!("Цвет preset.{key} должен быть в формате #RRGGBB")));
                }
            }
            for (key, min, max) in [
                ("speed", 0.25, 3.0),
                ("density", 0.3, 2.0),
                ("glow", 0.0, 1.0),
                ("opacity", 0.0, 1.0),
            ] {
                if !number_in_range(preset, key, min, max) {
                    return Err(bad(format!("Параметр preset.{key} вне допустимого диапазона")));
                }
            }
            for (key, max) in [("text", 120usize), ("subtext", 200usize)] {
                match preset.get(key) {
                    None | Some(Value::Null) => {}
                    Some(Value::String(s)) if s.chars().count() <= max => {}
                    _ => return Err(bad(format!("Параметр preset.{key} слишком длинный"))),
                }
            }
            if let Some(align) = preset.get("align") {
                if !matches!(align.as_str(), None | Some("left") | Some("center") | Some("right")) {
                    return Err(bad("preset.align должен быть left, center или right"));
                }
            }
            Ok("wallscape.wallpaper/1")
        }
        "wallscape.web/1" => {
            let files = obj
                .get("files")
                .and_then(|v| v.as_object())
                .ok_or_else(|| bad("В веб-обоях нет объекта files"))?;
            if files.is_empty() || files.len() > 64 {
                return Err(bad("В веб-обоях должно быть от 1 до 64 файлов"));
            }
            let mut total = 0usize;
            for (name, content) in files {
                if name.is_empty() || name.len() > 120 || name.contains('\\') || name.contains(':') {
                    return Err(bad("Недопустимое имя файла в веб-обоях"));
                }
                let lower_name = name.to_ascii_lowercase();
                if [".exe", ".dll", ".bat", ".cmd", ".ps1", ".sh", ".command", ".app", ".dmg", ".pkg", ".scr", ".vbs", ".jar", ".msi"]
                    .iter()
                    .any(|ext| lower_name.ends_with(ext))
                {
                    return Err(bad("В веб-обоях нельзя размещать исполняемые файлы"));
                }
                let path = std::path::Path::new(name);
                if path.is_absolute()
                    || path
                        .components()
                        .any(|c| !matches!(c, std::path::Component::Normal(_)))
                {
                    return Err(bad("Файлы веб-обоев должны лежать внутри папки"));
                }
                let Some(text) = content.as_str() else {
                    return Err(bad(format!("Файл {name} должен быть текстовым")));
                };
                total += text.len();
                if total > WEB_BUNDLE_MAX_BYTES {
                    return Err(bad("Веб-обои больше 16 МБ"));
                }
            }
            if !files.contains_key("index.html") {
                return Err(bad("В веб-обоях нет index.html"));
            }
            Ok("wallscape.web/1")
        }
        _ => Err(bad("Неизвестный формат пакета WallScape (ожидается wallscape.wallpaper/1 или wallscape.web/1)")),
    }
}

fn validate_deskpilot_package(kind: &str, bytes: &[u8]) -> ApiResult<&'static str> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|_| bad("Пакет DeskPilot должен быть корректным JSON"))?;
    let obj = value.as_object().ok_or_else(|| bad("Некорректный пакет DeskPilot"))?;
    if obj.get("format").and_then(|v| v.as_str()).unwrap_or("") != "deskpilot.package/1" {
        return Err(bad("Ожидается format = deskpilot.package/1"));
    }
    let pkg_kind = obj.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    if pkg_kind != kind {
        return Err(bad("Тип пакета не совпадает с выбранным разделом"));
    }
    match kind {
        KIND_THEME => {
            if bytes.len() > DESKPILOT_THEME_MAX_BYTES {
                return Err(bad("Пакет темы больше 256 КБ"));
            }
            if !obj.get("theme").map(|v| v.is_object()).unwrap_or(false) {
                return Err(bad("В пакете темы нет объекта theme"));
            }
            Ok("deskpilot.package/1")
        }
        KIND_MACROS => {
            if bytes.len() > DESKPILOT_MACROS_MAX_BYTES {
                return Err(bad("Набор макросов больше 2 МБ"));
            }
            let macros = obj
                .get("macros")
                .and_then(|v| v.as_array())
                .ok_or_else(|| bad("В пакете макросов нет массива macros"))?;
            if macros.is_empty() || macros.len() > 200 {
                return Err(bad("В наборе должно быть от 1 до 200 макросов"));
            }
            if macros.iter().any(|m| !m.is_object()) {
                return Err(bad("Каждый макрос должен быть объектом"));
            }
            Ok("deskpilot.package/1")
        }
        _ => Err(bad("Неизвестный тип дополнения DeskPilot")),
    }
}

fn validate_package(app: &str, kind: &str, bytes: &[u8]) -> ApiResult<&'static str> {
    if !allowed_kinds(app).contains(&kind) {
        return Err(bad("Неизвестное приложение или тип дополнения"));
    }
    match app {
        APP_WALLSCAPE => validate_wallscape_package(bytes),
        APP_DESKPILOT => validate_deskpilot_package(kind, bytes),
        _ => Err(bad("Неизвестное приложение")),
    }
}

pub fn list_items(
    app: &App,
    app_filter: &str,
    kind_filter: &str,
    q: &str,
    sort: &str,
    limit: i64,
    offset: i64,
    client_id: &str,
) -> ApiResult<Value> {
    let app_filter = app_filter.trim().to_lowercase();
    let kind_filter = kind_filter.trim().to_lowercase();
    if !app_filter.is_empty() && !matches!(app_filter.as_str(), APP_WALLSCAPE | APP_DESKPILOT) {
        return Err(bad("Неизвестное приложение"));
    }
    if !kind_filter.is_empty() && !matches!(kind_filter.as_str(), KIND_WALLPAPER | KIND_THEME | KIND_MACROS) {
        return Err(bad("Неизвестный тип"));
    }
    let limit = limit.clamp(1, 60);
    let offset = offset.clamp(0, 100_000);
    let q_trim = q.trim();
    let mut where_sql = String::from("status = 'approved'");
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    if !app_filter.is_empty() {
        where_sql.push_str(" AND app = ?");
        args.push(app_filter.clone().into());
    }
    if !kind_filter.is_empty() {
        where_sql.push_str(" AND kind = ?");
        args.push(kind_filter.clone().into());
    }
    if !q_trim.is_empty() {
        where_sql.push_str(" AND (title LIKE ? OR description LIKE ? OR author LIKE ? OR tags LIKE ?)");
        let like = format!("%{}%", q_trim.chars().take(80).collect::<String>());
        for _ in 0..4 {
            args.push(like.clone().into());
        }
    }
    let order = match sort.trim().to_lowercase().as_str() {
        "popular" => "(downloads + likes * 2) DESC, published_at DESC",
        "likes" => "likes DESC, published_at DESC",
        "downloads" => "downloads DESC, published_at DESC",
        _ => "COALESCE(published_at, created_at) DESC, rowid DESC",
    };
    let conn = app.db.lock_conn();
    let total: i64 = conn
        .query_row(
            &format!("SELECT COUNT(*) FROM workshop_items WHERE {where_sql}"),
            params_from_iter(args.iter()),
            |r| r.get(0),
        )
        .unwrap_or(0);
    let sql = format!(
        "SELECT {ITEM_COLS} FROM workshop_items WHERE {where_sql} ORDER BY {order} LIMIT ? OFFSET ?"
    );
    let mut qargs = args.clone();
    qargs.push(limit.into());
    qargs.push(offset.into());
    let mut items: Vec<Item> = Vec::new();
    if let Ok(mut stmt) = conn.prepare(&sql) {
        if let Ok(rows) = stmt.query_map(params_from_iter(qargs.iter()), row_to_item) {
            items = rows.flatten().collect();
        }
    }
    drop(conn);
    let client_hash = if client_id.trim().is_empty() { String::new() } else { hash_client(client_id.trim()) };
    let json_items: Vec<Value> = items
        .iter()
        .map(|item| decorate_item(app, item, &client_hash, false))
        .collect();
    Ok(json!({
        "items": json_items,
        "total": total,
        "limit": limit,
        "offset": offset,
        "apps": [
            {"id": APP_WALLSCAPE, "label": "WallScape", "description": "Живые обои для рабочего стола macOS"},
            {"id": APP_DESKPILOT, "label": "DeskPilot", "description": "Темы оформления и наборы макросов для Windows"}
        ],
        "kinds": [
            {"id": KIND_WALLPAPER, "label": "Обои WallScape", "app": APP_WALLSCAPE},
            {"id": KIND_THEME, "label": "Темы DeskPilot", "app": APP_DESKPILOT},
            {"id": KIND_MACROS, "label": "Макросы DeskPilot", "app": APP_DESKPILOT}
        ]
    }))
}

pub fn get_item(app: &App, id: &str, client_id: &str) -> ApiResult<Value> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.status != "approved" {
        return Err(not_found());
    }
    let client_hash = if client_id.trim().is_empty() { String::new() } else { hash_client(client_id.trim()) };
    Ok(json!({"item": decorate_item(app, &item, &client_hash, false)}))
}

pub fn get_status(app: &App, id: &str, token: &str) -> ApiResult<Value> {
    let token = token.trim();
    if token.is_empty() {
        return Err((403, "Нужен токен управления".into()));
    }
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.manage_hash.is_empty() || item.manage_hash != sha256_hex(token.as_bytes()) {
        return Err((403, "Неверный токен управления".into()));
    }
    Ok(json!({"item": item.to_json(true)}))
}

pub fn toggle_like(app: &App, id: &str, client_id: &str) -> ApiResult<Value> {
    let client_id = client_id.trim();
    if client_id.len() < 6 || client_id.len() > 128 {
        return Err(bad("Некорректный идентификатор устройства"));
    }
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.status != "approved" {
        return Err(not_found());
    }
    let client_hash = hash_client(client_id);
    let conn = app.db.lock_conn();
    let existing: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM workshop_likes WHERE item_id = ?1 AND client_hash = ?2",
            params![id, client_hash],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    let liked = if existing.is_some() {
        conn.execute(
            "DELETE FROM workshop_likes WHERE item_id = ?1 AND client_hash = ?2",
            params![id, client_hash],
        )
        .map_err(|e| server_error(format!("Ошибка лайка: {e}")))?;
        conn.execute(
            "UPDATE workshop_items SET likes = MAX(0, likes - 1) WHERE id = ?1",
            params![id],
        )
        .map_err(|e| server_error(format!("Ошибка счётчика: {e}")))?;
        false
    } else {
        conn.execute(
            "INSERT INTO workshop_likes (item_id, client_hash, created_at) VALUES (?1, ?2, ?3)",
            params![id, client_hash, now_secs()],
        )
        .map_err(|e| server_error(format!("Ошибка лайка: {e}")))?;
        conn.execute(
            "UPDATE workshop_items SET likes = likes + 1 WHERE id = ?1",
            params![id],
        )
        .map_err(|e| server_error(format!("Ошибка счётчика: {e}")))?;
        true
    };
    let likes: i64 = conn
        .query_row("SELECT likes FROM workshop_items WHERE id = ?1", params![id], |r| r.get(0))
        .unwrap_or(0);
    Ok(json!({"likes": likes, "liked": liked}))
}

pub fn download_package(app: &App, id: &str) -> ApiResult<(Vec<u8>, String)> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.status != "approved" {
        return Err(not_found());
    }
    let path = app.cfg.workshop_dir.join(&item.id).join(&item.package_file);
    let bytes = fs::read(&path).map_err(|_| server_error("Файл пакета не найден на сервере"))?;
    {
        let conn = app.db.lock_conn();
        let _ = conn.execute(
            "UPDATE workshop_items SET downloads = downloads + 1 WHERE id = ?1",
            params![id],
        );
    }
    Ok((bytes, item.package_name))
}

pub fn admin_download_package(app: &App, id: &str) -> ApiResult<(Vec<u8>, String)> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    let path = app.cfg.workshop_dir.join(&item.id).join(&item.package_file);
    let bytes = fs::read(&path).map_err(|_| server_error("Файл пакета не найден на сервере"))?;
    Ok((bytes, item.package_name))
}

pub fn cover_file(app: &App, id: &str) -> ApiResult<(Vec<u8>, &'static str)> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.cover_file.is_empty() {
        return Err(not_found());
    }
    let path = app.cfg.workshop_dir.join(&item.id).join(&item.cover_file);
    let bytes = fs::read(&path).map_err(|_| not_found())?;
    let mime = if item.cover_file.ends_with(".png") {
        "image/png"
    } else if item.cover_file.ends_with(".webp") {
        "image/webp"
    } else {
        "image/jpeg"
    };
    Ok((bytes, mime))
}

pub fn admin_list(app: &App, status: &str) -> ApiResult<Value> {
    let status = status.trim().to_lowercase();
    let conn = app.db.lock_conn();
    let mut items: Vec<Item> = Vec::new();
    if status.is_empty() || status == "all" {
        if let Ok(mut stmt) = conn.prepare(&format!(
            "SELECT {ITEM_COLS} FROM workshop_items ORDER BY created_at DESC LIMIT 300"
        )) {
            if let Ok(rows) = stmt.query_map([], row_to_item) {
                items = rows.flatten().collect();
            }
        }
    } else if let Ok(mut stmt) = conn.prepare(&format!(
        "SELECT {ITEM_COLS} FROM workshop_items WHERE status = ?1 ORDER BY created_at DESC LIMIT 300"
    )) {
        if let Ok(rows) = stmt.query_map(params![status], row_to_item) {
            items = rows.flatten().collect();
        }
    }
    let json_items: Vec<Value> = items.iter().map(|i| i.to_json(true)).collect();
    Ok(json!({"items": json_items}))
}

pub fn admin_moderate(app: &App, id: &str, decision: &str, reason: &str) -> ApiResult<Value> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    let now = now_secs();
    let conn = app.db.lock_conn();
    match decision {
        "approve" => {
            conn.execute(
                "UPDATE workshop_items SET status = 'approved', published_at = COALESCE(published_at, ?2), updated_at = ?2, moderation_note = '' WHERE id = ?1",
                params![id, now],
            )
            .map_err(|e| server_error(format!("Не удалось одобрить публикацию: {e}")))?;
        }
        "reject" => {
            let note: String = reason
                .trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(500)
                .collect();
            conn.execute(
                "UPDATE workshop_items SET status = 'rejected', updated_at = ?2, moderation_note = ?3 WHERE id = ?1",
                params![id, now, note],
            )
            .map_err(|e| server_error(format!("Не удалось отклонить публикацию: {e}")))?;
        }
        _ => return Err(bad("Неизвестное действие модерации")),
    }
    drop(conn);
    let _ = item;
    let updated = get_item_by_id(app, id).ok_or_else(not_found)?;
    Ok(json!({"ok": true, "item": updated.to_json(true)}))
}

pub fn update_own(app: &App, id: &str, body: &Value) -> ApiResult<Value> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.status == "deleted" {
        return Err(not_found());
    }
    verify_manage(&item, body)?;
    if body.get("license_accepted").and_then(|v| v.as_bool()).unwrap_or(false) != true {
        return Err(bad("Подтвердите авторство и согласие с правилами публикации"));
    }
    let title = clean_text(body, "title", "Название", 3, 80, false)?;
    let description = clean_text(body, "description", "Описание", 0, 4000, true)?;
    let author = if body.get("author").is_some() {
        clean_text(body, "author", "Автор", 2, 60, false)?
    } else {
        item.author.clone()
    };
    let tags = clean_tags(body);
    let version = clean_version(body);
    let max_bytes = (app.cfg.workshop_max_mb as usize).saturating_mul(1024 * 1024);

    let mut package_file = item.package_file.clone();
    let mut package_name = item.package_name.clone();
    let mut package_size = item.package_size;
    let mut sha256 = item.sha256.clone();
    let mut new_package: Option<(String, Vec<u8>)> = None;
    if let Some(raw) = body.get("package_base64").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        let bytes = decode_base64(raw, "пакета")?;
        if bytes.is_empty() {
            return Err(bad("Файл пакета пустой"));
        }
        if bytes.len() > max_bytes {
            return Err((413, format!("Пакет больше {} МБ", app.cfg.workshop_max_mb)));
        }
        validate_package(&item.app, &item.kind, &bytes)?;
        let (ext, fallback_name) = if item.app == APP_WALLSCAPE {
            (".wsw", "wallpaper.wsw")
        } else {
            (".json", "package.json")
        };
        let mut name = sanitize_file_name(
            body.get("package_name").and_then(|v| v.as_str()).unwrap_or(""),
            fallback_name,
        );
        if !name.to_lowercase().ends_with(ext) {
            name.push_str(ext);
        }
        package_file = format!("package{ext}");
        package_name = name;
        package_size = bytes.len() as i64;
        sha256 = sha256_hex(&bytes);
        new_package = Some((package_file.clone(), bytes));
    }

    let mut cover_file = item.cover_file.clone();
    let mut remove_cover = body.get("remove_cover").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut new_cover: Option<(String, Vec<u8>)> = None;
    if let Some(raw) = body.get("cover_base64").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        let bytes = decode_base64(raw, "обложки")?;
        if bytes.len() > COVER_MAX_BYTES {
            return Err(bad("Обложка больше 2 МБ"));
        }
        let (img_ext, _) = detect_image(&bytes)
            .ok_or_else(|| bad("Обложка должна быть PNG, JPEG или WebP"))?;
        cover_file = format!("cover.{img_ext}");
        new_cover = Some((cover_file.clone(), bytes));
        remove_cover = false;
    }

    let dir = app.cfg.workshop_dir.join(&item.id);
    if fs::create_dir_all(&dir).is_err() {
        return Err(server_error("Не удалось подготовить папку публикации"));
    }
    if let Some((file, bytes)) = &new_package {
        fs::write(dir.join(file), bytes).map_err(|e| server_error(format!("Не удалось сохранить пакет: {e}")))?;
    }
    if remove_cover {
        if !item.cover_file.is_empty() {
            let _ = fs::remove_file(dir.join(&item.cover_file));
        }
        cover_file.clear();
    } else if let Some((file, bytes)) = &new_cover {
        fs::write(dir.join(file), bytes).map_err(|e| server_error(format!("Не удалось сохранить обложку: {e}")))?;
        if !item.cover_file.is_empty() && item.cover_file != *file {
            let _ = fs::remove_file(dir.join(&item.cover_file));
        }
    }

    let now = now_secs();
    let status = if app.cfg.workshop_auto_approve { "approved" } else { "pending" };
    let tags_json = serde_json::to_string(&tags).unwrap_or_else(|_| "[]".into());
    {
        let conn = app.db.lock_conn();
        conn.execute(
            "UPDATE workshop_items SET title=?2, description=?3, author=?4, tags=?5, version=?6, status=?7, package_file=?8, package_name=?9, package_size=?10, sha256=?11, cover_file=?12, updated_at=?13, moderation_note='' WHERE id=?1",
            params![id, title, description, author, tags_json, version, status, package_file, package_name, package_size, sha256, cover_file, now],
        )
        .map_err(|e| server_error(format!("Не удалось обновить публикацию: {e}")))?;
    }
    let updated = get_item_by_id(app, id).ok_or_else(not_found)?;
    let token = body.get("manage_token").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    Ok(json!({
        "ok": true,
        "id": id,
        "status": status,
        "manage_token": token,
        "item": decorate_item(app, &updated, "", true),
    }))
}

pub fn delete_own(app: &App, id: &str, body: &Value) -> ApiResult<Value> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    verify_manage(&item, body)?;
    let now = now_secs();
    {
        let conn = app.db.lock_conn();
        conn.execute(
            "UPDATE workshop_items SET status='deleted', updated_at=?2, package_file='', cover_file='', moderation_note='Удалено автором' WHERE id=?1",
            params![id, now],
        )
        .map_err(|e| server_error(format!("Не удалось удалить публикацию: {e}")))?;
        let _ = conn.execute(
            "UPDATE workshop_reports SET status='removed', resolved_at=?2 WHERE item_id=?1 AND status='open'",
            params![id, now],
        );
    }
    let _ = fs::remove_dir_all(app.cfg.workshop_dir.join(id));
    Ok(json!({"ok": true, "id": id, "status": "deleted"}))
}

pub fn rate_item(app: &App, id: &str, client_id: &str, rating: i64) -> ApiResult<Value> {
    let client_id = client_id.trim();
    if client_id.len() < 6 || client_id.len() > 128 {
        return Err(bad("Некорректный идентификатор устройства"));
    }
    if !(1..=5).contains(&rating) {
        return Err(bad("Оценка должна быть от 1 до 5"));
    }
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.status != "approved" {
        return Err(not_found());
    }
    let client_hash = hash_client(client_id);
    let now = now_secs();
    {
        let conn = app.db.lock_conn();
        conn.execute(
            "INSERT INTO workshop_ratings (item_id, client_hash, rating, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(item_id, client_hash) DO UPDATE SET rating=excluded.rating, updated_at=excluded.updated_at",
            params![id, client_hash, rating, now],
        )
        .map_err(|e| server_error(format!("Не удалось сохранить оценку: {e}")))?;
    }
    let (avg, count, mine) = rating_stats(app, id, &client_hash);
    Ok(json!({"ok": true, "rating_avg": avg, "rating_count": count, "my_rating": mine}))
}

pub fn report_item(app: &App, id: &str, client_id: &str, reason: &str, details: &str) -> ApiResult<Value> {
    let item = get_item_by_id(app, id).ok_or_else(not_found)?;
    if item.status != "approved" {
        return Err(not_found());
    }
    let reason = reason.trim().to_lowercase();
    if !REPORT_REASONS.contains(&reason.as_str()) {
        return Err(bad("Выберите причину жалобы"));
    }
    let details: String = details
        .trim()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(1000)
        .collect();
    let client_id = client_id.trim();
    if client_id.len() > 128 {
        return Err(bad("Некорректный идентификатор устройства"));
    }
    let reporter_hash = if client_id.len() < 6 { String::new() } else { hash_client(client_id) };
    if !reporter_hash.is_empty() {
        let conn = app.db.lock_conn();
        let dup: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM workshop_reports WHERE item_id = ?1 AND reporter_hash = ?2 AND reason = ?3 AND status = 'open'",
                params![id, reporter_hash, reason],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        if dup.is_some() {
            return Ok(json!({"ok": true, "duplicate": true, "message": "Жалоба на эту работу уже отправлена и находится на рассмотрении"}));
        }
    }
    let now = now_secs();
    let report_id = format!("rep-{}-{}", now, random_hex(4));
    {
        let conn = app.db.lock_conn();
        conn.execute(
            "INSERT INTO workshop_reports (id, item_id, reason, details, reporter_hash, status, created_at) VALUES (?1, ?2, ?3, ?4, ?5, 'open', ?6)",
            params![report_id, id, reason, details, reporter_hash, now],
        )
        .map_err(|e| server_error(format!("Не удалось сохранить жалобу: {e}")))?;
    }
    Ok(json!({"ok": true, "report_id": report_id}))
}

pub fn admin_list_reports(app: &App, status: &str) -> ApiResult<Value> {
    let status = status.trim().to_lowercase();
    let filter = if status.is_empty() || status == "all" { "" } else { status.as_str() };
    let conn = app.db.lock_conn();
    let mut out: Vec<Value> = Vec::new();
    let sql = "SELECT r.id, r.item_id, r.reason, r.details, r.reporter_hash, r.status, r.created_at, r.resolved_at, COALESCE(i.title, ''), COALESCE(i.app, ''), COALESCE(i.kind, ''), COALESCE(i.status, '') FROM workshop_reports r LEFT JOIN workshop_items i ON i.id = r.item_id WHERE (?1 = '' OR r.status = ?1) ORDER BY r.created_at DESC LIMIT 300";
    if let Ok(mut stmt) = conn.prepare(sql) {
        if let Ok(rows) = stmt.query_map(params![filter], |row: &rusqlite::Row<'_>| -> rusqlite::Result<Value> {
            let reason: String = row.get(2)?;
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "item_id": row.get::<_, String>(1)?,
                "reason": reason,
                "reason_label": report_reason_label(&reason),
                "details": row.get::<_, String>(3)?,
                "reporter_hash": row.get::<_, String>(4)?,
                "status": row.get::<_, String>(5)?,
                "created_at": row.get::<_, i64>(6)?,
                "resolved_at": row.get::<_, Option<i64>>(7)?,
                "item_title": row.get::<_, String>(8)?,
                "app": row.get::<_, String>(9)?,
                "kind": row.get::<_, String>(10)?,
                "item_status": row.get::<_, String>(11)?,
            }))
        }) {
            out = rows.flatten().collect();
        }
    }
    Ok(json!({"items": out}))
}

pub fn admin_resolve_report(app: &App, report_id: &str, action: &str) -> ApiResult<Value> {
    let item_id: Option<String> = {
        let conn = app.db.lock_conn();
        conn.query_row(
            "SELECT item_id FROM workshop_reports WHERE id = ?1",
            params![report_id],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
    };
    let Some(item_id) = item_id else {
        return Err(not_found());
    };
    let now = now_secs();
    {
        let conn = app.db.lock_conn();
        match action {
            "dismiss" => {
                conn.execute(
                    "UPDATE workshop_reports SET status='dismissed', resolved_at=?2 WHERE id=?1 AND status='open'",
                    params![report_id, now],
                )
                .map_err(|e| server_error(format!("Не удалось закрыть жалобу: {e}")))?;
            }
            "remove" => {
                conn.execute(
                    "UPDATE workshop_items SET status='rejected', updated_at=?2, moderation_note='Скрыто по жалобе сообщества' WHERE id=?1",
                    params![item_id, now],
                )
                .map_err(|e| server_error(format!("Не удалось скрыть работу: {e}")))?;
                conn.execute(
                    "UPDATE workshop_reports SET status='removed', resolved_at=?2 WHERE item_id=?1 AND status='open'",
                    params![item_id, now],
                )
                .map_err(|e| server_error(format!("Не удалось обновить жалобы: {e}")))?;
            }
            _ => return Err(bad("Неизвестное действие по жалобе")),
        }
    }
    Ok(json!({"ok": true, "action": action, "item_id": item_id}))
}

pub fn publish(app: &App, body: &Value) -> ApiResult<Value> {
    let app_id = body.get("app").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    let kind = body.get("kind").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    if !matches!(app_id.as_str(), APP_WALLSCAPE | APP_DESKPILOT) || !allowed_kinds(&app_id).contains(&kind.as_str()) {
        return Err(bad("Выберите приложение и допустимый тип публикации"));
    }
    if body.get("license_accepted").and_then(|v| v.as_bool()).unwrap_or(false) != true {
        return Err(bad("Нужно подтвердить, что вы автор работы и согласны с правилами публикации"));
    }
    let title = clean_text(body, "title", "Название", 3, 80, false)?;
    let description = clean_text(body, "description", "Описание", 0, 4000, true)?;
    let author = clean_text(body, "author", "Автор", 2, 60, false)?;
    let tags = clean_tags(body);
    let version = clean_version(body);

    let package_raw = body
        .get("package_base64")
        .and_then(|v| v.as_str())
        .ok_or_else(|| bad("Прикрепите файл пакета"))?;
    let package_bytes = decode_base64(package_raw, "пакета")?;
    let max_bytes = (app.cfg.workshop_max_mb as usize).saturating_mul(1024 * 1024);
    if package_bytes.is_empty() {
        return Err(bad("Файл пакета пустой"));
    }
    if package_bytes.len() > max_bytes {
        return Err((413, format!("Пакет больше {} МБ", app.cfg.workshop_max_mb)));
    }
    validate_package(&app_id, &kind, &package_bytes)?;

    let (ext, fallback_name) = if app_id == APP_WALLSCAPE {
        (".wsw", "wallpaper.wsw")
    } else {
        (".json", "package.json")
    };
    let mut package_name = sanitize_file_name(
        body.get("package_name").and_then(|v| v.as_str()).unwrap_or(""),
        fallback_name,
    );
    if !package_name.to_lowercase().ends_with(ext) {
        package_name.push_str(ext);
    }

    let cover = match body.get("cover_base64").and_then(|v| v.as_str()) {
        Some(raw) if !raw.trim().is_empty() => {
            let bytes = decode_base64(raw, "обложки")?;
            if bytes.len() > COVER_MAX_BYTES {
                return Err(bad("Обложка больше 2 МБ"));
            }
            let (img_ext, img_mime) = detect_image(&bytes)
                .ok_or_else(|| bad("Обложка должна быть PNG, JPEG или WebP"))?;
            Some((bytes, img_ext, img_mime))
        }
        _ => None,
    };
    let _ = cover.as_ref().map(|c| c.2);

    let now = now_secs();
    let id = format!("{}-{}-{}", app_id, now, &random_hex(4));
    let status = if app.cfg.workshop_auto_approve { "approved" } else { "pending" };
    let published_at: Option<i64> = if status == "approved" { Some(now) } else { None };
    let manage_token = random_hex(24);
    let manage_hash = sha256_hex(manage_token.as_bytes());
    let sha256 = sha256_hex(&package_bytes);
    let package_file = format!("package{ext}");

    let dir = app.cfg.workshop_dir.join(&id);
    if let Err(e) = fs::create_dir_all(&dir) {
        return Err(server_error(format!("Не удалось создать папку публикации: {e}")));
    }
    let cleanup = |dir: &PathBuf| {
        let _ = fs::remove_dir_all(dir);
    };
    if let Err(e) = fs::write(dir.join(&package_file), &package_bytes) {
        cleanup(&dir);
        return Err(server_error(format!("Не удалось сохранить пакет: {e}")));
    }
    let mut cover_file = String::new();
    if let Some((bytes, img_ext, _)) = &cover {
        cover_file = format!("cover.{img_ext}");
        if let Err(e) = fs::write(dir.join(&cover_file), bytes) {
            cleanup(&dir);
            return Err(server_error(format!("Не удалось сохранить обложку: {e}")));
        }
    }
    let tags_json = serde_json::to_string(&tags).unwrap_or_else(|_| "[]".into());
    let insert_result = {
        let conn = app.db.lock_conn();
        conn.execute(
            "INSERT INTO workshop_items (id, app, kind, title, description, author, tags, version, status, package_file, package_name, package_size, sha256, cover_file, downloads, likes, created_at, updated_at, published_at, manage_hash, moderation_note)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,0,0,?15,?15,?16,?17,'')",
            params![
                id, app_id, kind, title, description, author, tags_json, version, status,
                package_file, package_name, package_bytes.len() as i64, sha256, cover_file,
                now, published_at, manage_hash
            ],
        )
    };
    if let Err(e) = insert_result {
        cleanup(&dir);
        return Err(server_error(format!("Не удалось сохранить публикацию: {e}")));
    }
    let item = get_item_by_id(app, &id).ok_or_else(|| server_error("Публикация сохранена, но не найдена в БД"))?;
    Ok(json!({
        "ok": true,
        "id": id,
        "status": status,
        "manage_token": manage_token,
        "moderated": status == "approved",
        "item": item.to_json(true),
    }))
}

/// Добавляет два примера в пустую мастерскую, чтобы каталог не был пустым при первом запуске.
pub fn seed_examples(app: &App) {
    let count: i64 = {
        let conn = app.db.lock_conn();
        conn.query_row("SELECT COUNT(*) FROM workshop_items", [], |r| r.get(0))
            .unwrap_or(0)
    };
    if count > 0 {
        return;
    }
    let now = now_secs();
    let seeds: Vec<(&str, &str, &str, &str, &str, &str, Vec<&str>, &str, &str, Value)> = vec![
        (
            "seed-wallscape-aurora",
            APP_WALLSCAPE,
            KIND_WALLPAPER,
            "Северное сияние · Студия",
            "Готовый пресет из студии WallScape: бирюзовые и фиолетовые ленты на ночном фоне. Установите и настройте скорость и плотность в приложении.",
            "Aurora Desk",
            vec!["неон", "космос", "градиент"],
            "1.0.0",
            "wallpaper.wsw",
            json!({
                "format": "wallscape.wallpaper/1",
                "kind": "preset",
                "name": "Северное сияние · Студия",
                "author": "Aurora Desk",
                "version": "1.0.0",
                "preset": {
                    "effect": "aurora",
                    "bg": "#050816",
                    "c1": "#2ee6c5",
                    "c2": "#7c3aed",
                    "c3": "#f472b6",
                    "speed": 1.0,
                    "density": 1.0,
                    "glow": 0.75,
                    "text": "",
                    "subtext": "",
                    "align": "center",
                    "opacity": 1.0
                }
            }),
        ),
        (
            "seed-deskpilot-teal",
            APP_DESKPILOT,
            KIND_THEME,
            "Тёмная бирюза",
            "Спокойная тёмная тема DeskPilot с бирюзовым акцентом и мягким голубым градиентом. Устанавливается одной кнопкой.",
            "Aurora Desk",
            vec!["тема", "тёмная", "бирюза"],
            "1.0.0",
            "dark-teal-deskpilot.json",
            json!({
                "format": "deskpilot.package/1",
                "kind": "theme",
                "name": "Тёмная бирюза",
                "version": "1.0.0",
                "theme": {
                    "theme": "Dark",
                    "accent": "teal",
                    "accent_color": "#2dd4bf",
                    "accent_color2": "#38bdf8"
                }
            }),
        ),
    ];
    for (id, app_id, kind, title, description, author, tags, version, file_name, mut package) in seeds {
        if let Some(obj) = package.as_object_mut() {
            obj.insert("name".into(), json!(title));
            obj.insert("author".into(), json!(author));
            obj.insert("version".into(), json!(version));
        }
        let bytes = match serde_json::to_vec_pretty(&package) {
            Ok(b) => b,
            Err(_) => continue,
        };
        let dir = app.cfg.workshop_dir.join(id);
        if fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let package_file = "package.json";
        if fs::write(dir.join(package_file), &bytes).is_err() {
            continue;
        }
        let tags_json = serde_json::to_string(&tags).unwrap_or_else(|_| "[]".into());
        let sha256 = sha256_hex(&bytes);
        let conn = app.db.lock_conn();
        let _ = conn.execute(
            "INSERT OR IGNORE INTO workshop_items (id, app, kind, title, description, author, tags, version, status, package_file, package_name, package_size, sha256, cover_file, downloads, likes, created_at, updated_at, published_at, manage_hash, moderation_note)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,'approved',?9,?10,?11,?12,'',0,0,?13,?13,?13,'','')",
            params![
                id, app_id, kind, title, description, author, tags_json, version,
                package_file, file_name, bytes.len() as i64, sha256, now
            ],
        );
        let _ = file_name;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_wallscape_preset() {
        let pkg = json!({
            "format": "wallscape.wallpaper/1",
            "kind": "preset",
            "name": "Test",
            "author": "Tester",
            "version": "1.0.0",
            "preset": {
                "effect": "aurora",
                "bg": "#050816",
                "c1": "#2ee6c5",
                "c2": "#7c3aed",
                "c3": "#f472b6",
                "speed": 1.0,
                "density": 1.0,
                "glow": 0.75,
                "text": "Hello",
                "subtext": "",
                "align": "center",
                "opacity": 1.0
            }
        });
        let bytes = serde_json::to_vec(&pkg).unwrap();
        assert_eq!(validate_wallscape_package(&bytes).unwrap(), "wallscape.wallpaper/1");
    }

    #[test]
    fn rejects_bad_effect_and_colors() {
        let mut preset = json!({
            "effect": "blobs", "bg": "#000000", "c1": "#111111", "c2": "#222222", "c3": "#333333",
            "speed": 1.0, "density": 1.0, "glow": 0.5, "align": "center", "opacity": 1.0
        });
        preset["effect"] = json!("evil");
        let pkg = json!({"format": "wallscape.wallpaper/1", "kind": "preset", "preset": preset});
        assert!(validate_wallscape_package(&serde_json::to_vec(&pkg).unwrap()).is_err());
        preset["effect"] = json!("blobs");
        preset["bg"] = json!("red");
        let pkg = json!({"format": "wallscape.wallpaper/1", "kind": "preset", "preset": preset});
        assert!(validate_wallscape_package(&serde_json::to_vec(&pkg).unwrap()).is_err());
    }

    #[test]
    fn validates_web_bundle_and_blocks_traversal() {
        let pkg = json!({
            "format": "wallscape.web/1",
            "files": {"index.html": "<h1>Hi</h1>", "style.css": "body{color:red}"}
        });
        assert!(validate_wallscape_package(&serde_json::to_vec(&pkg).unwrap()).is_ok());
        let bad = json!({
            "format": "wallscape.web/1",
            "files": {"index.html": "<h1>Hi</h1>", "../evil.js": "alert(1)"}
        });
        assert!(validate_wallscape_package(&serde_json::to_vec(&bad).unwrap()).is_err());
    }

    #[test]
    fn validates_deskpilot_packages() {
        let theme = json!({
            "format": "deskpilot.package/1", "kind": "theme", "name": "T",
            "theme": {"theme": "Dark", "accent": "teal", "accent_color": "#2dd4bf"}
        });
        let bytes = serde_json::to_vec(&theme).unwrap();
        assert!(validate_package(APP_DESKPILOT, KIND_THEME, &bytes).is_ok());
        assert!(validate_package(APP_DESKPILOT, KIND_MACROS, &bytes).is_err());
        let macros = json!({
            "format": "deskpilot.package/1", "kind": "macros", "name": "M",
            "macros": [{"name": "Test", "events": []}]
        });
        assert!(validate_package(APP_DESKPILOT, KIND_MACROS, &serde_json::to_vec(&macros).unwrap()).is_ok());
    }

    #[test]
    fn detects_cover_images() {
        let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0];
        assert_eq!(detect_image(&png), Some(("png", "image/png")));
        let jpg = [0xff, 0xd8, 0xff, 0xe0];
        assert_eq!(detect_image(&jpg), Some(("jpg", "image/jpeg")));
        let webp = b"RIFF\x00\x00\x00\x00WEBP";
        assert_eq!(detect_image(webp), Some(("webp", "image/webp")));
        assert_eq!(detect_image(b"<svg></svg>"), None);
    }

    #[test]
    fn sanitizes_text_and_file_names() {
        let body = json!({"title": "  Мои обои  ", "description": "Строка 1\nСтрока 2"});
        assert_eq!(clean_text(&body, "title", "Название", 3, 80, false).unwrap(), "Мои обои");
        assert_eq!(clean_text(&body, "description", "Описание", 0, 4000, true).unwrap(), "Строка 1\nСтрока 2");
        assert_eq!(sanitize_file_name("../evil/name.wsw", "fallback.wsw"), "name.wsw");
        assert_eq!(sanitize_file_name("...", "fallback.wsw"), "fallback.wsw");
    }
}
