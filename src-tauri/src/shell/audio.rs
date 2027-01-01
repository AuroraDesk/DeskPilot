//! Захват звука через WASAPI: системный звук (loopback) или микрофон,
//! приведение к моно PCM 16 кГц (i16) и сборка WAV.

/// Частота, к которой приводится запись (подходит для SpeechKit и AudD).
pub const TARGET_RATE: u32 = 16000;

/// Пересэмплировать моно-сигнал f32 (-1..1) в PCM16 16 кГц линейной интерполяцией.
pub fn resample_to_16k(mono: &[f32], src_rate: u32) -> Vec<i16> {
    if mono.is_empty() {
        return Vec::new();
    }
    if src_rate == TARGET_RATE {
        return mono
            .iter()
            .map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();
    }
    let ratio = src_rate as f64 / TARGET_RATE as f64;
    let out_len = ((mono.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = mono.get(idx).copied().unwrap_or(0.0);
        let b = mono.get(idx + 1).copied().unwrap_or(a);
        let v = a + (b - a) * frac;
        out.push((v.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    out
}

/// WAV (PCM16, моно) из сэмплов.
pub fn wav_pcm16(samples: &[i16], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // моно
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Записать звук и вернуть моно PCM 16 кГц.
/// source: "loopback" — звук из колонок/наушников, "mic" — микрофон.
/// stop_on_silence: остановиться после паузы (для голосового режима).
pub fn record(source: &str, max_secs: f32, stop_on_silence: bool) -> Result<Vec<i16>, String> {
    #[cfg(windows)]
    {
        imp::record(source, max_secs, stop_on_silence)
    }
    #[cfg(not(windows))]
    {
        let _ = (source, max_secs, stop_on_silence);
        Err("Захват звука поддерживается только в Windows".into())
    }
}

#[cfg(windows)]
mod imp {
    use super::{resample_to_16k, TARGET_RATE};
    use std::time::{Duration, Instant};
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
        WAVEFORMATEXTENSIBLE,
    };
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    struct Com(bool);
    impl Com {
        fn new() -> Self {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Self(hr.is_ok())
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    pub fn record(source: &str, max_secs: f32, stop_on_silence: bool) -> Result<Vec<i16>, String> {
        let _com = Com::new();
        let loopback = source != "mic";
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("Аудиосистема недоступна: {e}"))?;
            let (flow, flags) = if loopback {
                (eRender, AUDCLNT_STREAMFLAGS_LOOPBACK)
            } else {
                (eCapture, 0u32)
            };
            let device = enumerator.GetDefaultAudioEndpoint(flow, eConsole).map_err(|_| {
                if loopback {
                    "Не найдено устройство воспроизведения звука".to_string()
                } else {
                    "Не найден микрофон".to_string()
                }
            })?;
            let client: IAudioClient = device
                .Activate(CLSCTX_ALL, None::<*const PROPVARIANT>)
                .map_err(|e| format!("Не удалось открыть аудиоустройство: {e}"))?;
            let fmt_ptr = client
                .GetMixFormat()
                .map_err(|e| format!("Не удалось получить формат звука: {e}"))?;
            let wfx: &WAVEFORMATEX = &*fmt_ptr;
            let channels = wfx.nChannels.max(1) as usize;
            let rate = wfx.nSamplesPerSec.max(8000);
            let bits = wfx.wBitsPerSample;
            let tag = wfx.wFormatTag;
            let is_float = if tag == 3 {
                true
            } else if tag == 0xFFFE {
                let ext = fmt_ptr as *const WAVEFORMATEXTENSIBLE;
                let guid = std::ptr::addr_of!((*ext).SubFormat).read_unaligned();
                guid.data1 == 3
            } else {
                false
            };
            let bytes_per_sample = ((bits as usize) / 8).max(1);
            let block_align = (wfx.nBlockAlign as usize).max(channels * bytes_per_sample);
            // 100 нс единицы: 1 секунда буфера, период 0 — обычный режим опроса.
            client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10_000_000, 0, fmt_ptr, None)
                .map_err(|e| format!("Не удалось запустить запись звука: {e}"))?;
            let capture: IAudioCaptureClient = client
                .GetService()
                .map_err(|e| format!("Не удалось начать захват звука: {e}"))?;
            client
                .Start()
                .map_err(|e| format!("Не удалось запустить запись звука: {e}"))?;

            let mut mono: Vec<f32> = Vec::new();
            let started = Instant::now();
            let max_dur = Duration::from_secs_f32(max_secs.max(0.5));
            let mut speech_at: Option<Instant> = None;
            let mut quiet_at: Option<Instant> = None;
            while started.elapsed() < max_dur {
                let mut packet = capture.GetNextPacketSize().unwrap_or(0);
                if packet == 0 {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                let mut rms_sum = 0f64;
                let mut rms_count = 0usize;
                while packet > 0 {
                    let mut data: *mut u8 = std::ptr::null_mut();
                    let mut frames: u32 = 0;
                    let mut buf_flags: u32 = 0;
                    if capture
                        .GetBuffer(&mut data, &mut frames, &mut buf_flags, None, None)
                        .is_err()
                    {
                        break;
                    }
                    let silent = (buf_flags & 0x2) != 0 || data.is_null();
                    let n = frames as usize;
                    if n > 0 {
                        mono.reserve(n);
                        for f in 0..n {
                            let mut sum = 0f32;
                            if !silent {
                                for c in 0..channels {
                                    let off = f * block_align + c * bytes_per_sample;
                                    let v = if is_float && bits == 32 {
                                        *(data.add(off) as *const f32)
                                    } else if bits == 16 {
                                        *(data.add(off) as *const i16) as f32 / 32768.0
                                    } else if bits == 32 {
                                        *(data.add(off) as *const i32) as f32 / 2147483648.0
                                    } else if bits == 24 {
                                        let b0 = *data.add(off) as i32;
                                        let b1 = *data.add(off + 1) as i32;
                                        let b2 = *data.add(off + 2) as i32;
                                        let raw = ((b0 | (b1 << 8) | (b2 << 16)) << 8) >> 8;
                                        raw as f32 / 8388608.0
                                    } else {
                                        0.0
                                    };
                                    sum += v;
                                }
                            }
                            let s = sum / channels as f32;
                            rms_sum += (s as f64) * (s as f64);
                            rms_count += 1;
                            mono.push(s);
                        }
                    }
                    let _ = capture.ReleaseBuffer(frames);
                    packet = capture.GetNextPacketSize().unwrap_or(0);
                }
                if stop_on_silence && rms_count > 0 {
                    let rms = (rms_sum / rms_count as f64).sqrt();
                    let now = Instant::now();
                    if rms > 0.02 {
                        speech_at = Some(now);
                        quiet_at = None;
                    } else if speech_at.is_some() {
                        if rms < 0.008 {
                            let since = *quiet_at.get_or_insert(now);
                            if now.duration_since(since) > Duration::from_millis(700)
                                && started.elapsed() >= Duration::from_millis(1500)
                            {
                                break;
                            }
                        } else {
                            quiet_at = None;
                        }
                    }
                }
            }
            let _ = client.Stop();
            Ok(resample_to_16k(&mono, rate))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_well_formed() {
        let samples = vec![0i16, 100, -100, 32767];
        let wav = wav_pcm16(&samples, TARGET_RATE);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + samples.len() * 2);
        let data_len = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]);
        assert_eq!(data_len as usize, samples.len() * 2);
    }

    #[test]
    fn resample_converts_48k_to_16k_mono() {
        // 48 кГц → 16 кГц: втрое меньше сэмплов, форма сохраняется.
        let src: Vec<f32> = (0..4800).map(|i| ((i as f32) / 4800.0 * 6.283).sin()).collect();
        let out = resample_to_16k(&src, 48000);
        assert_eq!(out.len(), 1600);
        assert!(out.iter().any(|v| *v != 0));
        let same = resample_to_16k(&[0.5, -0.5], TARGET_RATE);
        assert_eq!(same.len(), 2);
        assert!(same[0] > 16000 && same[1] < -16000);
    }
}
