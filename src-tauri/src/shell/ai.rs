//! AI-провайдеры для голосового режима: OpenAI-совместимый API (включая Ollama),
//! GigaChat (OAuth client_id:client_secret) и YandexGPT (API-ключ + Folder ID).

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::State;

use super::net;
use crate::core::config::{AiAgent, AppSettings};
use crate::data::AppState;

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

/// Реплика истории чата (role: "user" | "assistant").
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String,
    pub content: String,
}

/// Найти выбранного пользовательского AI-агента: explicit — выбор из чата,
/// иначе активный агент голосового режима из настроек.
fn pick_agent<'a>(settings: &'a AppSettings, explicit: Option<&str>) -> Result<Option<&'a AiAgent>, String> {
    let key = match explicit {
        Some(v) => v.trim().to_string(),
        None => settings.ai_agent.trim().to_string(),
    };
    if key.is_empty() || key == "builtin" {
        return Ok(None);
    }
    match settings.ai_agents.iter().find(|a| a.id == key || a.name.eq_ignore_ascii_case(&key)) {
        Some(a) => Ok(Some(a)),
        None => Err(format!(
            "AI-агент «{key}» не найден — выберите другого агента в настройках голосового режима"
        )),
    }
}

/// Сообщения для OpenAI-совместимых API и GigaChat: системная подсказка,
/// последние 16 реплик истории и новый вопрос.
fn openai_messages(system: &str, history: &[ChatTurn], text: &str) -> Vec<serde_json::Value> {
    let mut msgs = vec![json!({ "role": "system", "content": system })];
    let start = history.len().saturating_sub(16);
    for t in &history[start..] {
        let content: String = t.content.trim().chars().take(4000).collect();
        if content.is_empty() {
            continue;
        }
        let role = if t.role.trim().eq_ignore_ascii_case("assistant") { "assistant" } else { "user" };
        msgs.push(json!({ "role": role, "content": content }));
    }
    msgs.push(json!({ "role": "user", "content": text }));
    msgs
}

/// Общий запрос к OpenAI-совместимому API (встроенный провайдер или свой агент).
fn openai_request(
    base: &str,
    key: &str,
    model: &str,
    system: &str,
    history: &[ChatTurn],
    text: &str,
    who_gen: &str,
    who_nom: &str,
) -> Result<String, String> {
    let base = base.trim().trim_end_matches('/');
    let base = if base.is_empty() { "https://api.openai.com/v1" } else { base };
    if !valid_url(base) {
        return Err(format!(
            "Базовый URL {who_gen} должен начинаться с https:// (или http://localhost для локальных серверов)"
        ));
    }
    let local = base.contains("localhost") || base.contains("127.0.0.1");
    let key = key.trim();
    if key.is_empty() && !local {
        return Err(format!(
            "Укажите API-ключ {who_gen} в настройках голосового режима (⚙ в окне голоса)"
        ));
    }
    let model = if model.trim().is_empty() { "gpt-4o-mini" } else { model.trim() };
    let body = json!({ "model": model, "messages": openai_messages(system, history, text) });
    let mut headers: Vec<(&str, String)> = Vec::new();
    if !key.is_empty() {
        headers.push(("Authorization", format!("Bearer {key}")));
    }
    let url = format!("{base}/chat/completions");
    let v = net::post_json(&url, &headers, &body, "60")?;
    if let Some(err) = v.pointer("/error/message").and_then(|x| x.as_str()) {
        return Err(format!("Ошибка {who_gen}: {err}"));
    }
    let content = v
        .pointer("/choices/0/message/content")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if content.is_empty() {
        return Err(format!("{who_nom} вернул пустой ответ"));
    }
    Ok(content)
}

/// Задать вопрос встроенному AI-провайдеру (голосовой режим).
pub fn ask(settings: &AppSettings, text: &str) -> Result<String, String> {
    ask_chat(settings, &[], text, None)
}

/// Вопрос с историей и явным выбором агента (None — активный агент/встроенный провайдер,
/// Some("") или Some("builtin") — принудительно встроенный провайдер).
pub fn ask_chat(
    settings: &AppSettings,
    history: &[ChatTurn],
    text: &str,
    agent: Option<&str>,
) -> Result<String, String> {
    let q = text.trim();
    if q.is_empty() {
        return Err("Пустой запрос".into());
    }
    if let Some(a) = pick_agent(settings, agent)? {
        let sys = if a.system_prompt.trim().is_empty() {
            sys_prompt(settings)
        } else {
            a.system_prompt.trim().to_string()
        };
        let who_gen = format!("агента «{}»", a.name);
        let who_nom = format!("Агент «{}»", a.name);
        return openai_request(&a.base_url, &a.api_key, &a.model, &sys, history, q, &who_gen, &who_nom);
    }
    match settings.ai_provider.trim().to_lowercase().as_str() {
        "gigachat" => gigachat(settings, history, q),
        "yandexgpt" => yandexgpt(settings, history, q),
        _ => openai_compat(settings, history, q),
    }
}

fn openai_compat(settings: &AppSettings, history: &[ChatTurn], text: &str) -> Result<String, String> {
    let sys = sys_prompt(settings);
    openai_request(
        &settings.ai_base_url,
        &settings.ai_api_key,
        &settings.ai_model,
        &sys,
        history,
        text,
        "AI-провайдера",
        "AI-провайдер",
    )
}

fn gigachat(settings: &AppSettings, history: &[ChatTurn], text: &str) -> Result<String, String> {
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
    let sys = sys_prompt(settings);
    let body = json!({
        "model": model,
        "messages": openai_messages(&sys, history, text)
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

fn yandexgpt(settings: &AppSettings, history: &[ChatTurn], text: &str) -> Result<String, String> {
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
    let mut msgs = vec![json!({ "role": "system", "text": sys_prompt(settings) })];
    let start = history.len().saturating_sub(16);
    for t in &history[start..] {
        let content: String = t.content.trim().chars().take(4000).collect();
        if content.is_empty() {
            continue;
        }
        let role = if t.role.trim().eq_ignore_ascii_case("assistant") { "assistant" } else { "user" };
        msgs.push(json!({ "role": role, "text": content }));
    }
    msgs.push(json!({ "role": "user", "text": text }));
    let body = json!({
        "modelUri": format!("gpt://{folder}/{model_name}"),
        "completionOptions": { "stream": false, "temperature": 0.6, "maxTokens": 400 },
        "messages": msgs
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

/// Вопрос AI из окна чата («AI-ассистент»): выбранный агент или встроенный провайдер.
#[tauri::command]
pub async fn cmd_ai_chat(
    state: State<'_, Arc<AppState>>,
    text: String,
    history: Option<Vec<ChatTurn>>,
    agent: Option<String>,
) -> Result<String, String> {
    let q = text.trim().to_string();
    if q.is_empty() {
        return Err("Пустой запрос".into());
    }
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let hist = history.unwrap_or_default();
    ask_chat(&settings, &hist, &q, agent.as_deref())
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

    #[test]
    fn custom_agent_is_selected_and_validated() {
        let mut s = AppSettings::default();
        s.ai_agents = vec![AiAgent {
            id: "a1".into(),
            name: "Мой агент".into(),
            base_url: "ftp://bad".into(),
            model: "m".into(),
            api_key: "k".into(),
            system_prompt: String::new(),
        }];
        s.ai_agent = "a1".into();
        let e = ask(&s, "привет").unwrap_err();
        assert!(e.contains("Базовый URL агента «Мой агент»"), "err: {e}");
        // Явный выбор встроенного провайдера игнорирует активного агента.
        let e2 = ask_chat(&s, &[], "привет", Some("")).unwrap_err();
        assert!(e2.contains("API-ключ AI-провайдера"), "err: {e2}");
        // Неизвестный агент — понятная ошибка.
        s.ai_agent = "missing".into();
        let e3 = ask(&s, "привет").unwrap_err();
        assert!(e3.contains("не найден"), "err: {e3}");
        // Агент без ключа на https требует ключ.
        s.ai_agents[0].base_url = "https://api.example.com/v1".into();
        s.ai_agents[0].api_key.clear();
        s.ai_agent = "a1".into();
        let e4 = ask(&s, "привет").unwrap_err();
        assert!(e4.contains("API-ключ агента"), "err: {e4}");
    }

    #[test]
    fn chat_messages_include_history_and_system() {
        let h = vec![
            ChatTurn { role: "user".into(), content: "Как дела?".into() },
            ChatTurn { role: "assistant".into(), content: "Отлично".into() },
        ];
        let msgs = openai_messages("Система", &h, "Ещё вопрос");
        assert_eq!(msgs.len(), 4);
        assert_eq!(msgs[0]["role"], "system");
        assert_eq!(msgs[1]["role"], "user");
        assert_eq!(msgs[2]["role"], "assistant");
        assert_eq!(msgs[3]["content"], "Ещё вопрос");
    }
}
