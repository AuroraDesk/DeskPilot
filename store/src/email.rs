use serde_json::json;

use crate::http_client::{abs_url, curl_json};
use crate::model::Order;
use crate::App;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Отправляет письмо покупателю. В режиме `log` пишет .eml в data/outbox,
/// в режиме `resend` отправляет через Resend API.
pub fn send_order_email(app: &App, order: &Order) -> Result<(), String> {
    let key = order.license_key.clone().unwrap_or_default();
    let dl = abs_url(&app.cfg.public_base_url, &order.download_url);
    let eula = abs_url(&app.cfg.public_base_url, &order.eula_url);
    let subject = format!("Ваш ключ {} — заказ {}", order.product_name, &order.id[..order.id.len().min(8)]);
    let text = format!(
        "Спасибо за покупку в Aurora Desk!\n\nТовар: {}\nEmail: {}\nСумма: {:.2} {}\nНомер заказа: {}\n\nЛицензионный ключ:\n{}\n\nСкачать: {}\nEULA: {}\n\nАктивация:\n{}\n\nКлюч проверяется офлайн, вводить его нужно в «Настройки → Лицензия». Не передавайте ключ третьим лицам.\n",
        order.product_name,
        order.email,
        order.amount_kopecks as f64 / 100.0,
        order.currency,
        order.id,
        key,
        dl,
        eula,
        order.instructions
    );
    let html = format!(
        "<h2>Спасибо за покупку в Aurora Desk!</h2><p><b>Товар:</b> {}<br><b>Сумма:</b> {:.2} {}<br><b>Заказ:</b> {}</p><p><b>Лицензионный ключ:</b></p><pre style=\"white-space:pre-wrap;word-break:break-all;background:#111;color:#eee;padding:12px;border-radius:8px\">{}</pre><p><a href=\"{}\">Скачать приложение</a> · <a href=\"{}\">Лицензионное соглашение (EULA)</a></p><p><b>Активация:</b><br>{}</p><p>Ключ проверяется офлайн в «Настройки → Лицензия».</p>",
        esc(&order.product_name),
        order.amount_kopecks as f64 / 100.0,
        esc(&order.currency),
        esc(&order.id),
        esc(&key),
        esc(&dl),
        esc(&eula),
        esc(&order.instructions).replace('\n', "<br>")
    );

    match app.cfg.email_provider.as_str() {
        "resend" => {
            if app.cfg.resend_api_key.trim().is_empty() {
                return Err("EMAIL_PROVIDER=resend, но не задан RESEND_API_KEY".into());
            }
            let payload = json!({
                "from": app.cfg.email_from,
                "to": [order.email],
                "subject": subject,
                "text": text,
                "html": html,
            });
            let headers = vec![(
                "Authorization".to_string(),
                format!("Bearer {}", app.cfg.resend_api_key.trim()),
            )];
            let (code, value) = curl_json(
                "POST",
                "https://api.resend.com/emails",
                &headers,
                Some(&payload),
                "30",
            )?;
            if !(200..300).contains(&code) {
                return Err(format!("Resend вернул ошибку {code}: {}", value));
            }
            Ok(())
        }
        _ => {
            let outbox = app.cfg.data_dir.join("outbox");
            std::fs::create_dir_all(&outbox)
                .map_err(|e| format!("Не удалось создать outbox: {e}"))?;
            let path = outbox.join(format!("{}.eml", order.id));
            let eml = format!(
                "From: {}\r\nTo: {}\r\nSubject: =?UTF-8?B?{}?=\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\n{}",
                app.cfg.email_from,
                order.email,
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, subject.as_bytes()),
                text
            );
            std::fs::write(&path, eml).map_err(|e| format!("Не удалось записать письмо: {e}"))?;
            eprintln!("[email:log] Письмо для {} сохранено: {}", order.email, path.display());
            Ok(())
        }
    }
}
