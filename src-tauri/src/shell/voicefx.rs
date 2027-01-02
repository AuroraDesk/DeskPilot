//! Изменение голоса (Voice Changer): микрофон → DSP-эффекты (тон, робот, телефон,
//! эхо, громкость) → вывод в колонки/наушники и запись WAV.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use super::audio;

/// Параметры обработки голоса.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FxParams {
    /// Имя пресета: none | deep | high | baby | monster | robot | alien | phone | cave.
    pub preset: String,
    /// Сдвиг тона в полутонах (-12..12).
    pub pitch: f32,
    /// Эхо 0..1.
    pub echo: f32,
    /// Робот (кольцевая модуляция) 0..1.
    pub robot: f32,
    /// Полосовой фильтр «телефон» 0..1.
    pub phone: f32,
    /// Громкость вывода 0..2.
    pub gain: f32,
}

impl FxParams {
    pub fn sanitized(self) -> Self {
        let num = |v: f32, def: f32, lo: f32, hi: f32| -> f32 {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                def
            }
        };
        let preset = self.preset.trim().to_lowercase();
        FxParams {
            preset: if is_preset(&preset) { preset } else { "none".into() },
            pitch: num(self.pitch, 0.0, -12.0, 12.0),
            echo: num(self.echo, 0.0, 0.0, 1.0),
            robot: num(self.robot, 0.0, 0.0, 1.0),
            phone: num(self.phone, 0.0, 0.0, 1.0),
            gain: num(self.gain, 1.0, 0.0, 2.0),
        }
    }
}

/// Пресет изменения голоса для интерфейса.
#[derive(Clone, Debug, Serialize)]
pub struct PresetInfo {
    pub id: String,
    pub name: String,
    pub params: FxParams,
}

fn preset(id: &str, pitch: f32, echo: f32, robot: f32, phone: f32, gain: f32) -> FxParams {
    FxParams { preset: id.to_string(), pitch, echo, robot, phone, gain }
}

fn is_preset(id: &str) -> bool {
    matches!(
        id,
        "none" | "deep" | "high" | "baby" | "monster" | "robot" | "alien" | "phone" | "cave"
    )
}

/// Все пресеты изменения голоса.
pub fn presets() -> Vec<PresetInfo> {
    let list = [
        ("none", "Обычный", preset("none", 0.0, 0.0, 0.0, 0.0, 1.0)),
        ("deep", "Глубокий", preset("deep", -3.5, 0.12, 0.0, 0.0, 1.05)),
        ("high", "Высокий", preset("high", 3.5, 0.05, 0.0, 0.0, 1.0)),
        ("baby", "Малыш", preset("baby", 7.0, 0.0, 0.0, 0.15, 1.0)),
        ("monster", "Монстр", preset("monster", -7.0, 0.2, 0.0, 0.35, 1.1)),
        ("robot", "Робот", preset("robot", 0.0, 0.0, 0.85, 0.25, 1.0)),
        ("alien", "Инопланетянин", preset("alien", 5.0, 0.3, 0.45, 0.0, 1.0)),
        ("phone", "Телефон", preset("phone", 0.0, 0.0, 0.0, 1.0, 1.25)),
        ("cave", "Пещера (эхо)", preset("cave", 0.0, 0.55, 0.0, 0.0, 1.0)),
    ];
    list.iter()
        .map(|(id, name, params)| PresetInfo { id: id.to_string(), name: name.to_string(), params: params.clone() })
        .collect()
}

/// Параметры пресета по имени.
pub fn preset_params(name: &str) -> FxParams {
    let id = name.trim().to_lowercase();
    presets()
        .into_iter()
        .find(|p| p.id == id)
        .map(|p| p.params)
        .unwrap_or_else(|| preset("none", 0.0, 0.0, 0.0, 0.0, 1.0))
}

/// Громкость (RMS) последнего обработанного блока голоса.
#[derive(Clone, Debug, Serialize)]
pub struct VoiceFxStatus {
    pub running: bool,
    pub recording: bool,
    pub level: f32,
    pub recorded_ms: u64,
    pub last_file: String,
}

/// Сохранённая запись.
#[derive(Clone, Debug, Serialize)]
pub struct SavedRecording {
    pub path: String,
    pub seconds: f32,
}

// ======================= DSP =======================

/// Гранулярный сдвиг тона с перекрытием (Hann, 50%), длительность сохраняется.
struct PitchShift {
    hop: usize,
    grain: usize,
    buf: Vec<f32>,
    base: u64,
    total: u64,
    grain_start: u64,
    tail: Vec<f32>,
    ratio: f64,
    bypass: bool,
}

impl PitchShift {
    fn new(rate: u32) -> Self {
        let hop = (((rate as f64) * 0.012) as usize).max(64);
        let grain = hop * 2;
        Self {
            hop,
            grain,
            buf: Vec::with_capacity(16384),
            base: 0,
            total: 0,
            grain_start: 0,
            tail: vec![0.0; hop],
            ratio: 1.0,
            bypass: true,
        }
    }

    fn set_ratio(&mut self, ratio: f64) {
        let r = ratio.clamp(0.4, 2.6);
        self.bypass = (r - 1.0).abs() < 1e-4;
        self.ratio = r;
    }

    fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }
        if self.bypass {
            out.extend_from_slice(input);
            self.buf.clear();
            self.total += input.len() as u64;
            self.base = self.total;
            self.grain_start = self.total;
            self.tail.fill(0.0);
            return;
        }
        self.buf.extend_from_slice(input);
        self.total += input.len() as u64;
        let r = self.ratio;
        let need = ((self.grain as f64) * r).ceil() as u64 + 1;
        let tau = std::f32::consts::TAU;
        while self.total >= self.grain_start + need {
            let mut g = vec![0.0f32; self.grain];
            for (i, slot) in g.iter_mut().enumerate() {
                let pos = self.grain_start as f64 + i as f64 * r;
                let rel = pos - self.base as f64;
                let i0 = rel.floor() as isize;
                let frac = (rel - i0 as f64) as f32;
                let a = if i0 < 0 {
                    0.0
                } else {
                    self.buf.get(i0 as usize).copied().unwrap_or(0.0)
                };
                let b = if i0 < 0 {
                    0.0
                } else {
                    self.buf.get(i0 as usize + 1).copied().unwrap_or(a)
                };
                let s = a + (b - a) * frac;
                let w = 0.5 - 0.5 * (tau * i as f32 / self.grain as f32).cos();
                *slot = s * w;
            }
            for i in 0..self.hop {
                out.push(self.tail[i] + g[i]);
            }
            self.tail.copy_from_slice(&g[self.hop..self.grain]);
            self.grain_start += self.hop as u64;
            // Освобождаем историю, которая больше не понадобится.
            let drop_n = self.grain_start.saturating_sub(self.base).min(self.buf.len() as u64) as usize;
            if drop_n > 2048 {
                self.buf.drain(..drop_n);
                self.base += drop_n as u64;
            }
        }
    }
}

/// Линейный пересэмплер потока (дробный шаг переносится между блоками).
struct LinearResampler {
    step: f64,
    pos: f64,
    last: f32,
}

impl LinearResampler {
    fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            step: in_rate as f64 / out_rate.max(1) as f64,
            pos: 0.0,
            last: 0.0,
        }
    }

    fn process(&mut self, input: &[f32]) -> Vec<f32> {
        let n = input.len();
        if n == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity((n as f64 / self.step).ceil() as usize + 2);
        let mut i = self.pos;
        while i < n as f64 {
            let i0 = i.floor() as isize;
            let frac = (i - i0 as f64) as f32;
            let b_idx = i0 + 1;
            if b_idx >= n as isize {
                break; // дождёмся следующего блока
            }
            let a = if i0 < 0 { self.last } else { input[i0 as usize] };
            let b = if b_idx < 0 { self.last } else { input[b_idx as usize] };
            out.push(a + (b - a) * frac);
            i += self.step;
        }
        self.pos = i - n as f64;
        if let Some(&last) = input.last() {
            self.last = last;
        }
        out
    }
}

/// Процессор голоса: тон → фильтры «телефон» → робот → эхо → громкость.
pub struct VoiceProcessor {
    rate: u32,
    params: FxParams,
    shift: PitchShift,
    hp1_x: f32,
    hp1_y: f32,
    hp2_x: f32,
    hp2_y: f32,
    hp_alpha: f32,
    lp1_y: f32,
    lp2_y: f32,
    lp_alpha: f32,
    echo_buf: Vec<f32>,
    echo_pos: usize,
    robot_phase: f32,
    robot_inc: f32,
}

impl VoiceProcessor {
    pub fn new(rate: u32, params: FxParams) -> Self {
        let rate = rate.max(8000);
        let dt = 1.0 / rate as f32;
        let rc_hp = 1.0 / (std::f32::consts::TAU * 350.0);
        let hp_alpha = rc_hp / (rc_hp + dt);
        let rc_lp = 1.0 / (std::f32::consts::TAU * 3400.0);
        let lp_alpha = dt / (rc_lp + dt);
        let echo_len = ((rate as f32) * 0.19) as usize;
        let mut p = Self {
            rate,
            params: preset("none", 0.0, 0.0, 0.0, 0.0, 1.0),
            shift: PitchShift::new(rate),
            hp1_x: 0.0,
            hp1_y: 0.0,
            hp2_x: 0.0,
            hp2_y: 0.0,
            hp_alpha,
            lp1_y: 0.0,
            lp2_y: 0.0,
            lp_alpha,
            echo_buf: vec![0.0; echo_len.max(1)],
            echo_pos: 0,
            robot_phase: 0.0,
            robot_inc: std::f32::consts::TAU * 55.0 / rate as f32,
        };
        p.set_params(params);
        p
    }

    pub fn params(&self) -> &FxParams {
        &self.params
    }

    pub fn set_params(&mut self, params: FxParams) {
        let p = params.sanitized();
        let ratio = 2f64.powf(p.pitch as f64 / 12.0);
        self.shift.set_ratio(ratio);
        let echo_on = p.echo > 0.001;
        let prev_echo = self.params.echo > 0.001;
        if echo_on != prev_echo {
            self.echo_buf.fill(0.0);
            self.echo_pos = 0;
        }
        self.params = p;
    }

    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        if input.is_empty() {
            return Vec::new();
        }
        let mut shifted = Vec::with_capacity(input.len() + self.shift.grain);
        self.shift.process(input, &mut shifted);
        if shifted.is_empty() {
            return shifted;
        }
        let p = self.params.clone();
        let base_gain = 1.0 - p.phone;
        let phone_gain = p.phone * 1.6;
        let robot_mix = p.robot;
        let echo_mix = p.echo;
        let gain = p.gain;
        let echo_len = self.echo_buf.len();
        let mut out = Vec::with_capacity(shifted.len());
        for &x in &shifted {
            // Полосовой фильтр «телефон»: ФВЧ 350 Гц (2 каскада) + ФНЧ 3400 Гц (2 каскада).
            let hp = self.hp_alpha * (self.hp1_y + x - self.hp1_x);
            self.hp1_x = x;
            self.hp1_y = hp;
            let hp2 = self.hp_alpha * (self.hp2_y + hp - self.hp2_x); // каскад 2
            self.hp2_x = hp;
            self.hp2_y = hp2;
            self.lp1_y += self.lp_alpha * (hp2 - self.lp1_y);
            self.lp2_y += self.lp_alpha * (self.lp1_y - self.lp2_y);
            let phone = self.lp2_y * phone_gain;
            let mut y = x * base_gain + phone;
            // Робот: кольцевая модуляция ~55 Гц.
            if robot_mix > 0.001 {
                let s = self.robot_phase.sin();
                self.robot_phase += self.robot_inc;
                if self.robot_phase > std::f32::consts::TAU {
                    self.robot_phase -= std::f32::consts::TAU;
                }
                y = y * (1.0 - robot_mix) + y * s * robot_mix * 1.25;
            }
            // Эхо: линия задержки 190 мс с обратной связью.
            if echo_mix > 0.001 {
                let d = self.echo_buf[self.echo_pos];
                self.echo_buf[self.echo_pos] = y + d * 0.42;
                self.echo_pos += 1;
                if self.echo_pos >= echo_len {
                    self.echo_pos = 0;
                }
                y += d * echo_mix;
            }
            y *= gain;
            if !y.is_finite() {
                y = 0.0;
            }
            out.push(y.clamp(-1.0, 1.0));
        }
        let _ = self.rate;
        out
    }
}

// ======================= Состояние и поток =======================

#[derive(Clone)]
struct Shared {
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    params: Arc<Mutex<FxParams>>,
    rec: Arc<AtomicBool>,
    level: Arc<AtomicU32>,
    err: Arc<Mutex<String>>,
}

struct Live {
    shared: Shared,
    thread: Option<std::thread::JoinHandle<()>>,
}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);
static REC_DATA: Mutex<Vec<i16>> = Mutex::new(Vec::new());
static REC_RATE: AtomicU32 = AtomicU32::new(48000);
static REC_FILE: Mutex<String> = Mutex::new(String::new());
static LAST_FILE: Mutex<String> = Mutex::new(String::new());

fn recordings_dir() -> PathBuf {
    let base = std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("Music").join("DeskPilot");
    if std::fs::create_dir_all(&dir).is_ok() {
        dir
    } else {
        std::env::temp_dir()
    }
}

fn saved_recording_path() -> String {
    REC_FILE.lock().map(|s| s.clone()).unwrap_or_default()
}

fn status_snapshot() -> VoiceFxStatus {
    let (running, recording, level) = {
        let g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        match g.as_ref() {
            Some(l) if !l.shared.finished.load(Ordering::Relaxed) => (
                true,
                l.shared.rec.load(Ordering::Relaxed),
                f32::from_bits(l.shared.level.load(Ordering::Relaxed)),
            ),
            _ => {
                let rec = g
                    .as_ref()
                    .map(|l| l.shared.rec.load(Ordering::Relaxed))
                    .unwrap_or(false);
                (false, rec, 0.0)
            }
        }
    };
    let samples = REC_DATA.lock().map(|v| v.len()).unwrap_or(0);
    let rate = REC_RATE.load(Ordering::Relaxed).max(8000) as u64;
    let last_file = {
        let lf = LAST_FILE.lock().map(|s| s.clone()).unwrap_or_default();
        if lf.is_empty() {
            saved_recording_path()
        } else {
            lf
        }
    };
    VoiceFxStatus {
        running,
        recording,
        level: if level.is_finite() { level } else { 0.0 },
        recorded_ms: samples as u64 * 1000 / rate,
        last_file,
    }
}

/// Остановить обработку голоса (вызывается также при закрытии окна).
pub fn stop_live() {
    let live = {
        let mut g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        g.take()
    };
    if let Some(mut l) = live {
        l.shared.rec.store(false, Ordering::Relaxed);
        l.shared.stop.store(true, Ordering::Relaxed);
        if let Some(h) = l.thread.take() {
            let _ = h.join();
        }
    }
}

/// Показать окно изменения голоса.
pub fn open<R: Runtime>(app: &AppHandle<R>) -> bool {
    let ok = super::radial::show_centered(app, "voicefx", 580, 720);
    if ok {
        let _ = app.emit("voicefx-focus", ());
    }
    ok
}

#[tauri::command]
pub fn cmd_voicefx_open(app: AppHandle) {
    open(&app);
}

#[tauri::command]
pub fn cmd_voicefx_close(app: AppHandle) {
    stop_live();
    if let Some(w) = app.get_webview_window("voicefx") {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn cmd_voicefx_presets() -> Vec<PresetInfo> {
    presets()
}

#[tauri::command]
pub fn cmd_voicefx_start(params: Option<FxParams>) -> Result<VoiceFxStatus, String> {
    let p = params.map(|x| x.sanitized());
    {
        let mut g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(live) = g.as_ref() {
            if !live.shared.finished.load(Ordering::Relaxed) {
                if let Some(p) = p {
                    if let Ok(mut cur) = live.shared.params.lock() {
                        *cur = p;
                    }
                }
                return Ok(status_snapshot());
            }
        }
        *g = None;
    }
    let cur_params = p.unwrap_or_else(|| preset_params("none"));
    let shared = Shared {
        stop: Arc::new(AtomicBool::new(false)),
        ready: Arc::new(AtomicBool::new(false)),
        finished: Arc::new(AtomicBool::new(false)),
        params: Arc::new(Mutex::new(cur_params)),
        rec: Arc::new(AtomicBool::new(false)),
        level: Arc::new(AtomicU32::new(0)),
        err: Arc::new(Mutex::new(String::new())),
    };
    let th = shared.clone();
    let handle = std::thread::Builder::new()
        .name("deskpilot-voicefx".into())
        .spawn(move || run_live(th))
        .map_err(|e| format!("Не удалось запустить поток обработки голоса: {e}"))?;
    let started = Instant::now();
    loop {
        if shared.ready.load(Ordering::Relaxed) {
            break;
        }
        if shared.stop.load(Ordering::Relaxed) {
            let _ = handle.join();
            let msg = shared.err.lock().map(|s| s.clone()).unwrap_or_default();
            return Err(if msg.is_empty() {
                "Не удалось запустить обработку голоса".into()
            } else {
                msg
            });
        }
        if started.elapsed() > Duration::from_secs(2) {
            shared.stop.store(true, Ordering::Relaxed);
            let _ = handle.join();
            let msg = shared.err.lock().map(|s| s.clone()).unwrap_or_default();
            return Err(if msg.is_empty() {
                "Аудиоустройства не ответили вовремя".into()
            } else {
                msg
            });
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Live { shared, thread: Some(handle) });
    Ok(status_snapshot())
}

#[tauri::command]
pub fn cmd_voicefx_stop() -> VoiceFxStatus {
    stop_live();
    status_snapshot()
}

#[tauri::command]
pub fn cmd_voicefx_set_params(params: FxParams) -> Result<VoiceFxStatus, String> {
    let p = params.sanitized();
    {
        let g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(live) = g.as_ref() {
            if !live.shared.finished.load(Ordering::Relaxed) {
                if let Ok(mut cur) = live.shared.params.lock() {
                    *cur = p;
                }
            }
        }
    }
    Ok(status_snapshot())
}

#[tauri::command]
pub fn cmd_voicefx_record_start() -> Result<VoiceFxStatus, String> {
    {
        let g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        match g.as_ref() {
            Some(live) if !live.shared.finished.load(Ordering::Relaxed) => {
                if let Ok(mut data) = REC_DATA.lock() {
                    data.clear();
                }
                live.shared.rec.store(true, Ordering::Relaxed);
            }
            _ => return Err("Сначала включите обработку голоса".into()),
        }
    }
    Ok(status_snapshot())
}

#[tauri::command]
pub fn cmd_voicefx_record_stop() -> Result<SavedRecording, String> {
    {
        let g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(live) = g.as_ref() {
            live.shared.rec.store(false, Ordering::Relaxed);
        }
    }
    let samples = {
        let mut data = REC_DATA.lock().map_err(|_| "Запись недоступна".to_string())?;
        std::mem::take(&mut *data)
    };
    if samples.is_empty() {
        return Err("Запись пуста — включите обработку голоса и запишите голос".into());
    }
    let rate = REC_RATE.load(Ordering::Relaxed).max(8000);
    let dir = recordings_dir();
    let path = dir.join(format!("voice-changer-{}.wav", super::net::now_stamp()));
    let wav = audio::wav_pcm16(&samples, rate);
    std::fs::write(&path, wav).map_err(|e| format!("Не удалось сохранить запись: {e}"))?;
    let seconds = samples.len() as f32 / rate as f32;
    let path_str = path.to_string_lossy().to_string();
    if let Ok(mut f) = LAST_FILE.lock() {
        *f = path_str.clone();
    }
    if let Ok(mut f) = REC_FILE.lock() {
        *f = path_str.clone();
    }
    Ok(SavedRecording { path: path_str, seconds })
}

#[tauri::command]
pub fn cmd_voicefx_status() -> VoiceFxStatus {
    status_snapshot()
}

fn run_live(sh: Shared) {
    let res = run_engine(&sh);
    if let Err(msg) = res {
        if let Ok(mut e) = sh.err.lock() {
            if e.is_empty() {
                *e = msg;
            }
        }
    }
    sh.finished.store(true, Ordering::Relaxed);
    sh.stop.store(true, Ordering::Relaxed);
}

// ======================= WASAPI-движок =======================

#[cfg(windows)]
mod engine {
    use super::*;
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, IAudioCaptureClient, IAudioClient, IAudioRenderClient,
        IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, WAVEFORMATEX,
        WAVEFORMATEXTENSIBLE,
    };
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    pub(super) struct Com(bool);
    impl Com {
        pub(super) fn new() -> Self {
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

    pub(super) struct StreamFormat {
        pub(super) channels: usize,
        pub(super) rate: u32,
        pub(super) is_float: bool,
        pub(super) bits: u16,
        pub(super) block_align: usize,
        pub(super) bps: usize,
    }

    pub(super) unsafe fn parse_format(fmt_ptr: *const WAVEFORMATEX) -> StreamFormat {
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
        let bps = ((bits as usize) / 8).max(1);
        let block_align = (wfx.nBlockAlign as usize).max(channels * bps);
        StreamFormat { channels, rate, is_float, bits, block_align, bps }
    }

    pub(super) unsafe fn read_mono(
        fmt: &StreamFormat,
        data: *const u8,
        frames: usize,
        silent: bool,
        out: &mut Vec<f32>,
    ) {
        for f in 0..frames {
            let mut sum = 0f32;
            if !silent {
                for c in 0..fmt.channels {
                    let off = f * fmt.block_align + c * fmt.bps;
                    let v = if fmt.is_float && fmt.bits == 32 {
                        *(data.add(off) as *const f32)
                    } else if fmt.bits == 16 {
                        *(data.add(off) as *const i16) as f32 / 32768.0
                    } else if fmt.bits == 32 {
                        *(data.add(off) as *const i32) as f32 / 2147483648.0
                    } else if fmt.bits == 24 {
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
            out.push(sum / fmt.channels as f32);
        }
    }

    pub(super) unsafe fn write_frames(
        fmt: &StreamFormat,
        ptr: *mut u8,
        frames: usize,
        queue: &mut VecDeque<f32>,
    ) {
        for f in 0..frames {
            let s = queue.pop_front().unwrap_or(0.0).clamp(-1.0, 1.0);
            for c in 0..fmt.channels {
                let off = f * fmt.block_align + c * fmt.bps;
                if fmt.is_float && fmt.bits == 32 {
                    *(ptr.add(off) as *mut f32) = s;
                } else if fmt.bits == 16 {
                    *(ptr.add(off) as *mut i16) = (s * 32767.0) as i16;
                } else if fmt.bits == 32 {
                    *(ptr.add(off) as *mut i32) = (s * 2147483647.0) as i32;
                } else if fmt.bits == 24 {
                    let raw = (s * 8388607.0) as i32;
                    let b = raw.to_le_bytes();
                    *ptr.add(off) = b[0];
                    *ptr.add(off + 1) = b[1];
                    *ptr.add(off + 2) = b[2];
                }
            }
        }
    }

    pub(super) fn run_engine(sh: &Shared) -> Result<(), String> {
        let _com = Com::new();
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("Аудиосистема недоступна: {e}"))?;

            // --- захват микрофона ---
            let mic_dev = enumerator
                .GetDefaultAudioEndpoint(eCapture, eConsole)
                .map_err(|_| "Не найден микрофон".to_string())?;
            let mic_client: IAudioClient = mic_dev
                .Activate(CLSCTX_ALL, None::<*const PROPVARIANT>)
                .map_err(|e| format!("Не удалось открыть микрофон: {e}"))?;
            let mic_fmt_ptr = mic_client
                .GetMixFormat()
                .map_err(|e| format!("Не удалось получить формат микрофона: {e}"))?;
            let mic_fmt = parse_format(mic_fmt_ptr);
            mic_client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, 0u32, 10_000_000, 0, mic_fmt_ptr, None)
                .map_err(|e| format!("Не удалось запустить запись с микрофона: {e}"))?;
            let capture: IAudioCaptureClient = mic_client
                .GetService()
                .map_err(|e| format!("Не удалось начать захват голоса: {e}"))?;

            // --- вывод в колонки/наушники ---
            let out_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|_| "Не найдено устройство вывода звука (колонки/наушники)".to_string())?;
            let out_client: IAudioClient = out_dev
                .Activate(CLSCTX_ALL, None::<*const PROPVARIANT>)
                .map_err(|e| format!("Не удалось открыть устройство вывода: {e}"))?;
            let out_fmt_ptr = out_client
                .GetMixFormat()
                .map_err(|e| format!("Не удалось получить формат вывода звука: {e}"))?;
            let out_fmt = parse_format(out_fmt_ptr);
            out_client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, 0u32, 10_000_000, 0, out_fmt_ptr, None)
                .map_err(|e| format!("Не удалось запустить вывод звука: {e}"))?;
            let render: IAudioRenderClient = out_client
                .GetService()
                .map_err(|e| format!("Не удалось начать вывод звука: {e}"))?;
            let out_buf_frames = out_client.GetBufferSize().unwrap_or(0);
            if out_buf_frames > 0 {
                if let Ok(ptr) = render.GetBuffer(out_buf_frames) {
                    if !ptr.is_null() {
                        std::ptr::write_bytes(ptr, 0, out_buf_frames as usize * out_fmt.block_align);
                    }
                    let _ = render.ReleaseBuffer(out_buf_frames, 0);
                }
            }

            let mic_rate = mic_fmt.rate;
            REC_RATE.store(mic_rate, Ordering::Relaxed);
            mic_client
                .Start()
                .map_err(|e| format!("Не удалось включить микрофон: {e}"))?;
            if let Err(e) = out_client.Start() {
                let _ = mic_client.Stop();
                return Err(format!("Не удалось включить вывод звука: {e}"));
            }
            sh.ready.store(true, Ordering::Relaxed);

            let init_params = sh
                .params
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let mut proc = VoiceProcessor::new(mic_rate, init_params.clone());
            let mut last_params = proc.params().clone();
            let mut queue: VecDeque<f32> = VecDeque::new();
            let mut resampler: Option<LinearResampler> = None;
            let mut chunk: Vec<f32> = Vec::with_capacity(4096);

            while !sh.stop.load(Ordering::Relaxed) {
                let cur = sh.params.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if cur != last_params {
                    proc.set_params(cur.clone());
                    last_params = cur;
                }

                // 1. Забираем всё, что накопилось с микрофона.
                let mut produced: Vec<f32> = Vec::new();
                let mut packet = capture.GetNextPacketSize().unwrap_or(0);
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
                        chunk.clear();
                        chunk.reserve(n);
                        read_mono(&mic_fmt, data, n, silent, &mut chunk);
                        produced.extend_from_slice(&proc.process(&chunk));
                    }
                    let _ = capture.ReleaseBuffer(frames);
                    packet = capture.GetNextPacketSize().unwrap_or(0);
                }

                if !produced.is_empty() {
                    let mut sum = 0f64;
                    for v in &produced {
                        sum += (*v as f64) * (*v as f64);
                    }
                    let rms = (sum / produced.len() as f64).sqrt() as f32;
                    sh.level.store(rms.to_bits(), Ordering::Relaxed);

                    // Запись в WAV (по флагу из команды).
                    if sh.rec.load(Ordering::Relaxed) {
                        let cap = mic_rate as usize * 900; // не больше 15 минут
                        if let Ok(mut buf) = REC_DATA.lock() {
                            if buf.len() < cap {
                                buf.extend(
                                    produced
                                        .iter()
                                        .map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16),
                                );
                            } else {
                                sh.rec.store(false, Ordering::Relaxed);
                            }
                        }
                    }

                    // В очередь вывода: при разной частоте — пересэмплируем.
                    if out_fmt.rate == mic_rate {
                        queue.extend(produced);
                    } else {
                        let r = resampler
                            .get_or_insert_with(|| LinearResampler::new(mic_rate, out_fmt.rate));
                        queue.extend(r.process(&produced));
                    }
                }

                // 2. Отдаём данные в устройство вывода.
                if out_buf_frames > 0 {
                    if let Ok(padding) = out_client.GetCurrentPadding() {
                        let avail = out_buf_frames.saturating_sub(padding) as usize;
                        let n = avail.min(queue.len());
                        if n > 0 {
                            if let Ok(ptr) = render.GetBuffer(n as u32) {
                                if !ptr.is_null() {
                                    write_frames(&out_fmt, ptr, n, &mut queue);
                                }
                                let _ = render.ReleaseBuffer(n as u32, 0);
                            }
                        }
                    }
                }

                std::thread::sleep(Duration::from_millis(4));
            }

            let _ = out_client.Stop();
            let _ = mic_client.Stop();
        }
        Ok(())
    }
}

#[cfg(windows)]
fn run_engine(sh: &Shared) -> Result<(), String> {
    engine::run_engine(sh)
}

#[cfg(not(windows))]
fn run_engine(_sh: &Shared) -> Result<(), String> {
    Err("Изменение голоса поддерживается только в Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: u32, freq: f32, secs: f32, amp: f32) -> Vec<f32> {
        let n = (rate as f32 * secs) as usize;
        (0..n)
            .map(|i| amp * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    fn zero_cross_freq(samples: &[f32], rate: u32) -> f32 {
        let mut up = 0usize;
        for w in samples.windows(2) {
            if w[0] <= 0.0 && w[1] > 0.0 {
                up += 1;
            }
        }
        up as f32 * rate as f32 / samples.len() as f32
    }

    #[test]
    fn presets_are_sane_and_lookup_works() {
        let all = presets();
        assert!(all.len() >= 8);
        let robot = all.iter().find(|p| p.id == "robot").expect("robot preset");
        assert!(robot.params.robot > 0.5);
        assert!(all.iter().any(|p| p.id == "phone" && p.params.phone > 0.9));
        let p = preset_params("CAVE");
        assert_eq!(p.preset, "cave");
        assert!(p.echo > 0.4);
        let unknown = preset_params("nope");
        assert_eq!(unknown.preset, "none");
        assert_eq!(unknown.pitch, 0.0);
        assert_eq!(unknown.gain, 1.0);
    }

    #[test]
    fn params_sanitize_clamps_and_fixes_nan() {
        let bad = FxParams {
            preset: " HACK ".into(),
            pitch: 99.0,
            echo: -2.0,
            robot: f32::NAN,
            phone: 7.0,
            gain: 50.0,
        }
        .sanitized();
        assert_eq!(bad.preset, "none");
        assert_eq!(bad.pitch, 12.0);
        assert_eq!(bad.echo, 0.0);
        assert_eq!(bad.robot, 0.0);
        assert_eq!(bad.phone, 1.0);
        assert_eq!(bad.gain, 2.0);
    }

    #[test]
    fn pitch_shift_raises_tone_and_keeps_length() {
        let rate = 48000u32;
        let input = sine(rate, 220.0, 1.6, 0.5);
        let mut proc = VoiceProcessor::new(
            rate,
            FxParams {
                preset: "high".into(),
                pitch: 7.0,
                echo: 0.0,
                robot: 0.0,
                phone: 0.0,
                gain: 1.0,
            },
        );
        let mut out = Vec::new();
        for c in input.chunks(480) {
            out.extend(proc.process(c));
        }
        // Длина почти совпадает с входом (минус задержка гранул).
        assert!(out.len() > input.len() - 8000, "out len {} vs {}", out.len(), input.len());
        assert!(out.len() <= input.len() + 64);
        // Частота в установившейся части: 220 * 2^(7/12) ≈ 329.6 Гц.
        let steady = &out[30000..60000];
        let f = zero_cross_freq(steady, rate);
        assert!(f > 300.0 && f < 360.0, "freq after +7 semitones = {f}");
    }

    #[test]
    fn bypass_pitch_keeps_signal_unchanged() {
        let rate = 48000u32;
        let input = sine(rate, 440.0, 0.2, 0.4);
        let mut proc = VoiceProcessor::new(rate, preset_params("none"));
        let mut out = Vec::new();
        for c in input.chunks(480) {
            out.extend(proc.process(c));
        }
        assert_eq!(out.len(), input.len());
        let diff: f32 = input
            .iter()
            .zip(out.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(diff < 1e-4, "bypass diff {diff}");
    }

    #[test]
    fn echo_adds_delayed_tail() {
        let rate = 48000u32;
        let mut input = vec![0.0f32; rate as usize]; // 1 секунда
        for (i, v) in input.iter_mut().take(960).enumerate() {
            *v = 0.4 * (std::f32::consts::TAU * 800.0 * i as f32 / rate as f32).sin();
        }
        let mut dry = VoiceProcessor::new(rate, preset_params("none"));
        let mut wet = VoiceProcessor::new(
            rate,
            FxParams { preset: "cave".into(), pitch: 0.0, echo: 0.8, robot: 0.0, phone: 0.0, gain: 1.0 },
        );
        let out_dry = dry.process(&input);
        let out_wet = wet.process(&input);
        let delay = (rate as f32 * 0.19) as usize;
        let window = |v: &[f32]| -> f32 {
            v[delay + 200..delay + 1000].iter().map(|x| x * x).sum::<f32>() / 800.0
        };
        let e_dry = window(&out_dry);
        let e_wet = window(&out_wet);
        assert!(e_dry < 1e-6, "dry tail energy {e_dry}");
        assert!(e_wet > 0.002, "echo tail energy {e_wet}");
    }

    #[test]
    fn phone_filter_kills_lows_and_passes_mids() {
        let rate = 48000u32;
        let cfg = FxParams { preset: "phone".into(), pitch: 0.0, echo: 0.0, robot: 0.0, phone: 1.0, gain: 1.0 };
        let rms_tail = |freq: f32| -> f32 {
            let input = sine(rate, freq, 0.6, 0.5);
            let mut p = VoiceProcessor::new(rate, cfg.clone());
            let out = p.process(&input);
            let tail = &out[out.len() / 2..];
            (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt()
        };
        let low = rms_tail(100.0);
        let mid = rms_tail(1000.0);
        assert!(low < 0.12, "100 Hz rms {low}");
        assert!(mid > 0.18, "1 kHz rms {mid}");
    }

    #[test]
    fn robot_modulates_voice() {
        let rate = 48000u32;
        let input = sine(rate, 300.0, 0.4, 0.5);
        let mut dry = VoiceProcessor::new(rate, preset_params("none"));
        let mut rob = VoiceProcessor::new(rate, preset_params("robot"));
        let d = dry.process(&input);
        let r = rob.process(&input);
        let diff: f32 = d.iter().zip(r.iter()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(diff > 0.1, "robot changed signal by {diff}");
        let rms = (r.iter().map(|x| x * x).sum::<f32>() / r.len() as f32).sqrt();
        assert!(rms > 0.05, "robot output rms {rms}");
    }

    #[test]
    fn linear_resampler_maps_48k_to_16k() {
        let mut r = LinearResampler::new(48000, 16000);
        let src: Vec<f32> = sine(48000, 500.0, 0.1, 0.5);
        let outr = r.process(&src);
        // 4800 входных → ~1600 выходных.
        assert!((outr.len() as i32 - 1600).abs() <= 3, "len {}", outr.len());
    }
}
