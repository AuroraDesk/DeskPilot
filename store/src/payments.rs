use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

use crate::http_client::{curl_json, now_unix};
use crate::model::{Order, Product};
use crate::App;

type HmacSha256 = Hmac<Sha256>;

fn b64_std(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

/// Создаёт заказ в БД и платёж у выбранного провайдера. Возвращает заказ с payment_url.
pub fn create_order_with_payment(
    app: &App,
    product: &Product,
    email: &str,
    buyer_name: &str,
    telegram_chat_id: Option<i64>,
    device_code: Option<&str>,
) -> Result<(Order, String), String> {
    let id = crate::license::random_hex_id();
    let now = now_unix();
    let device_code_clean = if product.license_kind == "wallscape" && product.devices <= 1 {
        crate::license::normalize_wallscape_device_code(device_code.unwrap_or(""))
            .ok_or_else(|| {
                "Укажите корректный код устройства WallScape (XXXX-XXXX-XXXX-XXXX из «Настройки → Лицензия»)"
                    .to_string()
            })?
    } else if product.license_kind == "deskpilot" {
        crate::license::normalize_deskpilot_machine_code(device_code.unwrap_or("")).ok_or_else(
            || "Укажите код устройства DeskPilot (XXXX-XXXX-XXXX-XXXX из «Настройки → Лицензия»)".to_string(),
        )?
    } else {
        String::new()
    };
    let order = Order {
        id: id.clone(),
        product_id: product.id.clone(),
        product_name: product.name.clone(),
        email: email.trim().to_string(),
        buyer_name: buyer_name.trim().to_string(),
        amount_kopecks: product.amount_kopecks(),
        currency: product.currency.clone(),
        status: "pending".into(),
        provider: app.cfg.payment_provider.clone(),
        payment_id: None,
        payment_url: None,
        license_key: None,
        license_kind: product.license_kind.clone(),
        download_url: product.download_url.clone(),
        eula_url: product.eula_url.clone(),
        instructions: product.instructions.clone(),
        telegram_chat_id,
        created_at: now,
        paid_at: None,
        delivered: false,
        delivery_error: None,
        device_code: device_code_clean,
    };
    app.db.insert_order(&order)?;

    let payment = match app.cfg.payment_provider.as_str() {
        "mock" => {
            let pid = format!("mock_{}", crate::license::random_hex_id());
            let url = format!("{}/mock-checkout?order_id={}", app.cfg.public_base_url, id);
            Ok((pid, url))
        }
        "yookassa" => create_yookassa_payment(app, &order, product),
        other => Err(format!("Платёжный провайдер {other} не поддерживает создание платежа")),
    };

    match payment {
        Ok((payment_id, payment_url)) => {
            app.db.update_payment(&order.id, &payment_id, &payment_url)?;
            let fresh = app.db.get_order(&order.id).ok_or_else(|| "Заказ не найден после создания".to_string())?;
            Ok((fresh, payment_url))
        }
        Err(e) => {
            let _ = app.db.set_status(&order.id, "failed");
            Err(e)
        }
    }
}

fn yookassa_auth(app: &App) -> String {
    format!(
        "Basic {}",
        b64_std(format!("{}:{}", app.cfg.yookassa_shop_id, app.cfg.yookassa_secret_key).as_bytes())
    )
}

fn create_yookassa_payment(app: &App, order: &Order, product: &Product) -> Result<(String, String), String> {
    let amount = format!("{:.2}", order.amount_kopecks as f64 / 100.0);
    let body = json!({
        "amount": { "value": amount, "currency": order.currency },
        "capture": true,
        "confirmation": {
            "type": "redirect",
            "return_url": format!("{}/success?order_id={}", app.cfg.public_base_url, order.id)
        },
        "description": format!("{} ({})", product.name, order.email),
        "metadata": { "order_id": order.id },
    });
    let headers = vec![
        ("Authorization".to_string(), yookassa_auth(app)),
        ("Idempotence-Key".to_string(), order.id.clone()),
    ];
    let url = format!("{}/v3/payments", app.cfg.yookassa_api_base);
    let (code, value) = curl_json("POST", &url, &headers, Some(&body), "30")?;
    if !(200..300).contains(&code) {
        return Err(format!("ЮKassa вернула ошибку {code}: {value}"));
    }
    let payment_id = value
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("ЮKassa не вернула id платежа: {value}"))?
        .to_string();
    let confirmation_url = value
        .pointer("/confirmation/confirmation_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("ЮKassa не вернула confirmation_url: {value}"))?
        .to_string();
    Ok((payment_id, confirmation_url))
}

fn rubles_to_kopecks(value: &str) -> Option<i64> {
    let v: f64 = value.trim().parse().ok()?;
    Some((v * 100.0).round() as i64)
}

/// Проверяет уведомление ЮKassa: перечитывает платёж через API и сверяет сумму/статус.
pub fn handle_yookassa_webhook(app: &App, body: &Value) -> Result<Order, String> {
    if app.cfg.payment_provider != "yookassa" {
        return Err("ЮKassa не является активным платёжным провайдером".into());
    }
    let payment_id = body
        .pointer("/object/id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "В уведомлении нет object.id".to_string())?;
    let url = format!("{}/v3/payments/{}", app.cfg.yookassa_api_base, payment_id);
    let headers = vec![("Authorization".to_string(), yookassa_auth(app))];
    let (code, payment) = curl_json("GET", &url, &headers, None, "30")?;
    if code != 200 {
        return Err(format!("Не удалось проверить платёж ЮKassa (код {code})"));
    }
    if payment.get("status").and_then(|v| v.as_str()) != Some("succeeded") {
        return Err("Платёж ещё не succeeded".into());
    }
    let order_id = payment
        .pointer("/metadata/order_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "В платеже нет metadata.order_id".to_string())?;
    let order = app.db.get_order(order_id).ok_or_else(|| "Заказ не найден".to_string())?;
    let amount_str = payment
        .pointer("/amount/value")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "В платеже нет amount.value".to_string())?;
    let paid_kopecks = rubles_to_kopecks(amount_str).ok_or_else(|| "Некорректная сумма платежа".to_string())?;
    if paid_kopecks != order.amount_kopecks {
        return Err("Сумма платежа не совпадает с суммой заказа".into());
    }
    fulfill_order(app, order_id, Some(payment_id))
}

fn hmac_hex(secret: &str, data: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC key");
    mac.update(data);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn verify_generic_signature(secret: &str, data: &[u8], header: &str) -> Result<bool, String> {
    if secret.trim().is_empty() {
        return Err("Не задан GENERIC_WEBHOOK_SECRET".into());
    }
    let expected = hmac_hex(secret, data);
    let got = header.trim().trim_start_matches("sha256=").to_lowercase();
    Ok(got == expected)
}

pub fn handle_generic_webhook(app: &App, data: &[u8], signature: &str) -> Result<Order, String> {
    if !verify_generic_signature(&app.cfg.generic_webhook_secret, data, signature)? {
        return Err("Неверная подпись webhook".into());
    }
    let body: Value = serde_json::from_slice(data).map_err(|e| format!("Некорректный JSON webhook: {e}"))?;
    let order_id = body
        .get("order_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "В webhook нет order_id".to_string())?;
    if body.get("status").and_then(|v| v.as_str()).unwrap_or("") != "paid" {
        return Err("Webhook не подтверждает оплату (status != paid)".into());
    }
    let order = app.db.get_order(order_id).ok_or_else(|| "Заказ не найден".to_string())?;
    if let Some(amount) = body.get("amount_kopecks").and_then(|v| v.as_i64()) {
        if amount != order.amount_kopecks {
            return Err("Сумма в webhook не совпадает с суммой заказа".into());
        }
    }
    let payment_id = body.get("payment_id").and_then(|v| v.as_str());
    fulfill_order(app, order_id, payment_id)
}

/// Идемпотентно отмечает заказ оплаченным, выпускает ключ, отправляет письмо и Telegram.
pub fn fulfill_order(app: &App, order_id: &str, payment_id: Option<&str>) -> Result<Order, String> {
    let Some((mut order, _newly)) = app.db.mark_paid_and_get(order_id, payment_id, now_unix())? else {
        return Err("Заказ не найден".into());
    };
    if order.status != "paid" {
        return Err("Не удалось перевести заказ в статус paid".into());
    }
    let product = app
        .catalog
        .products
        .iter()
        .find(|p| p.id == order.product_id)
        .cloned()
        .ok_or_else(|| "Товар заказа отсутствует в каталоге".to_string())?;

    if order.license_key.as_deref().map(|s| s.is_empty()).unwrap_or(true) {
        let key = crate::license::sign_order_key(
            &app.license_seed,
            app.wallscape_license_seed.as_ref(),
            &product,
            &order,
        )?;
        app.db.set_license(order_id, &key)?;
        order.license_key = Some(key);
    }

    if !order.delivered {
        match crate::email::send_order_email(app, &order) {
            Ok(()) => {
                let _ = app.db.mark_delivered(order_id);
            }
            Err(e) => {
                eprintln!("[email] Ошибка доставки письма по заказу {order_id}: {e}");
                let _ = app.db.set_delivery_error(order_id, &e);
            }
        }
    }

    if let Some(chat_id) = order.telegram_chat_id {
        crate::telegram::notify_paid(app, chat_id, &order);
    }

    app.db.get_order(order_id).ok_or_else(|| "Заказ не найден после выдачи".to_string())
}
