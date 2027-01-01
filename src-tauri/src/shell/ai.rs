//! AI-провайдеры для голосового режима: OpenAI-совместимый API (включая Ollama),
//! GigaChat (OAuth client_id:client_secret) и YandexGPT (API-ключ + Folder ID).

use serde_json::json;

use super::net;
use crate::core::config::AppSettings;

fn default_prompt() -> &'static str {
    "Ты — голосовой помощник DeskPilot. Отвечай кратко, по-русски, 1–3 предложениями."
}

fn sys_prompt(settings: &AppSettings) -> String {
    let p = settings.ai_system_prompt.trim();
    if p.is_empty() {
        default_prompt().to_string()
    } else {
        p.to_string()
    }
}

fn valid_url(u: &str) -> bool {
    u.starts_with("https://") || u.starts_with("http://127.0.0.1") || u.starts_with("http://localhost")
}

fn uuid_v4() -> String {
    use rand_core::{OsRng, RngCore};
    let mut b = [0u8; 16];
    let mut rng = OsRng;
    rng.fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

/// Задать вопрос AI-провайдеру и получить текстовый ответ.
pub fn ask(settings: &AppSettings, text: &str) -> Result<String, String> {
    let q = text.trim();
    if q.is_empty() {
        return Err("Пустой запрос".into());
    }
    match settings.ai_provider.trim().to_lowercase().as_str() {
        "gigachat" => gigachat(settings, q),
        "yandexgpt" => yandexgpt(settings, q),
        _ => openai_compat(settings, q),
    }
}

fn openai_compat(settings: &AppSettings, text: &str) -> Result<String, String> {
    let key = settings.ai_api_key.trim();
    let base = {
        let b = settings.ai_base_url.trim().trim_end_matches('/');
        if b.is_empty() {
            "https://api.openai.com/v1".to_string()
        } else {
            b.to_string()
        }
    };
    if !valid_url(&base) {
        return Err("Базовый URL AI-провайдера должен начинаться с https:// (или http://localhost для Ollama)".into());
    }
    let local = base.contains("localhost") || base.contains("127.0.0.1");
    if key.is_empty() && !local {
        return Err("Укажите API-ключ AI-провайдера в настройках голосового режима (⚙ в окне голоса)".into());
    }
    let model = {
        let m = settings.ai_model.trim();
        if m.is_empty() {
            "gpt-4o-mini".to_string()
        } else {
            m.to_string()
        }
    };
    let body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": sys_prompt(settings) },
            { "role": "user", "content": text }
        ]
    });
    let mut headers: Vec<(&str, String)> = Vec::new();
    if !key.is_empty() {
        headers.push(("Authorization", format!("Bearer {key}")));
    }
    let url = format!("{base}/chat/completions");
    let v = net::post_json(&url, &headers, &body, "60")?;
    if let Some(err) = v.pointer("/error/message").and_then(|x| x.as_str()) {
        return Err(format!("AI-провайдер вернул ошибку: {err}"));
    }
    let content = v
        .pointer("/choices/0/message/content")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if content.is_empty() {
        return Err("AI-провайдер вернул пустой ответ".into());
    }
    Ok(content)
}

fn gigachat(settings: &AppSettings, text: &str) -> Result<String, String> {
    use base64::Engine as _;
    let creds = settings.ai_api_key.trim();
    if creds.is_empty() {
        return Err("Для GigaChat укажите ключ авторизации в формате client_id:client_secret".into());
    }
    let Some((client_id, secret)) = creds.split_once(':') else {
        return Err("Ключ GigaChat должен иметь вид client_id:client_secret".into());
    };
    let basic = base64::engine::general_purpose::STANDARD
        .encode(format!("{}:{}", client_id.trim(), secret.trim()));
    let oauth = net::post_raw(
        "https://ngw.devices.sberbank.ru:9443/api/v2/oauth",
        &[
            ("Authorization", format!("Basic {basic}")),
            ("RqUID", uuid_v4()),
            ("Accept", "application/json".to_string()),
        ],
        "application/x-www-form-urlencoded",
        b"scope=GIGACHAT_API_PERS",
        "30",
    )?;
    let ov: serde_json::Value =
        serde_json::from_slice(&oauth).map_err(|e| format!("Некорректный ответ авторизации GigaChat: {e}"))?;
    let token = ov.get("access_token").and_then(|x| x.as_str()).unwrap_or("");
    if token.is_empty() {
        let msg = ov
            .get("error_description")
            .and_then(|x| x.as_str())
            .or_else(|| ov.get("message").and_then(|x| x.as_str()))
            .unwrap_or("нет access_token");
        return Err(format!("GigaChat: не удалось авторизоваться ({msg})"));
    }
    let base = {
        let b = settings.ai_base_url.trim().trim_end_matches('/');
        if b.is_empty() {
            "https://gigachat.devices.sberbank.ru/api/v1".to_string()
        } else {
            b.to_string()
        }
    };
    if !valid_url(&base) {
        return Err("Базовый URL GigaChat должен начинаться с https://".into());
    }
    let model = {
        let m = settings.ai_model.trim();
        if m.is_empty() {
            "GigaChat".to_string()
        } else {
            m.to_string()
        }
    };
    let body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": sys_prompt(settings) },
            { "role": "user", "content": text }
        ]
    });
    let v = net::post_json(
        &format!("{base}/chat/completions"),
        &[
            ("Authorization", format!("Bearer {token}")),
            ("RqUID", uuid_v4()),
        ],
        &body,
        "60",
    )?;
    if let Some(err) = v.pointer("/message").and_then(|x| x.as_str()) {
        if v.get("choices").is_none() {
            return Err(format!("GigaChat: {err}"));
        }
    }
    let content = v
        .pointer("/choices/0/message/content")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if content.is_empty() {
        return Err("GigaChat вернул пустой ответ".into());
    }
    Ok(content)
}

fn yandexgpt(settings: &AppSettings, text: &str) -> Result<String, String> {
    let key = settings.ai_api_key.trim();
    let folder = settings.ai_folder_id.trim();
    if key.is_empty() {
        return Err("Для YandexGPT укажите API-ключ".into());
    }
    if folder.is_empty() {
        return Err("Для YandexGPT укажите Folder ID (идентификатор каталога Yandex Cloud)".into());
    }
    let base = {
        let b = settings.ai_base_url.trim().trim_end_matches('/');
        if b.is_empty() {
            "https://llm.api.cloud.yandex.net".to_string()
        } else {
            b.to_string()
        }
    };
    if !valid_url(&base) {
        return Err("Базовый URL YandexGPT должен начинаться с https://".into());
    }
    let model_name = {
        let m = settings.ai_model.trim();
        if m.is_empty() {
            "yandexgpt-lite".to_string()
        } else {
            m.to_string()
        }
    };
    let url = format!("{base}/foundationModels/v1/completion");
    let body = json!({
        "modelUri": format!("gpt://{folder}/{model_name}"),
        "completionOptions": { "stream": false, "temperature": 0.6, "maxTokens": 400 },
        "messages": [
            { "role": "system", "text": sys_prompt(settings) },
            { "role": "user", "text": text }
        ]
    });
    let v = net::post_json(
        &url,
        &[
            ("Authorization", format!("Api-Key {key}")),
            ("x-folder-id", folder.to_string()),
        ],
        &body,
        "60",
    )?;
    if let Some(err) = v.pointer("/error/message").and_then(|x| x.as_str()) {
        return Err(format!("YandexGPT: {err}"));
    }
    let content = v
        .pointer("/result/alternatives/0/message/text")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if content.is_empty() {
        return Err("YandexGPT вернул пустой ответ".into());
    }
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_has_v4_shape() {
        let u = uuid_v4();
        assert_eq!(u.len(), 36);
        assert_eq!(u.as_bytes()[14], b'4');
        assert!(matches!(u.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    }

    #[test]
    fn system_prompt_falls_back_to_default() {
        let mut s = AppSettings::default();
        assert!(sys_prompt(&s).contains("DeskPilot"));
        s.ai_system_prompt = "Будь пиратом".into();
        assert_eq!(sys_prompt(&s), "Будь пиратом");
        assert!(!valid_url("ftp://example.com"));
        assert!(valid_url("http://localhost:11434/v1"));
    }

    #[test]
    fn missing_keys_give_clear_errors() {
        let mut s = AppSettings::default();
        s.ai_api_key.clear();
        let e = ask(&s, "привет").unwrap_err();
        assert!(e.contains("API-ключ"));
        s.ai_provider = "gigachat".into();
        assert!(ask(&s, "привет").unwrap_err().contains("client_id:client_secret"));
        s.ai_provider = "yandexgpt".into();
        assert!(ask(&s, "").unwrap_err().contains("Пустой запрос"));
        assert!(ask(&s, "привет").unwrap_err().contains("API-ключ"));
    }
}
