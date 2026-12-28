use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::model::{is_valid_email, Order};
use crate::App;

fn hdr(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("valid header")
}

fn header_value(req: &Request, name: &'static str) -> Option<String> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str().to_string())
}

fn read_body(req: &mut Request) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = req.as_reader().read_to_end(&mut buf);
    buf
}

fn read_json_body(req: &mut Request) -> Result<Value, String> {
    let body = read_body(req);
    serde_json::from_slice(&body).map_err(|e| format!("Некорректный JSON: {e}"))
}

fn read_body_limited(req: &mut Request, limit: usize) -> Result<Vec<u8>, (u16, String)> {
    if let Some(len) = req.body_length() {
        if len > limit {
            return Err((413, "Слишком большой запрос".into()));
        }
    }
    let mut buf = Vec::new();
    let mut reader = req.as_reader().take((limit as u64) + 1);
    if let Err(e) = reader.read_to_end(&mut buf) {
        return Err((400, format!("Не удалось прочитать тело запроса: {e}")));
    }
    if buf.len() > limit {
        return Err((413, "Слишком большой запрос".into()));
    }
    Ok(buf)
}

fn read_json_limited(req: &mut Request, limit: usize) -> Result<Value, (u16, String)> {
    let body = read_body_limited(req, limit)?;
    serde_json::from_slice(&body).map_err(|e| (400, format!("Некорректный JSON: {e}")))
}

fn is_admin(app: &App, req: &Request, query: &str) -> bool {
    let expected = app.cfg.admin_token.trim();
    if expected.is_empty() {
        return false;
    }
    let from_header = header_value(req, "X-Admin-Token");
    let from_query = query_param(query, "token");
    let got = from_header.or(from_query).unwrap_or_default();
    got.trim() == expected
}

fn rate_limit(bucket: &str, key: &str, max: usize, window_secs: i64) -> Result<(), (u16, String)> {
    static LIMITS: OnceLock<Mutex<HashMap<String, Vec<i64>>>> = OnceLock::new();
    let map = LIMITS.get_or_init(|| Mutex::new(HashMap::new()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
    let entries = guard.entry(format!("{bucket}:{key}")).or_default();
    entries.retain(|t| now - *t < window_secs);
    if entries.len() >= max {
        return Err((429, "Слишком много запросов. Попробуйте позже.".into()));
    }
    entries.push(now);
    Ok(())
}

fn remote_key(req: &Request) -> String {
    req.remote_addr().map(|a| a.ip().to_string()).unwrap_or_else(|| "unknown".to_string())
}

fn ascii_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.chars().take(90).collect()
    }
}

fn respond_json(req: Request, code: u16, value: Value) {
    let resp = Response::from_data(value.to_string().into_bytes())
        .with_status_code(code)
        .with_header(hdr("Content-Type", "application/json; charset=utf-8"))
        .with_header(hdr("Cache-Control", "no-store"));
    let _ = req.respond(resp);
}

fn respond_text(req: Request, code: u16, content_type: &str, text: String) {
    let resp = Response::from_data(text.into_bytes())
        .with_status_code(code)
        .with_header(hdr("Content-Type", content_type));
    let _ = req.respond(resp);
}

fn respond_html(req: Request, code: u16, html: String) {
    respond_text(req, code, "text/html; charset=utf-8", html);
}

fn mime_for(path: &str) -> &'static str {
    let low = path.to_lowercase();
    if low.ends_with(".html") || low.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if low.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if low.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if low.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if low.ends_with(".svg") {
        "image/svg+xml"
    } else if low.ends_with(".png") {
        "image/png"
    } else if low.ends_with(".ico") {
        "image/x-icon"
    } else if low.ends_with(".zip") {
        "application/zip"
    } else if low.ends_with(".txt") || low.ends_with(".md") {
        "text/plain; charset=utf-8"
    } else {
        "application/octet-stream"
    }
}

fn serve_file(req: Request, base: &Path, rel: &str, attachment: bool) {
    let rel = rel.trim_start_matches('/');
    if rel.is_empty() || rel.contains("..") || rel.contains('\\') || rel.starts_with('/') {
        respond_json(req, 404, json!({"error": "not found"}));
        return;
    }
    let full = base.join(rel);
    match std::fs::read(&full) {
        Ok(bytes) => {
            let mut resp = Response::from_data(bytes)
                .with_status_code(200)
                .with_header(hdr("Content-Type", mime_for(rel)))
                .with_header(hdr("X-Content-Type-Options", "nosniff"));
            if attachment {
                let name = Path::new(rel)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("download.bin");
                resp = resp.with_header(hdr(
                    "Content-Disposition",
                    &format!("attachment; filename=\"{}\"", name.replace('"', "")),
                ));
            }
            let _ = req.respond(resp);
        }
        Err(_) => respond_json(req, 404, json!({"error": "not found"})),
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(percent_decode(v));
        }
    }
    None
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn mock_checkout_page(app: &App, order: &Order) -> String {
    let success = format!("{}/success?order_id={}", app.cfg.public_base_url, order.id);
    format!(
        r#"<!doctype html><html lang="ru"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Тестовая оплата — Aurora Desk</title><link rel="stylesheet" href="/styles.css"></head><body class="checkout-body"><main class="checkout-card"><div class="eyebrow">Тестовый платёж</div><h1>Оплата заказа</h1><p class="muted">Товар: <b>{}</b></p><p class="muted">Email: {}</p><p class="price">{:.2} {}</p><p class="caption">Это mock-режим для локальной проверки цепочки. В продакшене используется ЮKassa или другой провайдер с webhook.</p><button class="btn primary" id="pay-btn">Оплатить (тест)</button><p class="caption" id="msg"></p></main><script>
const orderId = {order_id};
document.getElementById('pay-btn').addEventListener('click', async () => {{
  const btn = document.getElementById('pay-btn'); btn.disabled = true;
  const msg = document.getElementById('msg'); msg.textContent = 'Отправляю webhook…';
  try {{
    const r = await fetch('/api/payments/webhook/mock', {{ method: 'POST', headers: {{ 'Content-Type': 'application/json' }}, body: JSON.stringify({{ order_id: orderId }}) }});
    if (!r.ok) throw new Error('HTTP ' + r.status + ': ' + await r.text());
    location.href = {success};
  }} catch (e) {{ btn.disabled = false; msg.textContent = 'Ошибка: ' + e.message; }}
}});
</script><script src="/site.js"></script></body></html>"#,
        esc_html(&order.product_name),
        esc_html(&order.email),
        order.amount_kopecks as f64 / 100.0,
        esc_html(&order.currency),
        order_id = serde_json::to_string(&order.id).unwrap_or_else(|_| "\"\"".into()),
        success = serde_json::to_string(&success).unwrap_or_else(|_| "\"/success\"".into()),
    )
}

fn handle_request(app: &App, mut req: Request, method: &str, path: &str, query: &str) {
    match (method, path) {
        ("GET", "/healthz") => {
            respond_text(req, 200, "text/plain; charset=utf-8", "ok".into());
        }
        ("GET", "/api/products") => {
            respond_json(req, 200, json!({ "products": app.catalog.active() }));
        }
        ("GET", "/api/site-info") => {
            respond_json(
                req,
                200,
                json!({
                    "support_email": app.cfg.support_email,
                    "developer_email": app.cfg.developer_email,
                    "telegram_bot_url": app.cfg.telegram_bot_url,
                    "telegram_channel_url": app.cfg.telegram_channel_url,
                    "discord_url": app.cfg.discord_url,
                    "workshop_max_mb": app.cfg.workshop_max_mb,
                }),
            );
        }
        ("GET", "/catalog") | ("GET", "/catalog.html") => {
            serve_file(req, &app.cfg.web_dir, "catalog.html", false);
        }
        ("GET", "/documents") | ("GET", "/documents.html") => {
            serve_file(req, &app.cfg.web_dir, "documents.html", false);
        }
        ("GET", "/support") | ("GET", "/support.html") => {
            serve_file(req, &app.cfg.web_dir, "support.html", false);
        }
        ("GET", "/workshop") | ("GET", "/workshop.html") => {
            serve_file(req, &app.cfg.web_dir, "workshop.html", false);
        }
        ("GET", "/workshop-admin") | ("GET", "/workshop-admin.html") => {
            serve_file(req, &app.cfg.web_dir, "workshop-admin.html", false);
        }
        ("GET", "/terms") | ("GET", "/terms.html") => {
            serve_file(req, &app.cfg.web_dir, "terms.html", false);
        }
        ("GET", "/license") | ("GET", "/legal/eula") | ("GET", "/eula") => {
            if app.cfg.web_dir.join("legal/eula-deskpilot.html").is_file() {
                serve_file(req, &app.cfg.web_dir, "legal/eula-deskpilot.html", false);
            } else {
                match std::fs::read_to_string(&app.cfg.eula_file) {
                    Ok(t) => respond_text(req, 200, "text/plain; charset=utf-8", t),
                    Err(_) => respond_text(req, 404, "text/plain; charset=utf-8", "EULA не найден".into()),
                }
            }
        }
        ("GET", "/legal/eula-wallscape") | ("GET", "/legal/eula-wallscape.txt") => {
            serve_file(req, &app.cfg.web_dir, "legal/eula-wallscape.html", false);
        }
        ("POST", "/api/orders") => {
            let body = match read_json_body(&mut req) {
                Ok(v) => v,
                Err(e) => return respond_json(req, 400, json!({"error": e})),
            };
            let product_id = body.get("product_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
            let email = body.get("email").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let device_code = body
                .get("device_code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let Some(product) = app.catalog.find(&product_id) else {
                return respond_json(req, 404, json!({"error": "Товар не найден"}));
            };
            if !is_valid_email(&email) {
                return respond_json(req, 400, json!({"error": "Укажите корректный email"}));
            }
            if product.license_kind == "wallscape"
                && product.devices <= 1
                && crate::license::normalize_wallscape_device_code(&device_code).is_none()
            {
                return respond_json(
                    req,
                    400,
                    json!({"error": "Укажите корректный код устройства WallScape из «Настройки → Лицензия» (формат XXXX-XXXX-XXXX-XXXX)"}),
                );
            }
            let device_arg = if device_code.is_empty() { None } else { Some(device_code.as_str()) };
            match crate::payments::create_order_with_payment(
                app,
                &product,
                &email,
                &name,
                None,
                device_arg,
            ) {
                Ok((order, payment_url)) => respond_json(
                    req,
                    201,
                    json!({
                        "order_id": order.id,
                        "status": order.status,
                        "payment_url": payment_url,
                        "order_url": format!("{}/success?order_id={}", app.cfg.public_base_url, order.id),
                    }),
                ),
                Err(e) => {
                    eprintln!("[order] ошибка создания платежа: {e}");
                    respond_json(req, 502, json!({"error": e}));
                }
            }
        }
        ("GET", "/api/admin/orders") => {
            let expected = app.cfg.admin_token.trim();
            if expected.is_empty() {
                return respond_json(req, 404, json!({"error": "not found"}));
            }
            let from_header = header_value(&req, "X-Admin-Token");
            let from_query = query_param(query, "token");
            let got = from_header.or(from_query).unwrap_or_default();
            if got.trim() != expected {
                return respond_json(req, 401, json!({"error": "unauthorized"}));
            }
            let limit = query_param(query, "limit").and_then(|v| v.parse::<i64>().ok()).unwrap_or(50).clamp(1, 200);
            respond_json(req, 200, json!({ "orders": app.db.list_orders(limit) }));
        }
        ("POST", "/api/payments/webhook/yookassa") => {
            let body = match read_json_body(&mut req) {
                Ok(v) => v,
                Err(e) => return respond_json(req, 400, json!({"error": e})),
            };
            match crate::payments::handle_yookassa_webhook(app, &body) {
                Ok(order) => respond_json(req, 200, json!({"ok": true, "order_id": order.id})),
                Err(e) => {
                    eprintln!("[webhook:yookassa] {e}");
                    respond_json(req, 400, json!({"error": e}));
                }
            }
        }
        ("POST", "/api/payments/webhook/generic") => {
            let sig = match header_value(&req, "X-Signature") {
                Some(s) => s,
                None => return respond_json(req, 401, json!({"error": "missing X-Signature"})),
            };
            let raw = read_body(&mut req);
            match crate::payments::handle_generic_webhook(app, &raw, &sig) {
                Ok(order) => respond_json(req, 200, json!({"ok": true, "order_id": order.id})),
                Err(e) => {
                    eprintln!("[webhook:generic] {e}");
                    respond_json(req, 400, json!({"error": e}));
                }
            }
        }
        ("POST", "/api/payments/webhook/mock") => {
            if app.cfg.payment_provider != "mock" {
                return respond_json(req, 404, json!({"error": "not found"}));
            }
            let body = match read_json_body(&mut req) {
                Ok(v) => v,
                Err(e) => return respond_json(req, 400, json!({"error": e})),
            };
            let order_id = match body.get("order_id").and_then(|v| v.as_str()) {
                Some(v) => v,
                None => return respond_json(req, 400, json!({"error": "order_id required"})),
            };
            match crate::payments::fulfill_order(app, order_id, Some("mock")) {
                Ok(order) => respond_json(req, 200, json!({"ok": true, "order_id": order.id})),
                Err(e) => respond_json(req, 400, json!({"error": e})),
            }
        }
        ("POST", "/api/telegram/webhook") => {
            let secret = app.cfg.telegram_webhook_secret.trim();
            if !secret.is_empty() {
                let got = header_value(&req, "X-Telegram-Bot-Api-Secret-Token").unwrap_or_default();
                if got.trim() != secret {
                    return respond_json(req, 401, json!({"error": "unauthorized"}));
                }
            }
            let body = match read_json_body(&mut req) {
                Ok(v) => v,
                Err(e) => return respond_json(req, 400, json!({"error": e})),
            };
            crate::telegram::handle_update(app, &body);
            respond_json(req, 200, json!({"ok": true}));
        }
        ("GET", "/mock-checkout") => {
            if app.cfg.payment_provider != "mock" {
                return respond_json(req, 404, json!({"error": "not found"}));
            }
            let order_id = query_param(query, "order_id").unwrap_or_default();
            match app.db.get_order(&order_id) {
                Some(order) => respond_html(req, 200, mock_checkout_page(app, &order)),
                None => respond_json(req, 404, json!({"error": "Заказ не найден"})),
            }
        }
        _ => {
            if path == "/api/workshop" || path.starts_with("/api/workshop/") {
                handle_workshop(app, req, method, path, query);
                return;
            }
            if method == "GET" {
                if let Some(id) = path.strip_prefix("/api/orders/") {
                    if !id.is_empty() && !id.contains('/') {
                        let order = app.db.get_order(id);
                        return match order {
                            Some(o) => respond_json(req, 200, o.public_json(&app.cfg.public_base_url)),
                            None => respond_json(req, 404, json!({"error": "Заказ не найден"})),
                        };
                    }
                }
                if let Some(rel) = path.strip_prefix("/downloads/") {
                    return serve_file(req, &app.cfg.downloads_dir, rel, true);
                }
                let eff = if path == "/" { "index.html" } else if path == "/success" { "success.html" } else { path.trim_start_matches('/') };
                if !eff.is_empty() && !eff.contains("..") {
                    let full = app.cfg.web_dir.join(eff);
                    if full.is_file() {
                        return serve_file(req, &app.cfg.web_dir, eff, false);
                    }
                }
            }
            respond_json(req, 404, json!({"error": "not found"}));
        }
    }
}

fn handle_workshop(app: &App, mut req: Request, method: &str, path: &str, query: &str) {
    let path = path.trim_end_matches('/');
    let err_response = |req: Request, err: (u16, String)| {
        respond_json(req, err.0, json!({"error": err.1}));
    };

    if method == "GET" && path == "/api/workshop/items" {
        let app_filter = query_param(query, "app").unwrap_or_default();
        let kind = query_param(query, "kind").unwrap_or_default();
        let q = query_param(query, "q").unwrap_or_default();
        let sort = query_param(query, "sort").unwrap_or_default();
        let limit = query_param(query, "limit").and_then(|v| v.parse::<i64>().ok()).unwrap_or(24);
        let offset = query_param(query, "offset").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let client_id = query_param(query, "client_id").unwrap_or_default();
        return match crate::workshop::list_items(app, &app_filter, &kind, &q, &sort, limit, offset, &client_id) {
            Ok(v) => respond_json(req, 200, v),
            Err(e) => err_response(req, e),
        };
    }

    if method == "GET" && path == "/api/workshop/admin/items" {
        if !is_admin(app, &req, query) {
            return respond_json(req, 401, json!({"error": "unauthorized"}));
        }
        let status = query_param(query, "status").unwrap_or_default();
        return match crate::workshop::admin_list(app, &status) {
            Ok(v) => respond_json(req, 200, v),
            Err(e) => err_response(req, e),
        };
    }

    if method == "GET" && path == "/api/workshop/admin/reports" {
        if !is_admin(app, &req, query) {
            return respond_json(req, 401, json!({"error": "unauthorized"}));
        }
        let status = query_param(query, "status").unwrap_or_else(|| "open".into());
        return match crate::workshop::admin_list_reports(app, &status) {
            Ok(v) => respond_json(req, 200, v),
            Err(e) => err_response(req, e),
        };
    }

    if method == "POST" && path == "/api/workshop/publish" {
        if let Err(e) = rate_limit("publish", &remote_key(&req), 10, 3600) {
            return err_response(req, e);
        }
        let max_body = (app.cfg.workshop_max_mb as usize)
            .saturating_mul(1024 * 1024)
            .saturating_mul(4)
            / 3
            + 6 * 1024 * 1024;
        let body = match read_json_limited(&mut req, max_body) {
            Ok(v) => v,
            Err(e) => return err_response(req, e),
        };
        return match crate::workshop::publish(app, &body) {
            Ok(v) => respond_json(req, 201, v),
            Err(e) => err_response(req, e),
        };
    }

    if let Some(rest) = path.strip_prefix("/api/workshop/items/") {
        let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            return respond_json(req, 404, json!({"error": "not found"}));
        }
        let id = parts[0];
        let action = parts.get(1).copied();
        if parts.len() > 2 {
            return respond_json(req, 404, json!({"error": "not found"}));
        }
        match (method, action) {
            ("GET", None) => {
                let client_id = query_param(query, "client_id").unwrap_or_default();
                return match crate::workshop::get_item(app, id, &client_id) {
                    Ok(v) => respond_json(req, 200, v),
                    Err(e) => err_response(req, e),
                };
            }
            ("GET", Some("cover")) => {
                return match crate::workshop::cover_file(app, id) {
                    Ok((bytes, mime)) => {
                        let resp = Response::from_data(bytes)
                            .with_status_code(200)
                            .with_header(hdr("Content-Type", mime))
                            .with_header(hdr("Cache-Control", "public, max-age=300"))
                            .with_header(hdr("X-Content-Type-Options", "nosniff"));
                        let _ = req.respond(resp);
                    }
                    Err(e) => err_response(req, e),
                };
            }
            ("GET", Some("download")) => {
                return match crate::workshop::download_package(app, id) {
                    Ok((bytes, name)) => {
                        let mut resp = Response::from_data(bytes)
                            .with_status_code(200)
                            .with_header(hdr("Content-Type", "application/octet-stream"))
                            .with_header(hdr("Content-Disposition", &format!("attachment; filename=\"{}\"", ascii_filename(&name))))
                            .with_header(hdr("Cache-Control", "no-store"))
                            .with_header(hdr("X-Content-Type-Options", "nosniff"));
                        let _ = &mut resp;
                        let _ = req.respond(resp);
                    }
                    Err(e) => err_response(req, e),
                };
            }
            ("POST", Some("like")) => {
                let body = match read_json_limited(&mut req, 8192) {
                    Ok(v) => v,
                    Err(e) => return err_response(req, e),
                };
                let client_id = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
                return match crate::workshop::toggle_like(app, id, client_id) {
                    Ok(v) => respond_json(req, 200, v),
                    Err(e) => err_response(req, e),
                };
            }
            ("POST", Some("status")) => {
                let body = match read_json_limited(&mut req, 8192) {
                    Ok(v) => v,
                    Err(e) => return err_response(req, e),
                };
                let token = body.get("manage_token").and_then(|v| v.as_str()).unwrap_or("");
                return match crate::workshop::get_status(app, id, token) {
                    Ok(v) => respond_json(req, 200, v),
                    Err(e) => err_response(req, e),
                };
            }
            ("POST", Some("update")) => {
                if let Err(e) = rate_limit("update", &remote_key(&req), 30, 3600) {
                    return err_response(req, e);
                }
                let max_body = (app.cfg.workshop_max_mb as usize)
                    .saturating_mul(1024 * 1024)
                    .saturating_mul(4)
                    / 3
                    + 6 * 1024 * 1024;
                let body = match read_json_limited(&mut req, max_body) {
                    Ok(v) => v,
                    Err(e) => return err_response(req, e),
                };
                return match crate::workshop::update_own(app, id, &body) {
                    Ok(v) => respond_json(req, 200, v),
                    Err(e) => err_response(req, e),
                };
            }
            ("POST", Some("delete")) => {
                if let Err(e) = rate_limit("delete", &remote_key(&req), 30, 3600) {
                    return err_response(req, e);
                }
                let body = match read_json_limited(&mut req, 8192) {
                    Ok(v) => v,
                    Err(e) => return err_response(req, e),
                };
                return match crate::workshop::delete_own(app, id, &body) {
                    Ok(v) => respond_json(req, 200, v),
                    Err(e) => err_response(req, e),
                };
            }
            ("POST", Some("rating")) => {
                let body = match read_json_limited(&mut req, 8192) {
                    Ok(v) => v,
                    Err(e) => return err_response(req, e),
                };
                if let Err(e) = rate_limit("rating", &remote_key(&req), 120, 3600) {
                    return err_response(req, e);
                }
                let client_id = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
                let rating = body.get("rating").and_then(|v| v.as_i64()).unwrap_or(0);
                return match crate::workshop::rate_item(app, id, client_id, rating) {
                    Ok(v) => respond_json(req, 200, v),
                    Err(e) => err_response(req, e),
                };
            }
            ("POST", Some("report")) => {
                let body = match read_json_limited(&mut req, 16384) {
                    Ok(v) => v,
                    Err(e) => return err_response(req, e),
                };
                if let Err(e) = rate_limit("report", &remote_key(&req), 20, 3600) {
                    return err_response(req, e);
                }
                let client_id = body.get("client_id").and_then(|v| v.as_str()).unwrap_or("");
                let reason = body.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                let details = body.get("details").and_then(|v| v.as_str()).unwrap_or("");
                return match crate::workshop::report_item(app, id, client_id, reason, details) {
                    Ok(v) => respond_json(req, 200, v),
                    Err(e) => err_response(req, e),
                };
            }
            _ => {}
        }
    }

    if let Some(rest) = path.strip_prefix("/api/workshop/admin/reports/") {
        let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() == 2 && method == "POST" && parts[1] == "resolve" {
            if !is_admin(app, &req, query) {
                return respond_json(req, 401, json!({"error": "unauthorized"}));
            }
            let body = match read_json_limited(&mut req, 8192) {
                Ok(v) => v,
                Err(e) => return err_response(req, e),
            };
            let action = body.get("action").and_then(|v| v.as_str()).unwrap_or("");
            return match crate::workshop::admin_resolve_report(app, parts[0], action) {
                Ok(v) => respond_json(req, 200, v),
                Err(e) => err_response(req, e),
            };
        }
    }

    if let Some(rest) = path.strip_prefix("/api/workshop/admin/items/") {
        let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() == 2 && method == "GET" && parts[1] == "download" {
            if !is_admin(app, &req, query) {
                return respond_json(req, 401, json!({"error": "unauthorized"}));
            }
            return match crate::workshop::admin_download_package(app, parts[0]) {
                Ok((bytes, name)) => {
                    let resp = Response::from_data(bytes)
                        .with_status_code(200)
                        .with_header(hdr("Content-Type", "application/octet-stream"))
                        .with_header(hdr("Content-Disposition", &format!("attachment; filename=\"{}\"", ascii_filename(&name))))
                        .with_header(hdr("Cache-Control", "no-store"))
                        .with_header(hdr("X-Content-Type-Options", "nosniff"));
                    let _ = req.respond(resp);
                }
                Err(e) => err_response(req, e),
            };
        }
        if parts.len() == 2 && method == "POST" {
            if !is_admin(app, &req, query) {
                return respond_json(req, 401, json!({"error": "unauthorized"}));
            }
            let id = parts[0];
            let action = parts[1];
            let reason = if action == "reject" {
                let body = match read_body_limited(&mut req, 8192) {
                    Ok(b) => b,
                    Err(e) => return err_response(req, e),
                };
                if body.is_empty() {
                    String::new()
                } else {
                    match serde_json::from_slice::<Value>(&body) {
                        Ok(v) => v.get("reason").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        Err(e) => return err_response(req, (400, format!("Некорректный JSON: {e}"))),
                    }
                }
            } else {
                String::new()
            };
            let decision = match action {
                "approve" => "approve",
                "reject" => "reject",
                _ => return respond_json(req, 404, json!({"error": "not found"})),
            };
            return match crate::workshop::admin_moderate(app, id, decision, &reason) {
                Ok(v) => respond_json(req, 200, v),
                Err(e) => err_response(req, e),
            };
        }
    }

    respond_json(req, 404, json!({"error": "not found"}));
}

pub fn serve(app: Arc<App>, server: Server) {
    for req in server.incoming_requests() {
        let method = match req.method() {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Head => "HEAD",
            _ => "OTHER",
        };
        let raw = req.url().to_string();
        let (path, query) = match raw.split_once('?') {
            Some((p, q)) => (p.to_string(), q.to_string()),
            None => (raw.clone(), String::new()),
        };
        let app_ref = &app;
        handle_request(app_ref, req, method, &path, &query);
    }
}
