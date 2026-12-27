use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

use crate::http_client::{abs_url, curl_json};
use crate::model::{is_valid_email, Order};
use crate::App;

fn api_call(app: &App, method: &str, payload: Option<&Value>) -> Result<Value, String> {
    let token = app.cfg.telegram_bot_token.trim();
    if token.is_empty() {
        return Err("TELEGRAM_BOT_TOKEN не задан".into());
    }
    let url = format!("https://api.telegram.org/bot{token}/{method}");
    let (code, val) = curl_json("POST", &url, &[], payload, "35")?;
    let ok = val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    if code == 200 && ok {
        Ok(val.get("result").cloned().unwrap_or(Value::Null))
    } else {
        Err(format!("Telegram API {method} ({code}): {val}"))
    }
}

fn send_message(app: &App, chat_id: i64, text: &str, reply_markup: Option<Value>) {
    let mut payload = json!({
        "chat_id": chat_id,
        "text": text,
        "disable_web_page_preview": true,
    });
    if let Some(m) = reply_markup {
        payload["reply_markup"] = m;
    }
    if let Err(e) = api_call(app, "sendMessage", Some(&payload)) {
        eprintln!("[telegram] {e}");
    }
}

fn answer_callback(app: &App, id: &str) {
    let payload = json!({ "callback_query_id": id, "text": "OK" });
    let _ = api_call(app, "answerCallbackQuery", Some(&payload));
}

/// Telegram принимает в inline-кнопках только публичные HTTP(S)-адреса:
/// localhost/127.0.0.1 и приватные сети дают 400 «Wrong HTTP URL».
fn is_telegram_button_url(url: &str) -> bool {
    let u = url.trim();
    let rest = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"));
    let Some(rest) = rest else { return false };
    let host_port = rest.split('/').next().unwrap_or("");
    let host = if host_port.starts_with('[') {
        host_port
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
            .to_ascii_lowercase()
    } else {
        host_port
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    if host.is_empty() || host == "localhost" || host.ends_with(".localhost") {
        return false;
    }
    if host == "::1" || host == "0.0.0.0" {
        return false;
    }
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        if ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified() {
            return false;
        }
    }
    true
}

fn send_catalog(app: &App, chat_id: i64) {
    let products = app.catalog.active();
    if products.is_empty() {
        send_message(app, chat_id, "Каталог пока пуст.", None);
        return;
    }
    let rows: Vec<Value> = products
        .iter()
        .map(|p| {
            json!([{
                "text": format!("{} — {} {}", p.name, p.price_rub, p.currency),
                "callback_data": format!("product:{}", p.id)
            }])
        })
        .collect();
    let text = format!(
        "Aurora Desk — приложения для продуктивной работы.\n\nВыберите товар, чтобы посмотреть описание и купить:\n\nПоддержка: {}\nРазработчик: {}",
        app.cfg.support_email, app.cfg.developer_email
    );
    send_message(app, chat_id, &text, Some(json!({ "inline_keyboard": rows })));
}

fn send_product(app: &App, chat_id: i64, product_id: &str) {
    let Some(p) = app.catalog.find(product_id) else {
        send_message(app, chat_id, "Товар не найден или снят с продажи.", None);
        return;
    };
    let mut text = format!("{}\n\n{}\n\nЦена: {} {}", p.name, p.description, p.price_rub, p.currency);
    if !p.tagline.is_empty() {
        text = format!("{}\n\n{}\n\n{}", p.name, p.tagline, p.description);
        text.push_str(&format!("\n\nЦена: {} {}", p.price_rub, p.currency));
    }
    if !p.features.is_empty() {
        text.push_str("\n\nВозможности:");
        for f in &p.features {
            text.push_str(&format!("\n• {f}"));
        }
    }
    if p.license_kind == "wallscape" {
        if p.devices > 1 {
            text.push_str(&format!(
                "\n\nЛицензия действует на {} Mac (по условиям тарифа); ключ не привязан к одному устройству, код устройства при покупке не требуется.",
                p.devices
            ));
        } else {
            text.push_str("\n\nЛицензия привязана к одному Mac — при покупке понадобится код устройства из «Настройки → Лицензия».");
        }
    }
    let eula = abs_url(&app.cfg.public_base_url, &p.eula_url);
    let mut buy_row = vec![json!({
        "text": format!("Купить — {} {}", p.price_rub, p.currency),
        "callback_data": format!("buy:{}", p.id)
    })];
    // На локальном PUBLIC_BASE_URL (localhost) Telegram отклоняет всю клавиатуру
    // из-за невалидного URL, поэтому кнопку EULA добавляем только для публичного адреса.
    if is_telegram_button_url(&eula) {
        buy_row.push(json!({ "text": "EULA", "url": eula }));
    }
    let keyboard = json!({ "inline_keyboard": [buy_row] });
    send_message(app, chat_id, &text, Some(keyboard));
}

fn buyer_name_from_msg(msg: &Value) -> String {
    let from = &msg["from"];
    let first = from.get("first_name").and_then(|v| v.as_str()).unwrap_or("").trim();
    let last = from.get("last_name").and_then(|v| v.as_str()).unwrap_or("").trim();
    let full = format!("{first} {last}").trim().to_string();
    if !full.is_empty() {
        return full;
    }
    from.get("username")
        .and_then(|v| v.as_str())
        .map(|u| format!("@{u}"))
        .unwrap_or_else(|| "Telegram".into())
}

fn handle_order_command(app: &App, chat_id: i64, arg: &str) {
    let id = arg.trim();
    let Some(order) = app.db.get_order(id) else {
        send_message(app, chat_id, "Заказ с таким номером не найден.", None);
        return;
    };
    if order.status == "paid" {
        let text = paid_text(app, &order);
        send_message(app, chat_id, &text, None);
    } else {
        let mut text = format!("Заказ {} — статус: {}.", order.id, order.status);
        if let Some(url) = &order.payment_url {
            text.push_str(&format!("\nОплатить: {url}"));
        }
        send_message(app, chat_id, &text, None);
    }
}

pub fn paid_text(app: &App, order: &Order) -> String {
    let key = order.license_key.clone().unwrap_or_default();
    let dl = abs_url(&app.cfg.public_base_url, &order.download_url);
    let eula = abs_url(&app.cfg.public_base_url, &order.eula_url);
    format!(
        "Оплата получена! Спасибо за покупку.\n\nТовар: {}\nЗаказ: {}\n\nЛицензионный ключ:\n{}\n\nСкачать: {}\nEULA: {}\n\nАктивация:\n{}\n\nПоддержка: {}\nРазработчик: {}",
        order.product_name, order.id, key, dl, eula, order.instructions,
        app.cfg.support_email, app.cfg.developer_email
    )
}

pub fn notify_paid(app: &App, chat_id: i64, order: &Order) {
    send_message(app, chat_id, &paid_text(app, order), None);
}

pub fn handle_update(app: &App, update: &Value) {
    if let Some(cb) = update.get("callback_query") {
        if let Some(id) = cb.get("id").and_then(|v| v.as_str()) {
            answer_callback(app, id);
        }
        let chat_id = cb
            .pointer("/message/chat/id")
            .and_then(|v| v.as_i64())
            .or_else(|| cb.pointer("/from/id").and_then(|v| v.as_i64()));
        let Some(chat_id) = chat_id else { return };
        let data = cb.get("data").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(pid) = data.strip_prefix("product:") {
            send_product(app, chat_id, pid);
        } else if let Some(pid) = data.strip_prefix("buy:") {
            let Some(product) = app.catalog.find(pid) else {
                send_message(app, chat_id, "Товар не найден.", None);
                return;
            };
            let needs_device = product.license_kind == "wallscape" && product.devices <= 1;
            app.tg_pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(
                    chat_id,
                    crate::PendingOrder {
                        product_id: pid.to_string(),
                        email: None,
                    },
                );
            let prompt = if needs_device {
                "Напишите email обычным сообщением прямо в этот чат (например, buyer@example.ru) — прикреплять файл не нужно. После email пришлём запрос кода устройства WallScape («Настройки → Лицензия», формат XXXX-XXXX-XXXX-XXXX). Ключ будет привязан к этому Mac.\n\nДля отмены: /cancel"
            } else {
                "Напишите email обычным сообщением прямо в этот чат (например, buyer@example.ru) — прикреплять файл не нужно. На него придёт чек, ссылка на скачивание и лицензионный ключ.\n\nДля отмены: /cancel"
            };
            send_message(app, chat_id, prompt, None);
        }
        return;
    }

    let Some(msg) = update.get("message") else { return };
    let Some(chat_id) = msg.pointer("/chat/id").and_then(|v| v.as_i64()) else { return };
    let text = msg.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
    if text.is_empty() {
        return;
    }
    if text == "/start" || text == "/products" {
        app.tg_pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&chat_id);
        send_catalog(app, chat_id);
        return;
    }
    if text == "/cancel" {
        app.tg_pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&chat_id);
        send_message(app, chat_id, "Покупка отменена. /start — вернуться к каталогу.", None);
        return;
    }
    if text == "/help" {
        send_message(
            app,
            chat_id,
            &format!(
                "Aurora Desk Store\n/start — каталог товаров\n/products — каталог\n/order <номер> — статус заказа и ключ\n/cancel — отменить ввод\n\nОплата и выдача ключа происходят автоматически.\n\nПоддержка: {}\nРазработчик: {}",
                app.cfg.support_email, app.cfg.developer_email
            ),
            None,
        );
        return;
    }
    if let Some(arg) = text.strip_prefix("/order") {
        handle_order_command(app, chat_id, arg);
        return;
    }

    let pending = app
        .tg_pending
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&chat_id)
        .cloned();
    let Some(pending) = pending else {
        send_catalog(app, chat_id);
        return;
    };
    let Some(product) = app.catalog.find(&pending.product_id) else {
        app.tg_pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&chat_id);
        send_message(app, chat_id, "Товар больше недоступен.", None);
        return;
    };
    let (email, device_code) = if pending.email.is_none() {
        if !is_valid_email(text) {
            send_message(app, chat_id, "Некорректный email. Пример: buyer@example.ru\nДля отмены: /cancel", None);
            return;
        }
        if product.license_kind == "wallscape" && product.devices <= 1 {
            app.tg_pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(
                    chat_id,
                    crate::PendingOrder {
                        product_id: pending.product_id.clone(),
                        email: Some(text.to_string()),
                    },
                );
            send_message(
                app,
                chat_id,
                "Email принят. Теперь пришлите код устройства WallScape — он показан в приложении в разделе «Настройки → Лицензия» (формат XXXX-XXXX-XXXX-XXXX, например ABCD-EFGH-JKMN-PQRS).\n\nКлюч будет привязан к этому Mac. Для отмены: /cancel",
                None,
            );
            return;
        }
        (text.to_string(), None)
    } else {
        let email = pending.email.clone().unwrap_or_default();
        let Some(code) = crate::license::normalize_wallscape_device_code(text) else {
            send_message(
                app,
                chat_id,
                "Некорректный код устройства. Нужно 16 символов из «Настройки → Лицензия» WallScape, например ABCD-EFGH-JKMN-PQRS.\n\nДля отмены: /cancel",
                None,
            );
            return;
        };
        (email, Some(code))
    };
    app.tg_pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&chat_id);
    let buyer = buyer_name_from_msg(msg);
    match crate::payments::create_order_with_payment(
        app,
        &product,
        &email,
        &buyer,
        Some(chat_id),
        device_code.as_deref(),
    ) {
        Ok((order, url)) => {
            let keyboard = if is_telegram_button_url(&url) {
                Some(json!({
                    "inline_keyboard": [[
                        { "text": format!("Оплатить {} {}", product.price_rub, product.currency), "url": url.clone() }
                    ]]
                }))
            } else {
                None
            };
            let mut text = format!(
                "Заказ {} создан.\nТовар: {}\nСумма: {} {}\nEmail: {}\n\nПосле оплаты ключ и ссылка придут сюда автоматически.",
                order.id, product.name, product.price_rub, product.currency, order.email
            );
            // Для локального mock-платежа кнопка с localhost была бы отклонена Telegram API.
            if keyboard.is_none() {
                text.push_str(&format!("\n\nСсылка на тестовую оплату: {url}"));
            }
            send_message(app, chat_id, &text, keyboard);
        }
        Err(e) => {
            eprintln!("[telegram] ошибка создания заказа: {e}");
            send_message(app, chat_id, &format!("Не удалось создать заказ: {e}"), None);
        }
    }
}

fn set_webhook(app: &App) {
    let url = app.cfg.telegram_webhook_url.trim();
    if url.is_empty() {
        eprintln!("[telegram] TELEGRAM_MODE=webhook, но TELEGRAM_WEBHOOK_URL пуст");
        return;
    }
    let mut payload = json!({ "url": url });
    if !app.cfg.telegram_webhook_secret.trim().is_empty() {
        payload["secret_token"] = json!(app.cfg.telegram_webhook_secret.trim());
    }
    match api_call(app, "setWebhook", Some(&payload)) {
        Ok(v) => eprintln!("[telegram] webhook установлен: {v}"),
        Err(e) => eprintln!("[telegram] не удалось установить webhook: {e}"),
    }
}

fn polling_loop(app: Arc<App>) {
    let mut offset: i64 = 0;
    loop {
        let payload = json!({
            "offset": offset,
            "timeout": 25,
            "allowed_updates": ["message", "callback_query"]
        });
        match api_call(&app, "getUpdates", Some(&payload)) {
            Ok(Value::Array(arr)) => {
                for upd in arr {
                    if let Some(id) = upd.get("update_id").and_then(|v| v.as_i64()) {
                        offset = id + 1;
                    }
                    handle_update(&app, &upd);
                }
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("[telegram] polling: {e}");
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }
}

pub fn start(app: Arc<App>) {
    if app.cfg.telegram_bot_token.trim().is_empty() || app.cfg.telegram_mode == "off" {
        eprintln!("[telegram] бот выключен (нет TELEGRAM_BOT_TOKEN или TELEGRAM_MODE=off)");
        return;
    }
    match app.cfg.telegram_mode.as_str() {
        "webhook" => set_webhook(&app),
        _ => {
            eprintln!("[telegram] запущен polling");
            std::thread::spawn(move || polling_loop(app));
        }
    }
}
