//! Голосовой режим: микрофон → распознавание речи (Yandex SpeechKit) → AI → озвучка.

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{ai, audio, net};
use crate::core::config::AppSettings;
use crate::data::AppState;

/// Показать окно голосового режима; start — сразу начать слушать.
pub fn open<R: Runtime>(app: &AppHandle<R>, start: bool) {
    if !super::radial::show_centered(app, "voice", 480, 470) {
        return;
    }
    if start {
        let _ = app.emit("voice-start", ());
    }
}

#[tauri::command]
pub fn cmd_voice_open(app: AppHandle, start: Option<bool>) {
    open(&app, start.unwrap_or(false));
}

#[tauri::command]
pub fn cmd_voice_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window("voice") {
        let _ = w.hide();
    }
}

fn pcm16_bytes(samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for v in samples {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Записать голос с микрофона (до 8 с, остановка по паузе) и распознать речь.
#[tauri::command]
pub async fn cmd_voice_listen(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let key = settings.stt_api_key.trim().to_string();
    if key.is_empty() {
        return Err(
            "Укажите API-ключ Yandex SpeechKit в настройках голосового режима (⚙ в окне голоса)".into(),
        );
    }
    let samples = audio::record("mic", 8.0, true)?;
    if samples.len() < 1600 {
        return Err("Микрофон не записал звук — проверьте доступ к микрофону".into());
    }
    let pcm = pcm16_bytes(&samples);
    let url = "https://stt.api.cloud.yandex.net/speech/v1/stt:recognize?lang=ru-RU&format=lpcm&sampleRateHertz=16000";
    let out = net::post_raw(
        url,
        &[("Authorization", format!("Api-Key {key}"))],
        "application/octet-stream",
        &pcm,
        "45",
    )?;
    let v: serde_json::Value = serde_json::from_slice(&out)
        .map_err(|e| format!("Некорректный ответ SpeechKit: {e}"))?;
    if let Some(err) = v.get("error_message").and_then(|x| x.as_str()) {
        return Err(format!("SpeechKit: {err}"));
    }
    let text = v
        .get("result")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if text.is_empty() {
        return Err("Речь не распознана — попробуйте ещё раз".into());
    }
    Ok(text)
}

/// Задать вопрос AI-провайдеру из голосового режима.
#[tauri::command]
pub async fn cmd_voice_ask(
    state: State<'_, Arc<AppState>>,
    text: String,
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
    ai::ask(&settings, &q)
}

/// Озвучить текст (SpeechKit или голоса Windows).
#[tauri::command]
pub async fn cmd_voice_speak(
    state: State<'_, Arc<AppState>>,
    text: String,
) -> Result<(), String> {
    let t = text.trim().to_string();
    if t.is_empty() {
        return Ok(());
    }
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    speak(&settings, &t)
}

fn speak(settings: &AppSettings, text: &str) -> Result<(), String> {
    let provider = settings.tts_provider.trim().to_lowercase();
    let key = settings.stt_api_key.trim();
    let use_yandex = match provider.as_str() {
        "yandex" => true,
        "windows" => false,
        _ => !key.is_empty(), // auto: Яндекс, если есть ключ SpeechKit
    };
    if use_yandex {
        if key.is_empty() {
            return Err("Для озвучки Яндекс SpeechKit укажите API-ключ SpeechKit".into());
        }
        match speak_yandex(settings, text, key) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if provider == "yandex" {
                    return Err(e);
                }
                // auto: если облако не сработало, пробуем локальные голоса Windows
                return speak_windows(text);
            }
        }
    }
    speak_windows(text)
}

fn form_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn speak_yandex(settings: &AppSettings, text: &str, key: &str) -> Result<(), String> {
    let voice = {
        let v = settings.tts_voice.trim();
        if v.is_empty() {
            "alena"
        } else {
            v
        }
    };
    let body = format!(
        "text={}&lang=ru-RU&voice={}&format=lpcm&sampleRateHertz=48000",
        form_encode(text),
        form_encode(voice)
    );
    let out = net::post_raw(
        "https://tts.api.cloud.yandex.net/speech/v1/tts:synthesize",
        &[("Authorization", format!("Api-Key {key}"))],
        "application/x-www-form-urlencoded",
        body.as_bytes(),
        "45",
    )?;
    if out.is_empty() {
        return Err("SpeechKit вернул пустой ответ озвучки".into());
    }
    if out[0] == b'{' {
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap_or_default();
        let msg = v
            .get("error_message")
            .and_then(|x| x.as_str())
            .unwrap_or("ошибка синтеза речи");
        return Err(format!("SpeechKit озвучка: {msg}"));
    }
    // lpcm 16 бит моно 48 кГц → WAV
    let mut samples: Vec<i16> = Vec::with_capacity(out.len() / 2);
    for chunk in out.chunks_exact(2) {
        samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
    }
    let wav = audio::wav_pcm16(&samples, 48000);
    play_wav_bytes(&wav)
}

/// Проиграть WAV-файл через PlaySound (синхронно, без внешних плееров).
pub fn play_wav_bytes(wav: &[u8]) -> Result<(), String> {
    let path = std::env::temp_dir().join(format!("deskpilot-tts-{}.wav", net::now_stamp()));
    std::fs::write(&path, wav).map_err(|e| format!("Не удалось сохранить озвучку: {e}"))?;
    #[cfg(windows)]
    let res = {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Media::Audio::{PlaySoundW, SND_FILENAME, SND_FLAGS};
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let ok = unsafe { PlaySoundW(PCWSTR(wide.as_ptr()), None, SND_FLAGS(SND_FILENAME.0)) };
        if ok.as_bool() {
            Ok(())
        } else {
            Err("Не удалось воспроизвести озвучку".to_string())
        }
    };
    #[cfg(not(windows))]
    let res: Result<(), String> = {
        let _ = wav;
        Err("Озвучка поддерживается только в Windows".into())
    };
    let _ = std::fs::remove_file(&path);
    res
}

/// Озвучка через голоса Windows (System.Speech через PowerShell, скрытое окно).
fn speak_windows(text: &str) -> Result<(), String> {
    let stamp = net::now_stamp();
    let txt_path = std::env::temp_dir().join(format!("deskpilot-voice-{stamp}.txt"));
    std::fs::write(&txt_path, text.as_bytes())
        .map_err(|e| format!("Не удалось подготовить озвучку: {e}"))?;
    let script = format!(
        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; try {{ $s.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::NotSet, [System.Speech.Synthesis.VoiceAge]::NotSet, 0, [System.Globalization.CultureInfo]::GetCultureInfo('ru-RU')) }} catch {{}}; $t = [IO.File]::ReadAllText('{p}', [Text.Encoding]::UTF8); $s.Speak($t); $s.Dispose()",
        p = txt_path.display()
    );
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script]);
    crate::shell::hide_console(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить озвучку Windows: {e}"))?;
    let _ = std::fs::remove_file(&txt_path);
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Озвучка Windows не сработала: {}",
            err.lines().last().unwrap_or("ошибка").trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_encode_handles_cyrillic_and_spaces() {
        assert_eq!(form_encode("привет мир"), "%D0%BF%D1%80%D0%B8%D0%B2%D0%B5%D1%82+%D0%BC%D0%B8%D1%80");
        assert_eq!(form_encode("ab-1_.~"), "ab-1_.~");
    }

    #[test]
    fn pcm_bytes_are_little_endian() {
        let b = pcm16_bytes(&[1i16, -1i16, 255i16]);
        assert_eq!(b, vec![1, 0, 255, 255, 255, 0]);
    }
}
