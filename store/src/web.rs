use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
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
</script></body></html>"#,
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
        ("POST", "/api/orders") => {
            let body = match read_json_body(&mut req) {
                Ok(v) => v,
                Err(e) => return respond_json(req, 400, json!({"error": e})),
            };
            let product_id = body.get("product_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
            let email = body.get("email").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let Some(product) = app.catalog.find(&product_id) else {
                return respond_json(req, 404, json!({"error": "Товар не найден"}));
            };
            if !is_valid_email(&email) {
                return respond_json(req, 400, json!({"error": "Укажите корректный email"}));
            }
            match crate::payments::create_order_with_payment(app, &product, &email, &name, None) {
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
        ("GET", "/legal/eula") | ("GET", "/eula") => {
            match std::fs::read_to_string(&app.cfg.eula_file) {
                Ok(t) => respond_text(req, 200, "text/plain; charset=utf-8", t),
                Err(_) => respond_text(req, 404, "text/plain; charset=utf-8", "EULA не найден".into()),
            }
        }
        _ => {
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
