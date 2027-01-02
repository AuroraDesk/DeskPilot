//! Распознавание музыки: поиск по тексту/строке из песни через каталог Яндекс Музыки
//! и распознавание по звуку (запись 10 секунд → сервис AudD, нужен api_token).

use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{audio, net};
use crate::data::AppState;

/// Быстрый «Шазам»: показать главное окно на вкладке «Шазам» и запустить распознавание по звуку.
pub fn shazam_open<R: Runtime>(app: &AppHandle<R>) {
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.eval(
            "try{document.querySelector('.nav-item[data-tab=\"music\"]').click();}catch(e){}",
        );
        let _ = m.show();
        let _ = m.set_focus();
    }
    let _ = app.emit("music-shazam-start", ());
}

/// Открыть раздел «Шазам» (без автозапуска записи).
#[tauri::command]
pub fn cmd_music_open_shazam(app: AppHandle) {
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.eval(
            "try{document.querySelector('.nav-item[data-tab=\"music\"]').click();}catch(e){}",
        );
        let _ = m.show();
        let _ = m.set_focus();
    }
}

#[derive(Clone, Serialize)]
pub struct MusicTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub link: String,
    pub cover: String,
}

#[derive(Clone, Serialize)]
pub struct MusicMatch {
    pub found: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub link: String,
    pub message: String,
}

fn str_of(v: &Value, key: &str) -> String {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}

fn id_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Разбирает ответ поиска Яндекс Музыки в список треков (до 8 штук).
pub fn parse_yandex_tracks(v: &Value) -> Vec<MusicTrack> {
    let mut out: Vec<MusicTrack> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let items = v
        .pointer("/result/tracks/results")
        .and_then(|x| x.as_array());
    let Some(items) = items else {
        return out;
    };
    for t in items {
        let title = str_of(t, "title");
        if title.is_empty() {
            continue;
        }
        let artist = t
            .get("artists")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        if artist.is_empty() {
            continue;
        }
        let dedupe = format!("{}|{}", artist.to_lowercase(), title.to_lowercase());
        if seen.contains(&dedupe) {
            continue;
        }
        seen.push(dedupe);
        let album_obj = t
            .get("albums")
            .and_then(|a| a.as_array())
            .and_then(|a| a.first());
        let album = album_obj.map(|a| str_of(a, "title")).unwrap_or_default();
        let album_id = id_of(album_obj.and_then(|a| a.get("id")));
        let track_id = id_of(t.get("id"));
        let link = if !album_id.is_empty() && !track_id.is_empty() {
            format!("https://music.yandex.ru/album/{album_id}/track/{track_id}")
        } else {
            String::new()
        };
        let cover = album_obj
            .and_then(|a| a.get("coverUri"))
            .and_then(|x| x.as_str())
            .map(|u| {
                if u.trim().is_empty() {
                    String::new()
                } else {
                    format!("https://{}", u.trim().replace("%%", "400x400"))
                }
            })
            .unwrap_or_default();
        out.push(MusicTrack {
            title,
            artist,
            album,
            link,
            cover,
        });
        if out.len() >= 8 {
            break;
        }
    }
    out
}

/// Разбирает ответ AudD.
pub fn parse_audd(v: &Value) -> MusicMatch {
    let empty = |msg: String| MusicMatch {
        found: false,
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        link: String::new(),
        message: msg,
    };
    let status = str_of(v, "status");
    if status != "success" {
        let msg = v
            .pointer("/error/error_message")
            .and_then(|x| x.as_str())
            .or_else(|| v.get("error").and_then(|x| x.as_str()))
            .map(|s| s.to_string())
            .unwrap_or_else(|| "Сервис распознавания вернул ошибку".to_string());
        return empty(msg);
    }
    let Some(r) = v.get("result").filter(|r| r.is_object()) else {
        return empty("Трек не распознан — проверьте, что музыка играет громко, и повторите".to_string());
    };
    let title = str_of(r, "title");
    let artist = str_of(r, "artist");
    if title.is_empty() && artist.is_empty() {
        return empty("Трек не распознан".to_string());
    }
    MusicMatch {
        found: true,
        title,
        artist,
        album: str_of(r, "album"),
        link: str_of(r, "song_link"),
        message: String::new(),
    }
}

/// Поиск трека по тексту песни или названию.
#[tauri::command]
pub async fn cmd_music_search_text(query: String) -> Result<Vec<MusicTrack>, String> {
    let q = query.trim();
    if q.chars().count() < 2 {
        return Err("Введите название или строку из песни (минимум 2 символа)".into());
    }
    let v = net::get_json(
        "https://api.music.yandex.net/search",
        &[("text", q), ("type", "all"), ("page", "0")],
        &[("User-Agent", "DeskPilot")],
        "20",
    )?;
    let tracks = parse_yandex_tracks(&v);
    if tracks.is_empty() {
        return Err("Ничего не найдено — попробуйте изменить запрос".into());
    }
    Ok(tracks)
}

/// Записать 10 секунд звука и распознать трек через AudD.
#[tauri::command]
pub async fn cmd_music_recognize(
    state: State<'_, Arc<AppState>>,
    source: Option<String>,
) -> Result<MusicMatch, String> {
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let token = settings.music_api_token.trim().to_string();
    if token.is_empty() {
        return Err(
            "Для распознавания по звуку укажите токен сервиса AudD (api.audd.io) в карточке «Распознавание музыки»"
                .into(),
        );
    }
    let src = source.unwrap_or_else(|| settings.music_source.clone());
    let src = if src == "mic" { "mic" } else { "loopback" };
    let samples = audio::record(src, 10.0, false)?;
    if samples.is_empty() {
        return Err("Не удалось записать звук".into());
    }
    let wav = audio::wav_pcm16(&samples, audio::TARGET_RATE);
    let path = std::env::temp_dir().join(format!("deskpilot-music-{}.wav", net::now_stamp()));
    std::fs::write(&path, &wav).map_err(|e| format!("Не удалось сохранить запись: {e}"))?;
    let res = net::post_multipart_json(
        "https://api.audd.io/",
        &[("api_token", token.as_str()), ("return", "apple_music,spotify")],
        "file",
        &path,
        "45",
    );
    let _ = std::fs::remove_file(&path);
    let v = res?;
    Ok(parse_audd(&v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_yandex_tracks_from_search_response() {
        let v = json!({
            "result": {
                "tracks": {
                    "results": [
                        {
                            "id": 59219842,
                            "title": "Пусть всегда будет солнце",
                            "artists": [{ "name": "Большой детский хор" }],
                            "albums": [{ "id": 9057233, "title": "Песни", "coverUri": "avatars.yandex.net/x/%%" }]
                        },
                        {
                            "id": 1,
                            "title": "",
                            "artists": [{ "name": "Кто-то" }],
                            "albums": []
                        }
                    ]
                }
            }
        });
        let tracks = parse_yandex_tracks(&v);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].artist, "Большой детский хор");
        assert_eq!(tracks[0].link, "https://music.yandex.ru/album/9057233/track/59219842");
        assert_eq!(tracks[0].cover, "https://avatars.yandex.net/x/400x400");
    }

    #[test]
    fn parses_audd_success_null_and_error() {
        let ok = parse_audd(&json!({
            "status": "success",
            "result": { "artist": "Кипелов", "title": "Я свободен", "album": "Заставка", "song_link": "https://x" }
        }));
        assert!(ok.found);
        assert_eq!(ok.title, "Я свободен");
        assert_eq!(ok.link, "https://x");

        let none = parse_audd(&json!({ "status": "success", "result": null }));
        assert!(!none.found);
        assert!(!none.message.is_empty());

        let err = parse_audd(&json!({ "status": "error", "error": { "error_message": "Нет токена" } }));
        assert!(!err.found);
        assert!(err.message.contains("Нет токена"));
    }
}
