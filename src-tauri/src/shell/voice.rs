//! Голосовой режим: микрофон → распознавание речи (Yandex SpeechKit) → AI → озвучка.

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use super::{ai, audio, net};
use crate::core::config::AppSettings;
use crate::data::AppState;

/// Показать окно голосового режима; start — сразу начать слушать,
/// voice_mode — запустить непрерывный Voice Mode (слушаю → отвечаю → слушаю).
pub fn open<R: Runtime>(app: &AppHandle<R>, start: bool) {
    open_mode(app, start, false);
}

pub fn open_mode<R: Runtime>(app: &AppHandle<R>, start: bool, voice_mode: bool) {
    if !super::radial::show_centered(app, "voice", 560, 640) {
        return;
    }
    if voice_mode {
        let _ = app.emit("voice-mode-start", ());
    } else if start {
        let _ = app.emit("voice-start", ());
    }
}

#[tauri::command]
pub fn cmd_voice_open(app: AppHandle, start: Option<bool>, voice_mode: Option<bool>) {
    open_mode(&app, start.unwrap_or(false), voice_mode.unwrap_or(false));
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
/// Движок: Yandex SpeechKit (stt_api_key) или локальный whisper.cpp (stt_engine = "whisper").
#[tauri::command]
pub async fn cmd_voice_listen(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let engine = settings.stt_engine.trim().to_lowercase();
    if engine == "whisper" {
        if settings.whisper_exe.trim().is_empty() || settings.whisper_model.trim().is_empty() {
            return Err(
                "Для локального распознавания укажите путь к whisper-cli.exe и модели ggml-*.bin в настройках голосового режима (⚙ в окне голоса)".into(),
            );
        }
    } else if settings.stt_api_key.trim().is_empty() {
        return Err(
            "Укажите API-ключ Yandex SpeechKit в настройках голосового режима (⚙ в окне голоса) или выберите локальный whisper.cpp".into(),
        );
    }
    let samples = audio::record("mic", 8.0, true)?;
    if samples.len() < 1600 {
        return Err("Микрофон не записал звук — проверьте доступ к микрофону".into());
    }
    if engine == "whisper" {
        transcribe_whisper(&settings, &samples)
    } else {
        transcribe_yandex(&settings, &samples)
    }
}

fn transcribe_yandex(settings: &AppSettings, samples: &[i16]) -> Result<String, String> {
    let key = settings.stt_api_key.trim().to_string();
    let pcm = pcm16_bytes(samples);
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

/// Локальное распознавание через whisper.cpp: WAV 16 кГц → whisper-cli -otxt.
fn transcribe_whisper(settings: &AppSettings, samples: &[i16]) -> Result<String, String> {
    let exe = settings.whisper_exe.trim();
    let model = settings.whisper_model.trim();
    let lang = {
        let l = settings.stt_lang.trim();
        if l.is_empty() {
            "ru"
        } else {
            l
        }
    };
    let stamp = net::now_stamp();
    let dir = std::env::temp_dir();
    let wav_path = dir.join(format!("deskpilot-whisper-{stamp}.wav"));
    let prefix = dir.join(format!("deskpilot-whisper-{stamp}"));
    let out_txt = dir.join(format!("deskpilot-whisper-{stamp}.txt"));
    let wav = audio::wav_pcm16(samples, audio::TARGET_RATE);
    std::fs::write(&wav_path, &wav)
        .map_err(|e| format!("Не удалось сохранить запись для whisper: {e}"))?;
    let wav_s = wav_path.to_string_lossy().to_string();
    let pref_s = prefix.to_string_lossy().to_string();
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["-m", model, "-f", wav_s.as_str(), "-l", lang, "-nt", "-otxt", "-of", pref_s.as_str()]);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::piped());
    crate::shell::hide_console(&mut cmd);
    let out = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            let _ = std::fs::remove_file(&wav_path);
            return Err(format!("Не удалось запустить whisper.cpp ({exe}): {e}"));
        }
    };
    let _ = std::fs::remove_file(&wav_path);
    let text = std::fs::read_to_string(&out_txt).unwrap_or_default();
    let _ = std::fs::remove_file(&out_txt);
    if !out.status.success() && text.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = err.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
        let mut last: Vec<&str> = tail.iter().rev().take(3).cloned().collect();
        last.reverse();
        return Err(format!("whisper.cpp завершился с ошибкой: {}", last.join(" ")));
    }
    let joined = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let result = joined.trim().to_string();
    if result.is_empty() {
        return Err("Речь не распознана — попробуйте ещё раз".into());
    }
    Ok(result)
}

/// Задать вопрос AI-провайдеру из голосового режима.
/// history — история диалога Voice Mode (последние реплики), чтобы ассистент помнил контекст.
#[tauri::command]
pub async fn cmd_voice_ask(
    state: State<'_, Arc<AppState>>,
    text: String,
    history: Option<Vec<ai::ChatTurn>>,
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
    ai::ask_chat(&settings, &hist, &q, None)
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
    let piper_ready = !settings.piper_exe.trim().is_empty() && !settings.piper_model.trim().is_empty();
    match provider.as_str() {
        "yandex" => {
            if key.is_empty() {
                return Err("Для озвучки Яндекс SpeechKit укажите API-ключ SpeechKit".into());
            }
            speak_yandex(settings, text, key)
        }
        "windows" => speak_windows(text),
        "piper" => speak_piper(settings, text),
        _ => {
            // auto: сначала Яндекс (если есть ключ), затем Piper (если указан), затем голоса Windows
            if !key.is_empty() {
                if speak_yandex(settings, text, key).is_ok() {
                    return Ok(());
                }
            }
            if piper_ready {
                if speak_piper(settings, text).is_ok() {
                    return Ok(());
                }
            }
            speak_windows(text)
        }
    }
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

/// Локальная озвучка через Piper: текст в stdin → WAV → PlaySound.
fn speak_piper(settings: &AppSettings, text: &str) -> Result<(), String> {
    use std::io::Write as _;
    use std::process::Stdio;
    let exe = settings.piper_exe.trim();
    let model = settings.piper_model.trim();
    if exe.is_empty() || model.is_empty() {
        return Err(
            "Для озвучки Piper укажите путь к piper.exe и файл голоса .onnx в настройках голосового режима (⚙ в окне голоса)".into(),
        );
    }
    let out_path = std::env::temp_dir().join(format!("deskpilot-piper-{}.wav", net::now_stamp()));
    let out_s = out_path.to_string_lossy().to_string();
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["-m", model, "-f", out_s.as_str()]);
    cmd.stdin(Stdio::piped());
    cmd.stdout(Stdio::null());
    cmd.stderr(Stdio::piped());
    crate::shell::hide_console(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить Piper ({exe}): {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // Закрываем stdin после текста — Piper получает конец ввода.
        let _ = stdin.write_all(text.as_bytes());
    }
    let res = child.wait_with_output().map_err(|e| format!("Piper: {e}"))?;
    if !res.status.success() {
        let _ = std::fs::remove_file(&out_path);
        let err = String::from_utf8_lossy(&res.stderr);
        let tail: Vec<&str> = err.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
        let mut last: Vec<&str> = tail.iter().rev().take(3).cloned().collect();
        last.reverse();
        return Err(format!("Piper завершился с ошибкой: {}", last.join(" ")));
    }
    let wav = std::fs::read(&out_path).map_err(|e| {
        let _ = std::fs::remove_file(&out_path);
        format!("Piper не создал файл озвучки: {e}")
    })?;
    let _ = std::fs::remove_file(&out_path);
    if wav.is_empty() {
        return Err("Piper вернул пустой файл озвучки".into());
    }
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

    #[test]
    fn piper_without_paths_gives_clear_error() {
        let mut s = AppSettings::default();
        s.tts_provider = "piper".into();
        let e = speak(&s, "привет").unwrap_err();
        assert!(e.contains("Piper"), "err: {e}");
        assert_eq!(AppSettings::default().stt_engine, "yandex");
    }
}
