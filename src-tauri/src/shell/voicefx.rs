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

/// Параметры обработки голоса (v2).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FxParams {
    /// Имя пресета (none, robot, female, custom…).
    pub preset: String,
    /// Сдвиг тона в полутонах (-12..12).
    pub pitch: f32,
    /// Тембр/форманты (-1..1): отрицательные — ниже и «мужственнее», положительные — выше и «тоньше».
    pub formant: f32,
    /// Робот (кольцевая модуляция) 0..1.
    pub robot: f32,
    /// Частота кольцевой модуляции робота, Гц (20..200).
    pub robot_hz: f32,
    /// Полосовой фильтр «телефон/радио» 0..1.
    pub phone: f32,
    /// Перегруз (сатурация/драйв) 0..1.
    pub drive: f32,
    /// Хорус/дублер 0..1.
    pub chorus: f32,
    /// Реверберация (комната/зал) 0..1.
    pub space: f32,
    /// Эхо (задержка 190 мс) 0..1.
    pub echo: f32,
    /// Шумодав (гейт) 0..1.
    pub gate: f32,
    /// Громкость вывода 0..2.
    pub gain: f32,
    /// Сила эффекта (dry/wet) 0..1.
    pub mix: f32,
}

impl Default for FxParams {
    fn default() -> Self {
        FxParams {
            preset: "none".into(),
            pitch: 0.0,
            formant: 0.0,
            robot: 0.0,
            robot_hz: 55.0,
            phone: 0.0,
            drive: 0.0,
            chorus: 0.0,
            space: 0.0,
            echo: 0.0,
            gate: 0.25,
            gain: 1.0,
            mix: 1.0,
        }
    }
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
        let preset_raw = self.preset.trim().to_lowercase();
        let preset: String = preset_raw.chars().filter(|c| !c.is_control()).take(40).collect();
        FxParams {
            preset: if preset.is_empty() { "none".into() } else { preset },
            pitch: num(self.pitch, 0.0, -12.0, 12.0),
            formant: num(self.formant, 0.0, -1.0, 1.0),
            robot: num(self.robot, 0.0, 0.0, 1.0),
            robot_hz: num(self.robot_hz, 55.0, 20.0, 200.0),
            phone: num(self.phone, 0.0, 0.0, 1.0),
            drive: num(self.drive, 0.0, 0.0, 1.0),
            chorus: num(self.chorus, 0.0, 0.0, 1.0),
            space: num(self.space, 0.0, 0.0, 1.0),
            echo: num(self.echo, 0.0, 0.0, 1.0),
            gate: num(self.gate, 0.0, 0.0, 1.0),
            gain: num(self.gain, 1.0, 0.0, 2.0),
            mix: num(self.mix, 1.0, 0.0, 1.0),
        }
    }
}

/// Пресет изменения голоса для интерфейса.
#[derive(Clone, Debug, Serialize)]
pub struct PresetInfo {
    pub id: String,
    pub name: String,
    /// Категория: «Естественные», «Персонажи», «Радио и лоу-фай», «Пространство».
    pub group: String,
    pub params: FxParams,
}

fn p(id: &str, name: &str, group: &str, params: FxParams) -> PresetInfo {
    let mut params = params;
    params.preset = id.to_string();
    PresetInfo { id: id.to_string(), name: name.to_string(), group: group.to_string(), params }
}

/// Все пресеты изменения голоса (24 шт.).
pub fn presets() -> Vec<PresetInfo> {
    let nat = "Естественные";
    let chr = "Персонажи";
    let rad = "Радио и лоу-фай";
    let spa = "Пространство";
    vec![
        p("none", "Обычный", nat, FxParams { gate: 0.15, ..Default::default() }),
        p("female", "Женский", nat, FxParams { pitch: 4.0, formant: 0.55, space: 0.05, ..Default::default() }),
        p("male", "Мужской", nat, FxParams { pitch: -4.0, formant: -0.5, space: 0.05, ..Default::default() }),
        p("child", "Ребёнок", nat, FxParams { pitch: 6.0, formant: 0.9, phone: 0.1, ..Default::default() }),
        p("narrator", "Диктор", nat, FxParams { pitch: -0.5, formant: -0.15, drive: 0.05, gain: 1.1, ..Default::default() }),
        p("deep", "Глубокий", nat, FxParams { pitch: -3.5, formant: -0.35, echo: 0.08, space: 0.1, gain: 1.05, ..Default::default() }),
        p("high", "Высокий", nat, FxParams { pitch: 3.5, formant: 0.35, echo: 0.03, ..Default::default() }),
        p("robot", "Робот-Dalek", chr, FxParams { robot: 0.85, robot_hz: 45.0, phone: 0.25, drive: 0.2, ..Default::default() }),
        p("android", "Робот-Андроид", chr, FxParams { robot: 0.7, robot_hz: 38.0, chorus: 0.3, drive: 0.1, ..Default::default() }),
        p("cyber", "Кибер", chr, FxParams { robot: 0.55, robot_hz: 70.0, chorus: 0.35, space: 0.15, drive: 0.15, ..Default::default() }),
        p("alien", "Пришелец", chr, FxParams { pitch: 5.0, formant: 0.5, robot: 0.45, robot_hz: 90.0, space: 0.3, echo: 0.15, ..Default::default() }),
        p("monster", "Монстр", chr, FxParams { pitch: -7.0, formant: -0.7, phone: 0.3, space: 0.2, drive: 0.2, gain: 1.1, ..Default::default() }),
        p("baby", "Малыш", chr, FxParams { pitch: 7.0, formant: 0.9, phone: 0.15, ..Default::default() }),
        p("demon", "Демон", chr, FxParams { pitch: -8.0, formant: -0.8, drive: 0.3, space: 0.25, gain: 1.1, ..Default::default() }),
        p("ghost", "Призрак", chr, FxParams { pitch: -5.0, formant: 0.3, phone: 0.5, chorus: 0.2, space: 0.6, ..Default::default() }),
        p("choir", "Хор", chr, FxParams { chorus: 0.85, space: 0.3, ..Default::default() }),
        p("phone", "Телефон", rad, FxParams { phone: 1.0, drive: 0.1, gain: 1.2, ..Default::default() }),
        p("radio", "Радио", rad, FxParams { phone: 0.7, drive: 0.3, gain: 1.15, ..Default::default() }),
        p("megaphone", "Мегафон", rad, FxParams { phone: 0.85, drive: 0.45, space: 0.1, gain: 1.2, ..Default::default() }),
        p("lofi", "Лоу-фай", rad, FxParams { phone: 0.5, drive: 0.25, gain: 1.1, ..Default::default() }),
        p("vintage", "Граммофон", rad, FxParams { pitch: -1.5, formant: -0.1, phone: 0.45, drive: 0.2, echo: 0.05, space: 0.12, gain: 1.05, ..Default::default() }),
        p("cave", "Пещера (эхо)", spa, FxParams { echo: 0.55, space: 0.45, ..Default::default() }),
        p("hall", "Зал", spa, FxParams { space: 0.35, ..Default::default() }),
        p("echo", "Эхо", spa, FxParams { echo: 0.6, ..Default::default() }),
    ]
}

/// Параметры пресета по имени.
pub fn preset_params(name: &str) -> FxParams {
    let id = name.trim().to_lowercase();
    presets()
        .into_iter()
        .find(|p| p.id == id)
        .map(|p| p.params)
        .unwrap_or_default()
}

/// Громкость (RMS) последнего обработанного блока голоса.
#[derive(Clone, Debug, Serialize)]
pub struct VoiceFxStatus {
    pub running: bool,
    pub recording: bool,
    pub level: f32,
    pub recorded_ms: u64,
    pub last_file: String,
    /// Режим вывода: "default" | "cable" | id устройства.
    pub output: String,
    pub vbcable_installed: bool,
}

/// Активное устройство вывода звука (колонки, наушники, виртуальный кабель).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub is_cable: bool,
}

/// Состояние VB-CABLE (официальный виртуальный аудиокабель VB-Audio).
#[derive(Clone, Debug, Serialize)]
pub struct VbcableStatus {
    pub installed: bool,
    pub cable_id: String,
    pub cable_name: String,
}

/// Сохранённая запись.
#[derive(Clone, Debug, Serialize)]
pub struct SavedRecording {
    pub path: String,
    pub seconds: f32,
}

/// Официальная ссылка на пакет VB-CABLE (vb-audio.com, donationware).
pub const VBCABLE_URL: &str = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip";
/// Страница VB-CABLE (источник — vb-cable.com / vb-audio.com/Cable).
pub const VBCABLE_SITE: &str = "https://vb-audio.com/Cable/";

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
        let hop = (((rate as f64) * 0.008) as usize).max(64);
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
        let need = ((self.grain as f64) * r).ceil() as u64 + 4;
        let tau = std::f32::consts::TAU;
        while self.total >= self.grain_start + need {
            let mut g = vec![0.0f32; self.grain];
            for (i, slot) in g.iter_mut().enumerate() {
                let pos = self.grain_start as f64 + i as f64 * r;
                let rel = pos - self.base as f64;
                let i0 = rel.floor() as isize;
                let frac = (rel - i0 as f64) as f32;
                // Кубическая интерполяция (Catmull-Rom) — мягче и чище линейной.
                let get = |idx: isize| -> f32 {
                    if idx < 0 {
                        0.0
                    } else {
                        self.buf.get(idx as usize).copied().unwrap_or(0.0)
                    }
                };
                let p0 = get(i0 - 1);
                let p1 = get(i0);
                let p2 = get(i0 + 1);
                let p3 = get(i0 + 2);
                let a0 = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
                let a1 = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
                let a2 = -0.5 * p0 + 0.5 * p2;
                let s = ((a0 * frac + a1) * frac + a2) * frac + p1;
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

/// Биквадратный фильтр (RBJ Audio EQ Cookbook) — основа эквалайзера и «телефона».
#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }

    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        let a0 = if a0.abs() < 1e-12 { 1.0 } else { a0 };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    fn lowpass(&mut self, rate: f32, f0: f32, q: f32) {
        let f0 = f0.clamp(10.0, rate * 0.45);
        let w0 = std::f32::consts::TAU * f0 / rate;
        let (sn, cs) = w0.sin_cos();
        let alpha = sn / (2.0 * q.max(0.1));
        self.set((1.0 - cs) * 0.5, 1.0 - cs, (1.0 - cs) * 0.5, 1.0 + alpha, -2.0 * cs, 1.0 - alpha);
    }

    fn highpass(&mut self, rate: f32, f0: f32, q: f32) {
        let f0 = f0.clamp(10.0, rate * 0.45);
        let w0 = std::f32::consts::TAU * f0 / rate;
        let (sn, cs) = w0.sin_cos();
        let alpha = sn / (2.0 * q.max(0.1));
        self.set((1.0 + cs) * 0.5, -(1.0 + cs), (1.0 + cs) * 0.5, 1.0 + alpha, -2.0 * cs, 1.0 - alpha);
    }

    fn peaking(&mut self, rate: f32, f0: f32, q: f32, db: f32) {
        let f0 = f0.clamp(10.0, rate * 0.45);
        let a = 10f32.powf(db / 40.0);
        let w0 = std::f32::consts::TAU * f0 / rate;
        let (sn, cs) = w0.sin_cos();
        let alpha = sn / (2.0 * q.max(0.1));
        self.set(
            1.0 + alpha * a,
            -2.0 * cs,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cs,
            1.0 - alpha / a,
        );
    }

    fn low_shelf(&mut self, rate: f32, f0: f32, db: f32) {
        let f0 = f0.clamp(10.0, rate * 0.45);
        let a = 10f32.powf(db / 40.0);
        let w0 = std::f32::consts::TAU * f0 / rate;
        let (sn, cs) = w0.sin_cos();
        let alpha = sn / 2.0 * std::f32::consts::SQRT_2;
        let tsa = 2.0 * a.sqrt() * alpha;
        self.set(
            a * ((a + 1.0) - (a - 1.0) * cs + tsa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cs),
            a * ((a + 1.0) - (a - 1.0) * cs - tsa),
            (a + 1.0) + (a - 1.0) * cs + tsa,
            -2.0 * ((a - 1.0) + (a + 1.0) * cs),
            (a + 1.0) + (a - 1.0) * cs - tsa,
        );
    }

    fn high_shelf(&mut self, rate: f32, f0: f32, db: f32) {
        let f0 = f0.clamp(10.0, rate * 0.45);
        let a = 10f32.powf(db / 40.0);
        let w0 = std::f32::consts::TAU * f0 / rate;
        let (sn, cs) = w0.sin_cos();
        let alpha = sn / 2.0 * std::f32::consts::SQRT_2;
        let tsa = 2.0 * a.sqrt() * alpha;
        self.set(
            a * ((a + 1.0) + (a - 1.0) * cs + tsa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cs),
            a * ((a + 1.0) + (a - 1.0) * cs - tsa),
            (a + 1.0) - (a - 1.0) * cs + tsa,
            2.0 * ((a - 1.0) - (a + 1.0) * cs),
            (a + 1.0) - (a - 1.0) * cs - tsa,
        );
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Мягкий компрессор (выравнивает громкость речи).
struct Compressor {
    env: f32,
    att: f32,
    rel: f32,
    thresh_db: f32,
    ratio: f32,
    makeup: f32,
}

impl Compressor {
    fn new(rate: u32) -> Self {
        let r = rate as f32;
        Self {
            env: 0.0,
            att: (-1.0 / (0.008 * r)).exp(),
            rel: (-1.0 / (0.12 * r)).exp(),
            thresh_db: -18.0,
            ratio: 3.0,
            makeup: 1.25,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let level = x.abs();
        let a = if level > self.env { self.att } else { self.rel };
        self.env = a * self.env + (1.0 - a) * level;
        let env_db = 20.0 * self.env.max(1e-6).log10();
        let over = env_db - self.thresh_db;
        let gain = if over > 0.0 {
            10f32.powf(-(over * (1.0 - 1.0 / self.ratio)) / 20.0)
        } else {
            1.0
        };
        x * gain * self.makeup
    }
}

/// Хорус/дублер: два модулированных эха с разными фазами LFO (стерео).
struct Chorus {
    buf: Vec<f32>,
    idx: usize,
    phase: f32,
    inc: f32,
    base: f32,
    depth: f32,
}

impl Chorus {
    fn new(rate: u32) -> Self {
        let len = ((rate as f32) * 0.05) as usize;
        Self {
            buf: vec![0.0; len.max(256)],
            idx: 0,
            phase: 0.0,
            inc: std::f32::consts::TAU * 0.6 / rate as f32,
            base: 0.014 * rate as f32,
            depth: 0.0035 * rate as f32,
        }
    }

    #[inline]
    fn tap(&self, delay: f32) -> f32 {
        let len = self.buf.len();
        let mut pos = self.idx as f32 - delay;
        while pos < 0.0 {
            pos += len as f32;
        }
        let p0 = pos.floor();
        let frac = pos - p0;
        let i0 = (p0 as usize) % len;
        let i1 = (i0 + 1) % len;
        self.buf[i0] * (1.0 - frac) + self.buf[i1] * frac
    }

    fn process(&mut self, x: f32) -> (f32, f32) {
        self.buf[self.idx] = x;
        self.phase += self.inc;
        if self.phase > std::f32::consts::TAU {
            self.phase -= std::f32::consts::TAU;
        }
        let dl = self.base + self.depth * self.phase.sin();
        let dr = self.base + self.depth * (self.phase + std::f32::consts::FRAC_PI_2).sin();
        let l = self.tap(dl);
        let r = self.tap(dr);
        self.idx = (self.idx + 1) % self.buf.len();
        (l, r)
    }
}

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(8)], idx: 0, store: 0.0 }
    }

    #[inline]
    fn process(&mut self, x: f32, fb: f32, damp1: f32, damp2: f32) -> f32 {
        let out = self.buf[self.idx];
        self.store = out * damp2 + self.store * damp1;
        self.buf[self.idx] = x + self.store * fb;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(8)], idx: 0 }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let bufout = self.buf[self.idx];
        let out = -x + bufout;
        self.buf[self.idx] = x + bufout * 0.5;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

/// Стерео-ревербератор (Freeverb-подобный): 4 комб-фильтра + 2 оллпасса на канал.
struct StereoReverb {
    combs_l: Vec<Comb>,
    combs_r: Vec<Comb>,
    ap_l: Vec<Allpass>,
    ap_r: Vec<Allpass>,
}

impl StereoReverb {
    fn new(rate: u32) -> Self {
        let k = rate as f32 / 44100.0;
        let mk = |base: usize| -> usize { ((base as f32) * k) as usize };
        let comb_l = [1116usize, 1188, 1277, 1356];
        let comb_r = [1139usize, 1211, 1300, 1379];
        let ap_l = [556usize, 441];
        let ap_r = [579usize, 464];
        Self {
            combs_l: comb_l.iter().map(|&n| Comb::new(mk(n))).collect(),
            combs_r: comb_r.iter().map(|&n| Comb::new(mk(n))).collect(),
            ap_l: ap_l.iter().map(|&n| Allpass::new(mk(n))).collect(),
            ap_r: ap_r.iter().map(|&n| Allpass::new(mk(n))).collect(),
        }
    }

    fn process(&mut self, x: f32, space: f32) -> (f32, f32) {
        let fb = 0.70 + 0.28 * space.clamp(0.0, 1.0);
        let damp1 = 0.25f32;
        let damp2 = 0.75f32;
        let mut l = 0.0f32;
        for c in self.combs_l.iter_mut() {
            l += c.process(x, fb, damp1, damp2);
        }
        l *= 0.25;
        for a in self.ap_l.iter_mut() {
            l = a.process(l);
        }
        let mut r = 0.0f32;
        for c in self.combs_r.iter_mut() {
            r += c.process(x, fb, damp1, damp2);
        }
        r *= 0.25;
        for a in self.ap_r.iter_mut() {
            r = a.process(r);
        }
        (l, r)
    }
}

/// Мягкий лимитер: до 0.8 — линейно, выше — плавно прижимается к 1.0.
#[inline]
fn soft_limit(y: f32) -> f32 {
    if !y.is_finite() {
        return 0.0;
    }
    let a = y.abs();
    if a <= 0.8 {
        y
    } else {
        let over = (a - 0.8) / 0.2;
        y.signum() * (0.8 + 0.2 * over.tanh())
    }
}

/// Процессор голоса v2: гейт → тон → форманты → «телефон» → робот → драйв → эхо → компрессор
/// → стерео (хорус + реверб) → dry/wet → громкость → мягкий лимитер.
pub struct VoiceProcessor {
    rate: u32,
    params: FxParams,
    shift: PitchShift,
    // формантный эквалайзер
    f_low: Biquad,
    f_p1: Biquad,
    f_p2: Biquad,
    f_p3: Biquad,
    f_high: Biquad,
    // «телефон/радио»: ФВЧ и ФНЧ (2 каскада)
    hp1: Biquad,
    hp2: Biquad,
    lp1: Biquad,
    lp2: Biquad,
    // шумодав (гейт)
    gate_env: f32,
    gate_open: bool,
    gate_seen: bool,
    gate_gain: f32,
    gate_open_th: f32,
    gate_close_th: f32,
    gate_env_att: f32,
    gate_env_rel: f32,
    gate_gain_att: f32,
    gate_gain_rel: f32,
    // робот
    robot_phase: f32,
    robot_inc: f32,
    // эхо
    echo_buf: Vec<f32>,
    echo_pos: usize,
    // компрессор и стерео-эффекты
    comp: Compressor,
    chorus: Chorus,
    reverb: StereoReverb,
}

impl VoiceProcessor {
    pub fn new(rate: u32, params: FxParams) -> Self {
        let rate = rate.max(8000);
        let r = rate as f32;
        let echo_len = (r * 0.19) as usize;
        let mut p = Self {
            rate,
            params: FxParams::default(),
            shift: PitchShift::new(rate),
            f_low: Biquad::identity(),
            f_p1: Biquad::identity(),
            f_p2: Biquad::identity(),
            f_p3: Biquad::identity(),
            f_high: Biquad::identity(),
            hp1: Biquad::identity(),
            hp2: Biquad::identity(),
            lp1: Biquad::identity(),
            lp2: Biquad::identity(),
            gate_env: 0.0,
            gate_open: true,
            gate_seen: false,
            gate_gain: 1.0,
            gate_open_th: 0.0,
            gate_close_th: 0.0,
            gate_env_att: (-1.0 / (0.001 * r)).exp(),
            gate_env_rel: (-1.0 / (0.06 * r)).exp(),
            gate_gain_att: (-1.0 / (0.005 * r)).exp(),
            gate_gain_rel: (-1.0 / (0.15 * r)).exp(),
            robot_phase: 0.0,
            robot_inc: std::f32::consts::TAU * 55.0 / r,
            echo_buf: vec![0.0; echo_len.max(1)],
            echo_pos: 0,
            comp: Compressor::new(rate),
            chorus: Chorus::new(rate),
            reverb: StereoReverb::new(rate),
        };
        // «Телефон»: полосовой фильтр 350–3400 Гц (2 каскада ФВЧ + 2 каскада ФНЧ).
        p.hp1.highpass(r, 350.0, 0.7);
        p.hp2.highpass(r, 350.0, 0.7);
        p.lp1.lowpass(r, 3400.0, 0.7);
        p.lp2.lowpass(r, 3400.0, 0.7);
        p.set_params(params);
        p
    }

    pub fn params(&self) -> &FxParams {
        &self.params
    }

    pub fn set_params(&mut self, params: FxParams) {
        let p = params.sanitized();
        let rate = self.rate as f32;
        // Тон.
        self.shift.set_ratio(2f64.powf(p.pitch as f64 / 12.0));
        // Форманты/тембр: сдвиг формантных полос и наклон АЧХ.
        if p.formant.abs() > 0.001 {
            let k = 1.0 + 0.30 * p.formant;
            self.f_low.low_shelf(rate, 220.0, -4.0 * p.formant);
            self.f_p1.peaking(rate, 550.0 * k, 1.0, 5.0 * p.formant);
            self.f_p2.peaking(rate, 1500.0 * k, 1.1, 6.0 * p.formant);
            self.f_p3.peaking(rate, 2800.0 * k, 1.2, 4.0 * p.formant);
            self.f_high.high_shelf(rate, 4500.0, 2.0 * p.formant);
        } else {
            self.f_low = Biquad::identity();
            self.f_p1 = Biquad::identity();
            self.f_p2 = Biquad::identity();
            self.f_p3 = Biquad::identity();
            self.f_high = Biquad::identity();
        }
        // Робот.
        self.robot_inc = std::f32::consts::TAU * p.robot_hz / rate;
        // Эхо: при включении/выключении очищаем линию задержки.
        let echo_on = p.echo > 0.001;
        let prev_echo = self.params.echo > 0.001;
        if echo_on != prev_echo {
            self.echo_buf.fill(0.0);
            self.echo_pos = 0;
        }
        // Шумодав: порог открытия от -55 до -35 дБ, закрытия — на 8 дБ ниже.
        self.gate_open_th = if p.gate > 0.001 {
            10f32.powf((-55.0 + 20.0 * p.gate) / 20.0)
        } else {
            0.0
        };
        self.gate_close_th = self.gate_open_th * 0.4;
        self.params = p;
    }

    #[inline]
    fn gate_step(&mut self, x: f32) -> f32 {
        let level = x.abs();
        let a = if level > self.gate_env { self.gate_env_att } else { self.gate_env_rel };
        self.gate_env = a * self.gate_env + (1.0 - a) * level;
        if self.gate_env > self.gate_open_th {
            self.gate_seen = true;
            self.gate_open = true;
        } else if self.gate_seen && self.gate_env < self.gate_close_th {
            self.gate_open = false;
        }
        let target = if self.gate_open { 1.0 } else { 0.0 };
        let ga = if target > self.gate_gain { self.gate_gain_att } else { self.gate_gain_rel };
        self.gate_gain = ga * self.gate_gain + (1.0 - ga) * target;
        x * self.gate_gain
    }

    pub fn process(&mut self, input: &[f32]) -> Vec<[f32; 2]> {
        if input.is_empty() {
            return Vec::new();
        }
        let mut shifted = Vec::with_capacity(input.len() + self.shift.grain);
        self.shift.process(input, &mut shifted);
        if shifted.is_empty() {
            return Vec::new();
        }
        let p = self.params.clone();
        let gate_on = p.gate > 0.001;
        let formant_on = p.formant.abs() > 0.001;
        let phone_on = p.phone > 0.001;
        let robot_on = p.robot > 0.001;
        let drive_on = p.drive > 0.001;
        let echo_on = p.echo > 0.001;
        let chorus_on = p.chorus > 0.001;
        let reverb_on = p.space > 0.001;
        // Компрессор нужен только когда сигнал окрашивается/сдвигается: «Обычный» остаётся прозрачным.
        let fx_on = formant_on
            || phone_on
            || robot_on
            || drive_on
            || echo_on
            || chorus_on
            || reverb_on
            || p.pitch.abs() > 0.001;
        let drive_gain = 1.0 + p.drive * 7.0;
        let echo_len = self.echo_buf.len();
        let mut out: Vec<[f32; 2]> = Vec::with_capacity(shifted.len());
        for &x in &shifted {
            // 1. Шумодав.
            let mut y = if gate_on { self.gate_step(x) } else { x };
            // 2. Форманты/тембр (биквад-эквалайзер).
            if formant_on {
                y = self.f_low.process(y);
                y = self.f_p1.process(y);
                y = self.f_p2.process(y);
                y = self.f_p3.process(y);
                y = self.f_high.process(y);
            }
            // 3. «Телефон/радио»: резонансные ФВЧ + ФНЧ.
            if phone_on {
                let hp = self.hp1.process(y);
                let hp = self.hp2.process(hp);
                let bp = self.lp1.process(hp);
                let bp = self.lp2.process(bp);
                y = y * (1.0 - p.phone) + bp * p.phone * 1.7;
            }
            // 4. Робот: кольцевая модуляция с регулируемой частотой.
            if robot_on {
                let s = self.robot_phase.sin();
                self.robot_phase += self.robot_inc;
                if self.robot_phase > std::f32::consts::TAU {
                    self.robot_phase -= std::f32::consts::TAU;
                }
                y = y * (1.0 - p.robot) + y * s * p.robot * 1.3;
            }
            // 5. Драйв: мягкая сатурация.
            if drive_on {
                let d = (y * drive_gain).tanh();
                y = y * (1.0 - p.drive) + d * p.drive * 0.9;
            }
            // 6. Эхо 190 мс с обратной связью.
            if echo_on {
                let d = self.echo_buf[self.echo_pos];
                self.echo_buf[self.echo_pos] = y + d * 0.42;
                self.echo_pos += 1;
                if self.echo_pos >= echo_len {
                    self.echo_pos = 0;
                }
                y += d * p.echo;
            }
            // 7. Компрессор.
            if fx_on {
                y = self.comp.process(y);
            }
            // 8. Стерео: хорус и реверберация.
            let mut l = y;
            let mut r = y;
            if chorus_on {
                let (cl, cr) = self.chorus.process(y);
                l += (cl - y) * p.chorus * 0.9;
                r += (cr - y) * p.chorus * 0.9;
            }
            if reverb_on {
                let (wl, wr) = self.reverb.process(y, p.space);
                let dry_atten = 1.0 - 0.25 * p.space;
                l = l * dry_atten + wl * p.space * 1.1;
                r = r * dry_atten + wr * p.space * 1.1;
            }
            // 9. Сила эффекта (dry — сигнал после тона, без остальных эффектов).
            l = x + (l - x) * p.mix;
            r = x + (r - x) * p.mix;
            // 10. Громкость и мягкий лимитер.
            out.push([soft_limit(l * p.gain), soft_limit(r * p.gain)]);
        }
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
    output: Arc<Mutex<String>>,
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

// ======================= Устройства вывода и VB-CABLE =======================

/// Экранирование строки для одинарных кавычек PowerShell.
fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// Выполнить скрипт PowerShell (UTF-16LE, EncodedCommand) и вернуть stdout.
fn run_ps(script: &str, interactive: bool) -> Result<String, String> {
    let utf16: Vec<u16> = script.encode_utf16().collect();
    let mut bytes = Vec::with_capacity(utf16.len() * 2);
    for u in &utf16 {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let enc = {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    };
    let mut cmd = std::process::Command::new("powershell.exe");
    let mut args = vec!["-NoProfile".to_string(), "-WindowStyle".to_string(), "Hidden".to_string()];
    if !interactive {
        args.push("-NonInteractive".to_string());
    }
    args.push("-EncodedCommand".to_string());
    args.push(enc);
    cmd.args(&args);
    crate::shell::hide_console(&mut cmd);
    let out = cmd.output().map_err(|e| format!("Не удалось запустить PowerShell: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "PowerShell завершился с ошибкой".into() } else { err });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn is_cable_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("cable input") || n.contains("vb-audio") || n.contains("vb-cable")
}

/// Активные устройства воспроизведения (id WASAPI + понятное имя) через реестр и PnP.
fn list_output_devices_ps() -> Vec<OutputDevice> {
    let script = r#"$ErrorActionPreference='SilentlyContinue';
$render = @{};
Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render' | ForEach-Object {
  $st = (Get-ItemProperty -Path $_.PSPath -ErrorAction SilentlyContinue).DeviceState;
  if ($st -eq 1) { $render[$_.PSChildName.ToLower()] = $true }
};
$out = @();
Get-PnpDevice -Class AudioEndpoint -Status OK | ForEach-Object {
  $m = [regex]::Match($_.InstanceId, '\{[0-9a-fA-F-]+\}$');
  if ($m.Success -and $render.ContainsKey($m.Value.ToLower())) {
    $id = $_.InstanceId -replace '^SWD\\MMDEVAPI\\', '';
    $out += [pscustomobject]@{ id = $id; name = $_.FriendlyName }
  }
};
$out | ConvertTo-Json -Compress -Depth 3"#;
    let Ok(text) = run_ps(script, false) else {
        return Vec::new();
    };
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let mut devices: Vec<OutputDevice> = Vec::new();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        let mut push = |obj: &serde_json::Value| {
            let id = obj.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let name = obj.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if !id.is_empty() {
                let is_cable = is_cable_name(&name);
                devices.push(OutputDevice { id, name, is_cable });
            }
        };
        match &v {
            serde_json::Value::Array(arr) => arr.iter().for_each(&mut push),
            serde_json::Value::Object(_) => push(&v),
            _ => {}
        }
    }
    devices
}

static DEVICES_CACHE: Mutex<Option<(Instant, Vec<OutputDevice>)>> = Mutex::new(None);

/// Список устройств вывода с кэшем (max_age_ms = 0 — обновить принудительно).
fn output_devices_cached(max_age_ms: u128) -> Vec<OutputDevice> {
    if max_age_ms > 0 {
        if let Ok(g) = DEVICES_CACHE.lock() {
            if let Some((at, list)) = g.as_ref() {
                if at.elapsed().as_millis() < max_age_ms {
                    return list.clone();
                }
            }
        }
    }
    let list = list_output_devices_ps();
    if let Ok(mut g) = DEVICES_CACHE.lock() {
        *g = Some((Instant::now(), list.clone()));
    }
    list
}

/// Установлен ли драйвер VB-CABLE (файлы драйвера в System32\drivers).
fn driver_file_present() -> bool {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let base = PathBuf::from(root).join("System32").join("drivers");
    [
        "vbaudio_cable64_win10.sys",
        "vbaudio_cable64_win7.sys",
        "vbaudio_cable64_vista.sys",
        "vbaudio_cable_win7.sys",
        "vbaudio_cable.sys",
    ]
    .iter()
    .any(|f| base.join(f).exists())
}

/// Установлен ли VB-CABLE: есть драйвер или активное устройство CABLE.
fn vbcable_installed_fast() -> bool {
    if driver_file_present() {
        return true;
    }
    if let Ok(g) = DEVICES_CACHE.lock() {
        if let Some((_, list)) = g.as_ref() {
            if list.iter().any(|d| d.is_cable) {
                return true;
            }
        }
    }
    false
}

fn vbcable_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("DeskPilot").join("vbcable")
}

/// Скачать официальный пакет VB-CABLE, проверить подпись и запустить установщик от администратора.
fn install_vbcable_blocking() -> Result<String, String> {
    if vbcable_installed_fast() {
        return Ok("VB-CABLE уже установлен. Выберите «CABLE Input» в списке «Вывод звука».".into());
    }
    let dir = vbcable_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать папку для VB-CABLE: {e}"))?;
    let zip = dir.join("VBCABLE_Driver_Pack46.zip");
    let need_download = match std::fs::metadata(&zip) {
        Ok(m) => m.len() < 100_000,
        Err(_) => true,
    };
    if need_download {
        let curl = super::net::curl_bin();
        let mut c = std::process::Command::new(&curl);
        c.args([
            "-L",
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "180",
            "-o",
            &zip.to_string_lossy(),
            VBCABLE_URL,
        ]);
        crate::shell::hide_console(&mut c);
        let out = c
            .output()
            .map_err(|e| format!("Не удалось запустить curl для скачивания VB-CABLE: {e}"))?;
        let size = std::fs::metadata(&zip).map(|m| m.len()).unwrap_or(0);
        if !out.status.success() || size < 100_000 {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!(
                "Не удалось скачать VB-CABLE с vb-audio.com: {}",
                if err.is_empty() { "проверьте подключение к интернету".into() } else { err }
            ));
        }
    }
    // Распаковать официальный пакет AS IS (без изменений).
    let expand = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        ps_quote(&zip.to_string_lossy()),
        ps_quote(&dir.to_string_lossy())
    );
    run_ps(&expand, false).map_err(|e| format!("Не удалось распаковать VB-CABLE: {e}"))?;
    let setup = dir.join("VBCABLE_Setup_x64.exe");
    if !setup.exists() {
        return Err("В архиве VB-CABLE не найден VBCABLE_Setup_x64.exe".into());
    }
    // Проверяем цифровую подпись установщика (VB-Audio / Vincent Burel).
    let chk = format!(
        "$s = Get-AuthenticodeSignature -LiteralPath '{}'; if ($s.Status -ne 'Valid') {{ 'INVALID:' + $s.Status }} elseif ($s.SignerCertificate.Subject -notmatch 'BUREL') {{ 'UNKNOWN:' + $s.SignerCertificate.Subject }} else {{ 'OK' }}",
        ps_quote(&setup.to_string_lossy())
    );
    let sig = run_ps(&chk, false).map_err(|e| format!("Не удалось проверить подпись установщика: {e}"))?;
    let sig = sig.trim();
    if !sig.starts_with("OK") {
        return Err(format!("Подпись установщика VB-CABLE не подтверждена ({sig})"));
    }
    // Запускаем официальный установщик с правами администратора (появится запрос UAC).
    let run = format!(
        "Start-Process -FilePath '{}' -WorkingDirectory '{}' -Verb RunAs",
        ps_quote(&setup.to_string_lossy()),
        ps_quote(&dir.to_string_lossy())
    );
    run_ps(&run, true).map_err(|e| {
        format!("Не удалось запустить установщик VB-CABLE (возможно, отклонён запрос прав администратора): {e}")
    })?;
    if let Ok(mut g) = DEVICES_CACHE.lock() {
        *g = None;
    }
    Ok("Установщик VB-CABLE запущен. Подтвердите установку в его окне и перезагрузите компьютер — затем выберите вывод «CABLE Input (VB-Audio Virtual Cable)».".into())
}

#[tauri::command]
pub fn cmd_voicefx_outputs() -> Vec<OutputDevice> {
    output_devices_cached(0)
}

#[tauri::command]
pub fn cmd_voicefx_vbcable_status() -> VbcableStatus {
    let list = output_devices_cached(0);
    let cable = list.iter().find(|d| d.is_cable).cloned();
    VbcableStatus {
        installed: cable.is_some() || driver_file_present(),
        cable_id: cable.as_ref().map(|c| c.id.clone()).unwrap_or_default(),
        cable_name: cable.as_ref().map(|c| c.name.clone()).unwrap_or_default(),
    }
}

#[tauri::command]
pub async fn cmd_voicefx_vbcable_install() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(install_vbcable_blocking)
        .await
        .map_err(|e| format!("Не удалось выполнить установку VB-CABLE: {e}"))?
}

fn status_snapshot() -> VoiceFxStatus {
    let (running, recording, level, output) = {
        let g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        match g.as_ref() {
            Some(l) if !l.shared.finished.load(Ordering::Relaxed) => (
                true,
                l.shared.rec.load(Ordering::Relaxed),
                f32::from_bits(l.shared.level.load(Ordering::Relaxed)),
                l.shared
                    .output
                    .lock()
                    .map(|s| s.clone())
                    .unwrap_or_else(|_| "default".into()),
            ),
            _ => {
                let rec = g
                    .as_ref()
                    .map(|l| l.shared.rec.load(Ordering::Relaxed))
                    .unwrap_or(false);
                (false, rec, 0.0, String::new())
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
        output,
        vbcable_installed: vbcable_installed_fast(),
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
    all_presets()
}

#[tauri::command]
pub fn cmd_voicefx_start(
    params: Option<FxParams>,
    output: Option<String>,
) -> Result<VoiceFxStatus, String> {
    let p = params.map(|x| x.sanitized());
    let out_mode = output
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".into());
    // Если уже запущено с другим устройством вывода — перезапускаем поток.
    let restart = {
        let g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        g.as_ref()
            .map(|l| {
                !l.shared.finished.load(Ordering::Relaxed)
                    && l.shared
                        .output
                        .lock()
                        .map(|o| *o != out_mode)
                        .unwrap_or(false)
            })
            .unwrap_or(false)
    };
    if restart {
        stop_live();
    }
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
        output: Arc::new(Mutex::new(out_mode)),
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

// ======================= Пользовательские пресеты =======================

fn app_data_dir() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("DeskPilot")
}

fn user_presets_file() -> PathBuf {
    app_data_dir().join("voicefx_presets.json")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct UserPreset {
    id: String,
    name: String,
    #[serde(default)]
    params: FxParams,
}

const USER_GROUP: &str = "Мои пресеты";

fn load_user_presets() -> Vec<UserPreset> {
    let raw = match std::fs::read_to_string(user_presets_file()) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let mut list: Vec<UserPreset> = serde_json::from_str(&raw).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    list.retain_mut(|u| {
        let id = u.id.trim().to_lowercase();
        let name: String = u.name.trim().chars().filter(|c| !c.is_control()).take(30).collect();
        if id.is_empty() || name.is_empty() || !seen.insert(id.clone()) {
            return false;
        }
        u.id = id.clone();
        u.name = name;
        u.params = u.params.clone().sanitized();
        u.params.preset = id;
        true
    });
    list
}

fn save_user_presets(list: &[UserPreset]) -> Result<(), String> {
    let dir = app_data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку настроек: {e}"))?;
    let raw = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(user_presets_file(), raw).map_err(|e| format!("Не удалось сохранить пресет: {e}"))
}

fn user_presets_as_info() -> Vec<PresetInfo> {
    load_user_presets()
        .into_iter()
        .map(|u| PresetInfo { id: u.id, name: u.name, group: USER_GROUP.to_string(), params: u.params })
        .collect()
}

/// Встроенные пресеты + сохранённые пользователем.
pub fn all_presets() -> Vec<PresetInfo> {
    let mut all = presets();
    all.extend(user_presets_as_info());
    all
}

/// Транслитерация кириллицы для id пользовательского пресета.
fn translit(ch: char) -> Option<&'static str> {
    Some(match ch {
        'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'е' => "e", 'ё' => "e",
        'ж' => "zh", 'з' => "z", 'и' => "i", 'й' => "y", 'к' => "k", 'л' => "l", 'м' => "m",
        'н' => "n", 'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t", 'у' => "u",
        'ф' => "f", 'х' => "h", 'ц' => "ts", 'ч' => "ch", 'ш' => "sh", 'щ' => "sch", 'ъ' => "",
        'ы' => "y", 'ь' => "", 'э' => "e", 'ю' => "yu", 'я' => "ya",
        _ => return None,
    })
}

fn slugify(name: &str) -> String {
    let mut s = String::new();
    for ch in name.trim().to_lowercase().chars() {
        if let Some(t) = translit(ch) {
            s.push_str(t);
            continue;
        }
        if ch.is_ascii_alphanumeric() {
            s.push(ch);
        } else if ch.is_alphanumeric() {
            for c in ch.to_lowercase() {
                s.push(c);
            }
        } else if ch.is_whitespace() || ch == '-' || ch == '_' {
            if !s.ends_with('-') && !s.is_empty() {
                s.push('-');
            }
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "my-voice".into()
    } else {
        s.chars().take(32).collect()
    }
}

#[tauri::command]
pub fn cmd_voicefx_save_preset(name: String, params: Option<FxParams>) -> Result<Vec<PresetInfo>, String> {
    let clean_name: String = name.trim().chars().filter(|c| !c.is_control()).take(30).collect();
    if clean_name.is_empty() {
        return Err("Введите название голоса".into());
    }
    let mut p = params.unwrap_or_default().sanitized();
    let id = format!("user-{}", slugify(&clean_name));
    p.preset = id.clone();
    let mut list = load_user_presets();
    if let Some(u) = list.iter_mut().find(|u| u.id == id) {
        u.name = clean_name;
        u.params = p;
    } else {
        list.push(UserPreset { id, name: clean_name, params: p });
    }
    save_user_presets(&list)?;
    Ok(all_presets())
}

#[tauri::command]
pub fn cmd_voicefx_delete_preset(id: String) -> Result<Vec<PresetInfo>, String> {
    let id = id.trim().to_lowercase();
    if !id.starts_with("user-") {
        return Err("Встроенный голос удалить нельзя".into());
    }
    let mut list = load_user_presets();
    let before = list.len();
    list.retain(|u| u.id != id);
    if list.len() == before {
        return Err("Пресет не найден".into());
    }
    save_user_presets(&list)?;
    Ok(all_presets())
}

// ======================= Обработка MP3/WAV-файлов =======================

/// Результат офлайн-обработки аудиофайла.
#[derive(Clone, Debug, Serialize)]
pub struct ProcessedFile {
    pub path: String,
    pub name: String,
    pub seconds: f32,
    pub rate: u32,
    pub size: u64,
}

/// WAV 24 бита стерео из фреймов [-1..1].
fn wav_pcm24_stereo(frames: &[[f32; 2]], rate: u32) -> Vec<u8> {
    let data_len = frames.len() * 6;
    let mut out = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 6).to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for fr in frames {
        for &s in fr {
            let v = (s.clamp(-1.0, 1.0) * 8388607.0) as i32;
            let b = v.to_le_bytes();
            out.extend_from_slice(&b[..3]);
        }
    }
    out
}

const MAX_FILE_SECONDS: usize = 900;

/// Декодирование MP3/WAV в моно-сигнал (symphonia) — возвращает сэмплы и частоту.
fn decode_audio_file(path: &std::path::Path) -> Result<(Vec<f32>, u32), String> {
    use symphonia::core::audio::{SampleBuffer, Signal};
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error as SErr;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let file = std::fs::File::open(path).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(&ext.to_lowercase());
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions { enable_gapless: true, ..Default::default() },
            &MetadataOptions::default(),
        )
        .map_err(|_| "Формат файла не поддерживается. Поддерживаются MP3 и WAV.".to_string())?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .or_else(|| format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL))
        .ok_or_else(|| "В файле не найдена аудиодорожка".to_string())?;
    let track_id = track.id;
    let mut rate = track.codec_params.sample_rate.unwrap_or(0);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|_| "Кодек аудиофайла не поддерживается".to_string())?;
    let mut out: Vec<f32> = Vec::new();
    let mut max_len: Option<usize> = None;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SErr::IoError(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SErr::ResetRequired) => break,
            Err(e) => return Err(format!("Ошибка чтения аудиофайла: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                if rate == 0 {
                    rate = spec.rate;
                }
                let limit = *max_len.get_or_insert_with(|| rate.max(8000) as usize * MAX_FILE_SECONDS);
                let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                buf.copy_interleaved_ref(decoded);
                let ch = spec.channels.count().max(1);
                let samples = buf.samples();
                if ch == 1 {
                    out.extend_from_slice(samples);
                } else {
                    for fr in samples.chunks(ch) {
                        out.push(fr.iter().sum::<f32>() / ch as f32);
                    }
                }
                if out.len() >= limit {
                    out.truncate(limit);
                    break;
                }
            }
            Err(SErr::DecodeError(_)) => continue,
            Err(SErr::IoError(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("Ошибка декодирования аудио: {e}")),
        }
    }
    if rate == 0 {
        rate = 48000;
    }
    if out.is_empty() {
        return Err("В файле нет звука".into());
    }
    Ok((out, rate))
}

fn safe_stem(path: &std::path::Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
    let s: String = stem
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(40)
        .collect();
    if s.trim_matches('_').is_empty() {
        "audio".into()
    } else {
        s
    }
}

fn process_file_blocking(path: &str, params: Option<FxParams>) -> Result<ProcessedFile, String> {
    let pb = PathBuf::from(path);
    if !pb.is_file() {
        return Err("Аудиофайл не найден".into());
    }
    let (mono, rate) = decode_audio_file(&pb)?;
    let p = params.map(|x| x.sanitized()).unwrap_or_else(|| preset_params("none"));
    let mut proc = VoiceProcessor::new(rate, p.clone());
    let mut frames: Vec<[f32; 2]> = Vec::with_capacity(mono.len() + rate as usize / 2);
    for chunk in mono.chunks(4096) {
        frames.extend(proc.process(chunk));
    }
    // Хвост эха/реверба/хоруса: даём ему естественно затухнуть.
    if p.echo > 0.001 || p.space > 0.001 || p.chorus > 0.001 {
        let tail = vec![0f32; (rate as f32 * 0.7) as usize];
        for chunk in tail.chunks(4096) {
            frames.extend(proc.process(chunk));
        }
    }
    let dir = recordings_dir();
    let out_path = dir.join(format!("voice-changer-{}-{}.wav", safe_stem(&pb), super::net::now_stamp()));
    let wav = wav_pcm24_stereo(&frames, rate);
    std::fs::write(&out_path, &wav).map_err(|e| format!("Не удалось сохранить результат: {e}"))?;
    let path_str = out_path.to_string_lossy().to_string();
    if let Ok(mut f) = LAST_FILE.lock() {
        *f = path_str.clone();
    }
    let seconds = frames.len() as f32 / rate as f32;
    let input_name = pb.file_name().and_then(|s| s.to_str()).unwrap_or("audio").to_string();
    Ok(ProcessedFile {
        path: path_str,
        name: input_name,
        seconds,
        rate,
        size: wav.len() as u64,
    })
}

#[tauri::command]
pub async fn cmd_voicefx_process_file(path: String, params: Option<FxParams>) -> Result<ProcessedFile, String> {
    tauri::async_runtime::spawn_blocking(move || process_file_blocking(&path, params))
        .await
        .map_err(|e| format!("Обработка файла прервана: {e}"))?
}

/// Диалог выбора аудиофайла (MP3/WAV). None — пользователь закрыл диалог.
#[tauri::command]
pub fn cmd_voicefx_pick_file() -> Result<Option<String>, String> {
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$d = New-Object System.Windows.Forms.OpenFileDialog
$d.Title = 'Выберите аудиофайл для обработки'
$d.Filter = 'Аудиофайлы (*.mp3;*.wav)|*.mp3;*.wav|Все файлы (*.*)|*.*'
$d.Multiselect = $false
if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::Out.WriteLine($d.FileName) }
"#;
    let out = run_ps(script, true)?;
    for line in out.lines() {
        let s = line.trim();
        if !s.is_empty() {
            return Ok(Some(s.to_string()));
        }
    }
    Ok(None)
}

/// Открыть результат в проигрывателе по умолчанию.
#[tauri::command]
pub fn cmd_voicefx_play_file(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.is_file() {
        return Err("Файл не найден".into());
    }
    let script = format!("Start-Process -FilePath '{}'", ps_quote(&path));
    run_ps(&script, false).map(|_| ())
}

/// Показать файл в Проводнике.
#[tauri::command]
pub fn cmd_voicefx_reveal_file(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.is_file() {
        return Err("Файл не найден".into());
    }
    let script = format!("Start-Process explorer.exe -ArgumentList '/select,\"{}\"'", ps_quote(&path));
    run_ps(&script, false).map(|_| ())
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
        IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, WAVEFORMATEX,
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
        queue: &mut VecDeque<[f32; 2]>,
    ) {
        for f in 0..frames {
            let fr = queue.pop_front().unwrap_or([0.0, 0.0]);
            for c in 0..fmt.channels {
                let s = if fmt.channels == 1 {
                    (fr[0] + fr[1]) * 0.5
                } else if c == 0 {
                    fr[0]
                } else if c == 1 {
                    fr[1]
                } else {
                    (fr[0] + fr[1]) * 0.5
                }
                .clamp(-1.0, 1.0);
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

    /// Выбрать устройство вывода: "default" — система, "cable" — CABLE Input (VB-CABLE),
    /// иначе — id конкретного устройства из списка.
    pub(super) fn resolve_output_device(
        enumerator: &IMMDeviceEnumerator,
        mode: &str,
    ) -> Result<IMMDevice, String> {
        let m = mode.trim();
        if m.is_empty() || m == "default" {
            return unsafe {
                enumerator
                    .GetDefaultAudioEndpoint(eRender, eConsole)
                    .map_err(|_| "Не найдено устройство вывода звука (колонки/наушники)".to_string())
            };
        }
        let want_cable = m == "cable";
        let list = super::output_devices_cached(2000);
        let chosen = if want_cable {
            list.iter().find(|d| d.is_cable).cloned()
        } else {
            list.iter().find(|d| d.id.eq_ignore_ascii_case(m)).cloned()
        };
        let Some(dev) = chosen else {
            if want_cable {
                return Err(
                    "VB-CABLE не найден: установите VB-CABLE или выберите другое устройство вывода"
                        .into(),
                );
            }
            return Err("Выбранное устройство вывода не найдено — выберите другое".into());
        };
        let wide: Vec<u16> = dev.id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            enumerator
                .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                .map_err(|e| format!("Не удалось открыть устройство вывода «{}»: {e}", dev.name))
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

            // --- вывод: колонки/наушники по умолчанию, CABLE Input (VB-CABLE) или выбранное устройство ---
            let out_mode = sh
                .output
                .lock()
                .map(|s| s.clone())
                .unwrap_or_else(|_| "default".into());
            let out_dev = resolve_output_device(&enumerator, &out_mode)?;
            let out_client: IAudioClient = out_dev
                .Activate(CLSCTX_ALL, None::<*const PROPVARIANT>)
                .map_err(|e| format!("Не удалось открыть устройство вывода: {e}"))?;
            let out_fmt_ptr = out_client
                .GetMixFormat()
                .map_err(|e| format!("Не удалось получить формат вывода звука: {e}"))?;
            let out_fmt = parse_format(out_fmt_ptr);
            out_client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, 0u32, 1_000_000, 0, out_fmt_ptr, None)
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
            let mut queue: VecDeque<[f32; 2]> = VecDeque::new();
            let mut resampler: Option<(LinearResampler, LinearResampler)> = None;
            let mut chunk: Vec<f32> = Vec::with_capacity(4096);

            while !sh.stop.load(Ordering::Relaxed) {
                let cur = sh.params.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if cur != last_params {
                    proc.set_params(cur.clone());
                    last_params = cur;
                }

                // 1. Забираем всё, что накопилось с микрофона.
                let mut produced: Vec<[f32; 2]> = Vec::new();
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
                    for fr in &produced {
                        let m = (fr[0] + fr[1]) * 0.5;
                        sum += (m as f64) * (m as f64);
                    }
                    let rms = (sum / produced.len() as f64).sqrt() as f32;
                    sh.level.store(rms.to_bits(), Ordering::Relaxed);

                    // Запись в WAV (по флагу из команды) — моно-микс стерео-выхода.
                    if sh.rec.load(Ordering::Relaxed) {
                        let cap = mic_rate as usize * 900; // не больше 15 минут
                        if let Ok(mut buf) = REC_DATA.lock() {
                            if buf.len() < cap {
                                buf.extend(produced.iter().map(|fr| {
                                    let m = ((fr[0] + fr[1]) * 0.5).clamp(-1.0, 1.0);
                                    (m * 32767.0) as i16
                                }));
                            } else {
                                sh.rec.store(false, Ordering::Relaxed);
                            }
                        }
                    }

                    // В очередь вывода: при разной частоте — пересэмплируем L и R отдельно.
                    if out_fmt.rate == mic_rate {
                        queue.extend(produced);
                    } else {
                        let r = resampler.get_or_insert_with(|| {
                            (
                                LinearResampler::new(mic_rate, out_fmt.rate),
                                LinearResampler::new(mic_rate, out_fmt.rate),
                            )
                        });
                        let left: Vec<f32> = produced.iter().map(|f| f[0]).collect();
                        let right: Vec<f32> = produced.iter().map(|f| f[1]).collect();
                        let rl = r.0.process(&left);
                        let rr = r.1.process(&right);
                        let n = rl.len().min(rr.len());
                        for i in 0..n {
                            queue.push_back([rl[i], rr[i]]);
                        }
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
            formant: -5.0,
            echo: -2.0,
            robot: f32::NAN,
            robot_hz: 500.0,
            phone: 7.0,
            gate: 3.0,
            gain: 50.0,
            mix: 5.0,
            ..FxParams::default()
        }
        .sanitized();
        assert_eq!(bad.preset, "hack");
        assert_eq!(bad.pitch, 12.0);
        assert_eq!(bad.formant, -1.0);
        assert_eq!(bad.echo, 0.0);
        assert_eq!(bad.robot, 0.0);
        assert_eq!(bad.robot_hz, 200.0);
        assert_eq!(bad.phone, 1.0);
        assert_eq!(bad.gate, 1.0);
        assert_eq!(bad.gain, 2.0);
        assert_eq!(bad.mix, 1.0);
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
                ..FxParams::default()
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
        let mono: Vec<f32> = out.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
        let steady = &mono[30000..60000];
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
            .map(|(a, b)| (a - (b[0] + b[1]) * 0.5).abs())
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
            FxParams { preset: "cave".into(), echo: 0.8, ..FxParams::default() },
        );
        let out_dry: Vec<f32> = dry.process(&input).iter().map(|f| f[0]).collect();
        let out_wet: Vec<f32> = wet.process(&input).iter().map(|f| f[0]).collect();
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
        let cfg = FxParams { preset: "phone".into(), phone: 1.0, ..FxParams::default() };
        let rms_tail = |freq: f32| -> f32 {
            let input = sine(rate, freq, 0.6, 0.5);
            let mut p = VoiceProcessor::new(rate, cfg.clone());
            let out = p.process(&input);
            let tail = &out[out.len() / 2..];
            (tail.iter().map(|f| { let x = f[0]; x * x }).sum::<f32>() / tail.len() as f32).sqrt()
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
        let diff: f32 = d
            .iter()
            .zip(r.iter())
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0, f32::max);
        assert!(diff > 0.1, "robot changed signal by {diff}");
        let rms = (r.iter().map(|f| f[0] * f[0]).sum::<f32>() / r.len() as f32).sqrt();
        assert!(rms > 0.05, "robot output rms {rms}");
    }

    #[test]
    fn builtin_presets_have_groups_and_unique_ids() {
        let all = presets();
        assert_eq!(all.len(), 24, "expected 24 presets");
        let mut ids: Vec<&str> = all.iter().map(|p| p.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 24, "preset ids must be unique");
        assert!(all.iter().all(|p| !p.group.is_empty()));
        for p in &all {
            assert_eq!(p.params.preset, p.id);
        }
    }

    #[test]
    fn mix_zero_is_pure_dry() {
        let rate = 48000u32;
        let input = sine(rate, 440.0, 0.2, 0.4);
        let mut proc = VoiceProcessor::new(
            rate,
            FxParams { preset: "robot".into(), robot: 0.85, drive: 0.5, mix: 0.0, ..FxParams::default() },
        );
        let out = proc.process(&input);
        let diff: f32 = input
            .iter()
            .zip(out.iter())
            .map(|(a, b)| (a - b[0]).abs().max((a - b[1]).abs()))
            .fold(0.0, f32::max);
        assert!(diff < 1e-4, "mix=0 diff {diff}");
    }

    #[test]
    fn drive_and_limiter_keep_output_bounded() {
        let rate = 48000u32;
        let input = sine(rate, 220.0, 0.3, 0.9);
        let mut proc = VoiceProcessor::new(
            rate,
            FxParams { preset: "megaphone".into(), phone: 0.85, drive: 1.0, gain: 2.0, ..FxParams::default() },
        );
        let out = proc.process(&input);
        let peak = out
            .iter()
            .flat_map(|f| [f[0], f[1]])
            .fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak <= 1.0001, "peak {peak} exceeds limiter");
        assert!(peak > 0.2, "peak {peak} too quiet");
    }

    #[test]
    fn formant_colors_timbre() {
        let rate = 48000u32;
        let input = sine(rate, 1000.0, 0.4, 0.3);
        let mut flat = VoiceProcessor::new(
            rate,
            FxParams { preset: "test".into(), gate: 0.0, ..FxParams::default() },
        );
        let mut bright = VoiceProcessor::new(
            rate,
            FxParams { preset: "test".into(), gate: 0.0, formant: 0.9, ..FxParams::default() },
        );
        let rms = |v: &[[f32; 2]]| -> f32 {
            let t = &v[v.len() / 2..];
            (t.iter().map(|f| f[0] * f[0]).sum::<f32>() / t.len() as f32).sqrt()
        };
        let a = rms(&flat.process(&input));
        let b = rms(&bright.process(&input));
        assert!((b - a).abs() > 0.02, "formant changed rms from {a} to {b}");
    }

    #[test]
    fn reverb_creates_stereo_width() {
        let rate = 48000u32;
        let input = sine(rate, 440.0, 0.5, 0.4);
        let mut proc = VoiceProcessor::new(
            rate,
            FxParams { preset: "hall".into(), gate: 0.0, space: 0.6, ..FxParams::default() },
        );
        let out = proc.process(&input);
        let diff = out
            .iter()
            .skip(out.len() / 2)
            .map(|f| (f[0] - f[1]).abs())
            .fold(0.0f32, f32::max);
        assert!(diff > 1e-4, "stereo channels identical (diff {diff})");
    }

    #[test]
    fn wav24_stereo_has_valid_header() {
        let frames = vec![[0.1f32, -0.1f32]; 100];
        let wav = wav_pcm24_stereo(&frames, 48000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 100 * 6);
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 2); // stereo
        assert_eq!(u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]), 48000);
        assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 24);
    }

    #[test]
    fn slugify_handles_russian_and_symbols() {
        assert_eq!(slugify("Мой голос!"), "moy-golos");
        assert_eq!(slugify("  "), "my-voice");
        assert_eq!(slugify("Deep Bass 2"), "deep-bass-2");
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
