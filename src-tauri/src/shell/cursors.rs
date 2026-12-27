//! Системные наборы курсоров Windows: генерация .cur-файлов, применение через
//! HKCU\Control Panel\Cursors и SystemParametersInfo(SPI_SETCURSORS) для всего ПК.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DESIGN: usize = 32;
const APP_MIN: u32 = 16;
const APP_MAX: u32 = 96;
const RENDER_MAX: u32 = 256;

#[derive(Clone, Serialize, Deserialize)]
pub struct CursorPackInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub accent: String,
    pub fill: String,
    #[serde(default)]
    pub custom: bool,
    #[serde(default)]
    pub imported: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct UserPack {
    id: String,
    name: String,
    description: String,
    accent: String,
    fill: String,
    /// "custom" — набор, созданный в конструкторе; "imported" — импортированные .cur/.ani.
    kind: String,
    #[serde(default)]
    files: BTreeMap<String, String>,
}

struct Palette {
    fill: [u8; 3],
    outline: [u8; 3],
    accent: [u8; 3],
}

fn hex_color(s: &str) -> [u8; 3] {
    let h = s.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    [255, 255, 255]
}

fn normalize_hex(s: &str) -> Option<String> {
    let h = s.trim().trim_start_matches('#');
    if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(format!("#{}", h.to_ascii_lowercase()))
    } else {
        None
    }
}

fn builtin_packs() -> Vec<CursorPackInfo> {
    vec![
        CursorPackInfo { id: "neon".into(), name: "DeskPilot Неон".into(), description: "Тёмная стрелка с неоново-бирюзовой обводкой".into(), accent: "#22d3ee".into(), fill: "#0c1224".into(), custom: false, imported: false },
        CursorPackInfo { id: "amber".into(), name: "Золотая классика".into(), description: "Тёплый янтарный контур на тёмном фоне".into(), accent: "#fbbf24".into(), fill: "#201808".into(), custom: false, imported: false },
        CursorPackInfo { id: "rose".into(), name: "Розовый кварц".into(), description: "Мягкий розовый контур и тёмная заливка".into(), accent: "#fb7185".into(), fill: "#280a18".into(), custom: false, imported: false },
        CursorPackInfo { id: "azure".into(), name: "Ледяной синий".into(), description: "Холодный голубой контур".into(), accent: "#38bdf8".into(), fill: "#082f49".into(), custom: false, imported: false },
        CursorPackInfo { id: "mono".into(), name: "Монохром".into(), description: "Белая заливка с чёрным контуром".into(), accent: "#111827".into(), fill: "#ffffff".into(), custom: false, imported: false },
    ]
}

fn user_packs_file() -> PathBuf { app_data_dir().join("user_packs.json") }

fn read_user_packs() -> Vec<UserPack> {
    let Ok(text) = std::fs::read_to_string(user_packs_file()) else { return Vec::new() };
    let mut list = serde_json::from_str::<Vec<UserPack>>(&text).unwrap_or_default();
    list.retain(|p| !p.id.is_empty() && (p.kind == "custom" || p.kind == "imported"));
    list
}

fn write_user_packs(list: &[UserPack]) -> Result<(), String> {
    std::fs::create_dir_all(app_data_dir()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(user_packs_file(), text).map_err(|e| e.to_string())
}

fn find_user_pack(pack_id: &str) -> Option<UserPack> {
    read_user_packs().into_iter().find(|p| p.id == pack_id)
}

fn packs_data() -> Vec<CursorPackInfo> {
    let mut out = builtin_packs();
    for up in read_user_packs() {
        out.push(CursorPackInfo {
            id: up.id.clone(),
            name: up.name,
            description: up.description,
            accent: up.accent,
            fill: up.fill,
            custom: true,
            imported: up.kind == "imported",
        });
    }
    out
}

fn palette_for(pack_id: &str) -> Palette {
    let info = packs_data().into_iter().find(|p| p.id == pack_id).unwrap_or_else(|| builtin_packs()[0].clone());
    let mono = pack_id == "mono";
    Palette {
        fill: hex_color(&info.fill),
        outline: hex_color(&info.accent),
        accent: if mono { [255, 255, 255] } else { hex_color(&info.accent) },
    }
}

#[derive(Clone)]
struct Canvas {
    target: usize,
    dim: usize,
    k: f32,
    px: Vec<[u8; 4]>,
}

impl Canvas {
    fn new(target: usize) -> Self {
        let target = target.clamp(APP_MIN as usize, RENDER_MAX as usize);
        let ss = if target <= 96 { 4 } else if target <= 160 { 3 } else { 2 };
        let dim = target * ss;
        Self { target, dim, k: dim as f32 / DESIGN as f32, px: vec![[0, 0, 0, 0]; dim * dim] }
    }

    fn set_px(&mut self, x: i32, y: i32, c: [u8; 3], a: u8) {
        if x < 0 || y < 0 || x >= self.dim as i32 || y >= self.dim as i32 || a == 0 { return; }
        let i = (y as usize) * self.dim + x as usize;
        let dst = self.px[i];
        if dst[3] == 0 || a >= 250 {
            self.px[i] = [c[0], c[1], c[2], a];
        } else {
            let sa = a as u32;
            let da = dst[3] as u32;
            let out_a = sa + da * (255 - sa) / 255;
            if out_a == 0 { return; }
            let blend = |s: u8, d: u8| -> u8 {
                (((s as u32 * sa) + (d as u32 * da * (255 - sa) / 255)) / out_a.max(1)).min(255) as u8
            };
            self.px[i] = [blend(c[0], dst[0]), blend(c[1], dst[1]), blend(c[2], dst[2]), out_a.min(255) as u8];
        }
    }

    fn fill_poly(&mut self, pts: &[(f32, f32)], color: [u8; 3], alpha: u8) {
        if pts.len() < 3 { return; }
        let scaled: Vec<(f32, f32)> = pts.iter().map(|(x, y)| (x * self.k, y * self.k)).collect();
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for (_, y) in &scaled { min_y = min_y.min(*y); max_y = max_y.max(*y); }
        let y0 = (min_y.floor() as i32).max(0);
        let y1 = (max_y.ceil() as i32).min(self.dim as i32 - 1);
        let mut xs: Vec<f32> = Vec::new();
        for y in y0..=y1 {
            let yc = y as f32 + 0.5;
            xs.clear();
            for i in 0..scaled.len() {
                let (x1, y1p) = scaled[i];
                let (x2, y2p) = scaled[(i + 1) % scaled.len()];
                if (y1p <= yc && y2p > yc) || (y2p <= yc && y1p > yc) {
                    xs.push(x1 + (yc - y1p) * (x2 - x1) / (y2p - y1p));
                }
            }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            for pair in xs.chunks(2) {
                if pair.len() == 2 {
                    let xa = ((pair[0] - 0.5).ceil() as i32).max(0);
                    let xb = ((pair[1] - 0.5).floor() as i32).min(self.dim as i32 - 1);
                    for x in xa..=xb { self.set_px(x, y, color, alpha); }
                }
            }
        }
    }

    /// Капсула с аналитическим сглаживанием: толщина задана в координатах 32×32
    /// и одинаково масштабируется без «разбухания» на больших размерах.
    fn line(&mut self, x0d: f32, y0d: f32, x1d: f32, y1d: f32, color: [u8; 3], alpha: u8, thickness: f32) {
        let x0 = x0d * self.k;
        let y0 = y0d * self.k;
        let x1 = x1d * self.k;
        let y1 = y1d * self.k;
        let r = (thickness * self.k * 0.5).max(0.5);
        let minx = ((x0.min(x1) - r).floor() as i32).max(0);
        let maxx = ((x0.max(x1) + r).ceil() as i32).min(self.dim as i32 - 1);
        let miny = ((y0.min(y1) - r).floor() as i32).max(0);
        let maxy = ((y0.max(y1) + r).ceil() as i32).min(self.dim as i32 - 1);
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len2 = dx * dx + dy * dy;
        for y in miny..=maxy {
            for x in minx..=maxx {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let t = if len2 > 0.0001 { (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let qx = x0 + t * dx;
                let qy = y0 + t * dy;
                let dist = ((px - qx) * (px - qx) + (py - qy) * (py - qy)).sqrt();
                let cov = (r - dist + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (alpha as f32 * cov).round().clamp(0.0, 255.0) as u8;
                    self.set_px(x, y, color, a);
                }
            }
        }
    }

    fn stroke_poly(&mut self, pts: &[(f32, f32)], color: [u8; 3], alpha: u8, thickness: f32) {
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            self.line(a.0, a.1, b.0, b.1, color, alpha, thickness);
        }
    }

    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 3], alpha: u8) {
        let px0 = ((x0 as f32) * self.k).round() as i32;
        let py0 = ((y0 as f32) * self.k).round() as i32;
        let px1 = ((x1 as f32 + 1.0) * self.k).round() as i32 - 1;
        let py1 = ((y1 as f32 + 1.0) * self.k).round() as i32 - 1;
        for y in py0.max(0)..=py1.min(self.dim as i32 - 1) {
            for x in px0.max(0)..=px1.min(self.dim as i32 - 1) { self.set_px(x, y, color, alpha); }
        }
    }

    fn stroke_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: [u8; 3], alpha: u8, thickness: f32) {
        self.line(x0, y0, x1, y0, color, alpha, thickness);
        self.line(x1, y0, x1, y1, color, alpha, thickness);
        self.line(x1, y1, x0, y1, color, alpha, thickness);
        self.line(x0, y1, x0, y0, color, alpha, thickness);
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, color: [u8; 3], alpha: u8, thickness: f32) {
        let segs = 72;
        let mut prev = (cx + r, cy);
        for i in 1..=segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            let p = (cx + r * a.cos(), cy + r * a.sin());
            self.line(prev.0, prev.1, p.0, p.1, color, alpha, thickness);
            prev = p;
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: [u8; 3], alpha: u8) {
        let cxp = cx * self.k;
        let cyp = cy * self.k;
        let rp = r * self.k;
        let x0 = ((cxp - rp - 1.0).floor() as i32).max(0);
        let x1 = ((cxp + rp + 1.0).ceil() as i32).min(self.dim as i32 - 1);
        let y0 = ((cyp - rp - 1.0).floor() as i32).max(0);
        let y1 = ((cyp + rp + 1.0).ceil() as i32).min(self.dim as i32 - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cxp;
                let dy = y as f32 + 0.5 - cyp;
                let cov = (rp - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (alpha as f32 * cov).round().clamp(0.0, 255.0) as u8;
                    self.set_px(x, y, color, a);
                }
            }
        }
    }

    fn downsample(&self) -> image::RgbaImage {
        let ss = (self.dim / self.target).max(1);
        let mut out = image::RgbaImage::new(self.target as u32, self.target as u32);
        let n = (ss * ss) as u64;
        for ty in 0..self.target {
            for tx in 0..self.target {
                let mut sr = 0u64;
                let mut sg = 0u64;
                let mut sb = 0u64;
                let mut sa = 0u64;
                for dy in 0..ss {
                    let row = (ty * ss + dy) * self.dim + tx * ss;
                    for dx in 0..ss {
                        let p = self.px[row + dx];
                        let a = p[3] as u64;
                        sr += p[0] as u64 * a;
                        sg += p[1] as u64 * a;
                        sb += p[2] as u64 * a;
                        sa += a;
                    }
                }
                let alpha = (sa / n) as u8;
                let (r, g, b) = if sa > 0 { ((sr / sa) as u8, (sg / sa) as u8, (sb / sa) as u8) } else { (0, 0, 0) };
                out.put_pixel(tx as u32, ty as u32, image::Rgba([r, g, b, alpha]));
            }
        }
        out
    }
}

fn arrow_pts(scale: f32, ox: f32, oy: f32) -> Vec<(f32, f32)> {
    let base = [(0.0, 0.0), (0.0, 22.0), (6.0, 16.5), (10.5, 26.0), (14.5, 24.0), (10.0, 15.0), (18.5, 15.0)];
    base.iter().map(|(x, y)| (ox + x * scale, oy + y * scale)).collect()
}

fn draw_arrow(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    let pts = arrow_pts(1.0, 2.0, 2.0);
    c.fill_poly(&pts, p.fill, 255);
    c.stroke_poly(&pts, p.outline, 255, 1.8);
    *hotspot = (2, 2);
}

fn draw_hand(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    let pts = [(14.0, 3.0), (18.0, 3.0), (18.0, 14.0), (21.0, 13.0), (25.0, 16.0), (25.0, 23.0), (21.5, 28.0), (13.0, 28.0), (8.0, 22.0), (8.0, 19.0), (10.0, 18.0), (12.0, 21.0), (14.0, 19.0)];
    c.fill_poly(&pts, p.fill, 255);
    c.stroke_poly(&pts, p.outline, 255, 1.7);
    c.line(18.0, 14.0, 18.0, 20.0, p.outline, 255, 1.0);
    c.line(21.0, 13.5, 21.5, 20.0, p.outline, 255, 1.0);
    *hotspot = (16, 4);
}

fn draw_ibeam(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    c.rect(14, 6, 17, 25, p.fill, 255);
    c.rect(10, 4, 21, 7, p.fill, 255);
    c.rect(10, 24, 21, 27, p.fill, 255);
    c.stroke_rect(13.0, 5.0, 18.0, 26.0, p.outline, 255, 1.5);
    c.line(10.0, 5.0, 21.0, 5.0, p.outline, 255, 1.7);
    c.line(10.0, 26.0, 21.0, 26.0, p.outline, 255, 1.7);
    *hotspot = (15, 16);
}

fn draw_cross(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    c.line(16.0, 4.0, 16.0, 28.0, p.fill, 255, 4.2);
    c.line(4.0, 16.0, 28.0, 16.0, p.fill, 255, 4.2);
    c.line(16.0, 4.0, 16.0, 28.0, p.outline, 255, 1.6);
    c.line(4.0, 16.0, 28.0, 16.0, p.outline, 255, 1.6);
    c.fill_circle(16.0, 16.0, 2.0, p.accent, 255);
    *hotspot = (16, 16);
}

fn draw_busy(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    c.circle(16.0, 16.0, 10.0, p.outline, 255, 2.6);
    c.circle(16.0, 16.0, 5.5, p.accent, 255, 1.4);
    c.line(16.0, 16.0, 22.0, 10.0, p.accent, 255, 1.6);
    *hotspot = (16, 16);
}

fn draw_work(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    let pts = arrow_pts(0.82, 2.0, 2.0);
    c.fill_poly(&pts, p.fill, 255);
    c.stroke_poly(&pts, p.outline, 255, 1.7);
    c.fill_circle(24.0, 24.0, 6.5, p.fill, 255);
    c.circle(24.0, 24.0, 6.5, p.outline, 255, 1.7);
    c.line(24.0, 24.0, 24.0, 20.0, p.accent, 255, 1.3);
    c.line(24.0, 24.0, 27.0, 26.0, p.accent, 255, 1.3);
    *hotspot = (2, 2);
}

fn draw_help(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    let pts = arrow_pts(0.84, 2.0, 2.0);
    c.fill_poly(&pts, p.fill, 255);
    c.stroke_poly(&pts, p.outline, 255, 1.7);
    c.fill_circle(24.0, 23.0, 7.0, p.fill, 255);
    c.circle(24.0, 23.0, 7.0, p.outline, 255, 1.7);
    c.line(21.5, 20.0, 23.5, 19.0, p.accent, 255, 1.4);
    c.line(23.5, 19.0, 25.5, 20.0, p.accent, 255, 1.4);
    c.line(25.5, 20.0, 24.5, 23.0, p.accent, 255, 1.4);
    c.line(24.5, 23.0, 24.0, 24.5, p.accent, 255, 1.4);
    c.fill_circle(24.0, 27.0, 1.15, p.accent, 255);
    *hotspot = (2, 2);
}

fn draw_unavailable(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    c.fill_circle(16.0, 16.0, 11.0, p.fill, 255);
    c.circle(16.0, 16.0, 11.0, p.outline, 255, 2.3);
    c.line(8.5, 8.5, 23.5, 23.5, p.outline, 255, 2.3);
    *hotspot = (16, 16);
}

fn draw_resize(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16), angle_deg: f32) {
    let ang = angle_deg.to_radians();
    let (ca, sa) = (ang.cos(), ang.sin());
    let tr = |x: f32, y: f32| -> (f32, f32) { (16.0 + x * ca - y * sa, 16.0 + x * sa + y * ca) };
    let line_pts = [tr(-9.0, 0.0), tr(9.0, 0.0)];
    c.line(line_pts[0].0, line_pts[0].1, line_pts[1].0, line_pts[1].1, p.outline, 255, 2.5);
    for dir in [-1.0f32, 1.0] {
        let tip = tr(dir * 12.0, 0.0);
        let b1 = tr(dir * 6.0, -5.0);
        let b2 = tr(dir * 6.0, 5.0);
        let tri = [tip, b1, b2];
        c.fill_poly(&tri, p.fill, 255);
        c.stroke_poly(&tri, p.outline, 255, 1.5);
    }
    *hotspot = (16, 16);
}

fn draw_move(c: &mut Canvas, p: &Palette, hotspot: &mut (u16, u16)) {
    for ang in [0.0f32, 90.0] {
        let rad = ang.to_radians();
        let (ca, sa) = (rad.cos(), rad.sin());
        let tr = |x: f32, y: f32| -> (f32, f32) { (16.0 + x * ca - y * sa, 16.0 + x * sa + y * ca) };
        let a = tr(-9.0, 0.0);
        let b = tr(9.0, 0.0);
        c.line(a.0, a.1, b.0, b.1, p.outline, 255, 2.1);
        for dir in [-1.0f32, 1.0] {
            let tri = [tr(dir * 12.0, 0.0), tr(dir * 6.0, -5.0), tr(dir * 6.0, 5.0)];
            c.fill_poly(&tri, p.fill, 255);
            c.stroke_poly(&tri, p.outline, 255, 1.4);
        }
    }
    *hotspot = (16, 16);
}

fn build_cursor(role: &str, p: &Palette, target: usize) -> (Canvas, (u16, u16)) {
    let mut c = Canvas::new(target);
    let mut hs = (1u16, 1u16);
    match role {
        "Arrow" | "UpArrow" | "Pin" | "Pan" | "Person" => draw_arrow(&mut c, p, &mut hs),
        "Hand" | "NWPen" => draw_hand(&mut c, p, &mut hs),
        "IBeam" => draw_ibeam(&mut c, p, &mut hs),
        "Crosshair" => draw_cross(&mut c, p, &mut hs),
        "Wait" => draw_busy(&mut c, p, &mut hs),
        "AppStarting" => draw_work(&mut c, p, &mut hs),
        "Help" => draw_help(&mut c, p, &mut hs),
        "No" => draw_unavailable(&mut c, p, &mut hs),
        "SizeNS" => draw_resize(&mut c, p, &mut hs, 90.0),
        "SizeWE" => draw_resize(&mut c, p, &mut hs, 0.0),
        "SizeNWSE" => draw_resize(&mut c, p, &mut hs, 45.0),
        "SizeNESW" => draw_resize(&mut c, p, &mut hs, -45.0),
        "SizeAll" => draw_move(&mut c, p, &mut hs),
        _ => draw_arrow(&mut c, p, &mut hs),
    }
    (c, hs)
}

const ROLES: &[(&str, &str)] = &[
    ("Arrow", "arrow.cur"), ("Help", "help.cur"), ("AppStarting", "working.cur"),
    ("Wait", "busy.cur"), ("Crosshair", "cross.cur"), ("IBeam", "text.cur"),
    ("NWPen", "pen.cur"), ("No", "unavail.cur"), ("SizeNS", "sizens.cur"),
    ("SizeWE", "sizewe.cur"), ("SizeNWSE", "sizenwse.cur"), ("SizeNESW", "sizenesw.cur"),
    ("SizeAll", "sizeall.cur"), ("UpArrow", "uparrow.cur"), ("Hand", "hand.cur"), ("Pin", "pin.cur"),
];

fn clamp_cursor_size(size: u32) -> u32 { size.clamp(APP_MIN, APP_MAX) }
fn clamp_render_size(size: u32) -> u32 { size.clamp(APP_MIN, RENDER_MAX) }

/// Стандартные размеры Windows: 32, 48, 64, 80, 96 (шаг 16 от 32).
fn clamp_system_size(size: u32) -> u32 {
    let s = clamp_cursor_size(size);
    if s <= 32 { 32 } else { (32 + ((s - 32 + 8) / 16) * 16).min(APP_MAX) }
}

fn scaled_hotspot(hs: (u16, u16), size: usize) -> (u16, u16) {
    let k = size as f32 / DESIGN as f32;
    (((hs.0 as f32 * k).round() as i32).clamp(0, size as i32 - 1) as u16,
     ((hs.1 as f32 * k).round() as i32).clamp(0, size as i32 - 1) as u16)
}

fn render_cursor(role: &str, p: &Palette, size: usize) -> (image::RgbaImage, (u16, u16)) {
    let size = clamp_render_size(size as u32) as usize;
    let (c, hs) = build_cursor(role, p, size);
    (c.downsample(), scaled_hotspot(hs, size))
}

fn image_asset(img: &image::RgbaImage, hs: (u16, u16)) -> serde_json::Value {
    let mut buf: Vec<u8> = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buf);
    if image::DynamicImage::ImageRgba8(img.clone()).write_to(&mut cursor, image::ImageFormat::Png).is_err() {
        return serde_json::json!({});
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&buf);
    serde_json::json!({ "url": format!("data:image/png;base64,{b64}"), "hotspot": [hs.0, hs.1] })
}

fn write_cur(path: &Path, img: &image::RgbaImage, hotspot: (u16, u16)) -> Result<(), String> {
    let size = img.width() as usize;
    if img.height() as usize != size || size < APP_MIN as usize || size > RENDER_MAX as usize {
        return Err("Курсор имеет недопустимый размер".into());
    }
    let hs_x = hotspot.0.min(size.saturating_sub(1) as u16);
    let hs_y = hotspot.1.min(size.saturating_sub(1) as u16);
    let xor_len = size * size * 4;
    let and_row = ((size + 31) / 32) * 4;
    let and_len = and_row * size;
    let image_size = 40 + xor_len + and_len;
    let mut out: Vec<u8> = Vec::with_capacity(6 + 16 + image_size);
    out.extend_from_slice(&[0, 0, 2, 0, 1, 0]);
    out.push(if size >= 256 { 0 } else { size as u8 });
    out.push(if size >= 256 { 0 } else { size as u8 });
    out.push(0); out.push(0);
    out.extend_from_slice(&hs_x.to_le_bytes());
    out.extend_from_slice(&hs_y.to_le_bytes());
    out.extend_from_slice(&(image_size as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size as i32) * 2).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&((xor_len + and_len) as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..size).rev() {
        for x in 0..size {
            let p = img.get_pixel(x as u32, y as u32);
            out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    for y in (0..size).rev() {
        let mut row = vec![0u8; and_row];
        for x in 0..size {
            if img.get_pixel(x as u32, y as u32)[3] == 0 {
                row[x / 8] |= 1 << (7 - (x % 8));
            }
        }
        out.extend_from_slice(&row);
    }
    std::fs::write(path, out).map_err(|e| format!("Не удалось записать {}: {e}", path.display()))
}

fn app_data_dir() -> PathBuf {
    std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir())
        .join("DeskPilot").join("cursors")
}

fn imported_pack_dir(id: &str) -> PathBuf { app_data_dir().join("imported").join(id) }
fn backup_file() -> PathBuf { app_data_dir().join("original_cursors.json") }
fn size_backup_file() -> PathBuf { app_data_dir().join("original_cursor_size.json") }
fn state_file() -> PathBuf { app_data_dir().join("cursor_state.json") }

fn default_cursor_size() -> u32 { 32 }

#[derive(Clone, Serialize, Deserialize)]
pub struct CursorState {
    pub pack: String,
    pub scope: String,
    #[serde(default = "default_cursor_size")]
    pub size: u32,
    #[serde(default = "default_cursor_size")]
    pub effective_size: u32,
}

impl Default for CursorState {
    fn default() -> Self {
        Self { pack: String::new(), scope: "system".into(), size: default_cursor_size(), effective_size: default_cursor_size() }
    }
}

fn read_state() -> CursorState {
    if let Ok(text) = std::fs::read_to_string(state_file()) {
        if let Ok(mut st) = serde_json::from_str::<CursorState>(&text) {
            if st.scope != "app" && st.scope != "system" { st.scope = "system".into(); }
            st.size = if st.scope == "app" { clamp_cursor_size(st.size) } else { clamp_system_size(st.size) };
            st.effective_size = clamp_render_size(if st.effective_size == 0 { st.size } else { st.effective_size });
            return st;
        }
    }
    CursorState::default()
}

fn write_state(st: &CursorState) -> Result<(), String> {
    std::fs::create_dir_all(app_data_dir()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
    std::fs::write(state_file(), text).map_err(|e| e.to_string())
}

fn read_reg_dword(path: &str, name: &str) -> Option<u32> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = hkcu.open_subkey(path).ok()?;
    key.get_value(name).ok()
}

fn set_reg_dword(path: &str, name: &str, value: Option<u32>) {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    match value {
        Some(v) => {
            if let Ok((key, _)) = hkcu.create_subkey(path) {
                let _ = key.set_value(name, &v);
            }
        }
        None => {
            if let Ok(key) = hkcu.open_subkey_with_flags(path, winreg::enums::KEY_SET_VALUE) {
                let _ = key.delete_value(name);
            }
        }
    }
}

fn ensure_size_backup() {
    let bf = size_backup_file();
    if bf.exists() { return; }
    let base = read_reg_dword("Control Panel\\Cursors", "CursorBaseSize");
    let acc = read_reg_dword("Software\\Microsoft\\Accessibility", "CursorSize");
    let data = serde_json::json!({ "cursor_base_size": base, "cursor_size": acc });
    let _ = std::fs::create_dir_all(app_data_dir());
    let _ = std::fs::write(&bf, serde_json::to_string_pretty(&data).unwrap_or_else(|_| "{}".into()));
}

fn restore_size_registry() {
    let bf = size_backup_file();
    let Ok(text) = std::fs::read_to_string(&bf) else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return };
    let base = v.get("cursor_base_size").and_then(|x| x.as_u64()).map(|x| x as u32);
    let acc = v.get("cursor_size").and_then(|x| x.as_u64()).map(|x| x as u32);
    set_reg_dword("Control Panel\\Cursors", "CursorBaseSize", base);
    set_reg_dword("Software\\Microsoft\\Accessibility", "CursorSize", acc);
}

/// Масштаб системных курсоров Windows в крупных шагах (100%, 150%, 200%...).
#[cfg(windows)]
fn system_cursor_metric() -> i32 {
    unsafe {
        use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
        use windows::Win32::UI::WindowsAndMessaging::SM_CXCURSOR;
        let dpi = GetDpiForSystem();
        let dpi = if dpi == 0 { 96 } else { dpi };
        let m = GetSystemMetricsForDpi(SM_CXCURSOR, dpi);
        if m > 0 { m } else { 32 }
    }
}

#[cfg(not(windows))]
fn system_cursor_metric() -> i32 { 32 }

fn effective_size_for_base(base: u32) -> u32 {
    let metric = system_cursor_metric().max(1) as f32;
    let scale = metric / 32.0;
    let eff = (base as f32 * scale).round().max(APP_MIN as f32) as u32;
    clamp_render_size(eff)
}

fn actual_system_sizes() -> (u32, u32) {
    let raw = read_reg_dword("Control Panel\\Cursors", "CursorBaseSize").unwrap_or(32);
    // Windows не поддерживает системные курсоры меньше 32 px: даже если в реестре
    // осталось старое значение (например, 20 px), фактически используется 32 px.
    let base = raw.clamp(32, RENDER_MAX);
    (base, effective_size_for_base(base))
}

#[cfg(windows)]
fn refresh_size_loaded(base: u32) -> bool {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPI_SETCURSORS, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
            SYSTEM_PARAMETERS_INFO_ACTION,
        };
        let flags = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
        let p = base as usize as *mut core::ffi::c_void;
        // 0x2029 — недокументированный SPI_SETCURSORSIZE: Windows перезагружает
        // курсоры с новым CursorBaseSize (используется параметром Accessibility).
        let a = SystemParametersInfoW(SYSTEM_PARAMETERS_INFO_ACTION(0x2029), 0, Some(p), flags).is_ok();
        let b = SystemParametersInfoW(SPI_SETCURSORS, 0, None, flags).is_ok();
        a || b
    }
}

#[cfg(not(windows))]
fn refresh_size_loaded(_base: u32) -> bool { true }

fn refresh_system_cursors(_unused: ()) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_SETCURSORS, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE};
        // SPI_SETCURSORS может вернуть FALSE при уже установленных курсорах/нулевом LastError;
        // значения реестра к этому моменту уже записаны, поэтому не считаем это ошибкой.
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
    Ok(())
}

/// Применяет базовый размер Windows и возвращает (фактический base, фактический размер на экране).
/// Если Windows не принял выбранный размер, реестр откатывается к прежним значениям.
fn apply_system_size(requested: u32) -> (u32, u32) {
    let requested = clamp_system_size(requested);
    let prev_base = read_reg_dword("Control Panel\\Cursors", "CursorBaseSize");
    let prev_acc = read_reg_dword("Software\\Microsoft\\Accessibility", "CursorSize");
    ensure_size_backup();
    set_reg_dword("Control Panel\\Cursors", "CursorBaseSize", Some(requested));
    let slider = (((requested - 32) / 16) + 1).clamp(1, 15);
    set_reg_dword("Software\\Microsoft\\Accessibility", "CursorSize", Some(slider));
    let loaded = refresh_size_loaded(requested);
    if !loaded {
        set_reg_dword("Control Panel\\Cursors", "CursorBaseSize", prev_base);
        set_reg_dword("Software\\Microsoft\\Accessibility", "CursorSize", prev_acc);
        let _ = refresh_system_cursors(());
    }
    actual_system_sizes()
}

fn restore_registry_internal() -> Result<(), String> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags("Control Panel\\Cursors", winreg::enums::KEY_READ | winreg::enums::KEY_WRITE)
        .map_err(|e| format!("Нет доступа к настройкам курсоров Windows: {e}"))?;
    let bf = backup_file();
    if bf.exists() {
        if let Ok(text) = std::fs::read_to_string(&bf) {
            if let Ok(serde_json::Value::Object(map)) = serde_json::from_str(&text) {
                let current: Vec<String> = key.enum_values().flatten().map(|(n, _)| n).collect();
                for name in current { if !map.contains_key(&name) { let _ = key.delete_value(&name); } }
                for (name, val) in map {
                    if let Some(s) = val.as_str() { let _ = key.set_value(name.as_str(), &s.to_string()); }
                }
                restore_size_registry();
                refresh_system_cursors(())?;
                return Ok(());
            }
        }
    }
    // Нет резервной копии: пустые значения заставляют Windows использовать схему по умолчанию.
    for (role, _) in ROLES { let _ = key.set_value(*role, &""); }
    let _ = key.delete_value("");
    restore_size_registry();
    refresh_system_cursors(())?;
    Ok(())
}

fn backup_registry(key: &winreg::RegKey) {
    let bf = backup_file();
    if bf.exists() { return; }
    let mut map = serde_json::Map::new();
    for item in key.enum_values().flatten() {
        if let Ok(v) = key.get_value::<String, _>(&item.0) { map.insert(item.0, serde_json::Value::String(v)); }
    }
    let _ = std::fs::create_dir_all(app_data_dir());
    let _ = std::fs::write(&bf, serde_json::to_string_pretty(&serde_json::Value::Object(map)).unwrap_or_else(|_| "{}".into()));
}

fn png_asset(role: &str, p: &Palette, size: usize) -> serde_json::Value {
    let (img, hs) = render_cursor(role, p, size);
    image_asset(&img, hs)
}

fn pack_assets(pack_id: &str, size: usize) -> serde_json::Value {
    let size = clamp_render_size(size as u32) as usize;
    if let Some(up) = find_user_pack(pack_id) {
        if up.kind == "imported" {
            return imported_pack_assets(&up, size);
        }
    }
    let palette = palette_for(pack_id);
    serde_json::json!({
        "arrow": png_asset("Arrow", &palette, size),
        "pointer": png_asset("Hand", &palette, size),
        "text": png_asset("IBeam", &palette, size),
        "crosshair": png_asset("Crosshair", &palette, size),
        "wait": png_asset("Wait", &palette, size),
        "progress": png_asset("AppStarting", &palette, size),
        "help": png_asset("Help", &palette, size),
        "not_allowed": png_asset("No", &palette, size),
        "move": png_asset("SizeAll", &palette, size),
        "ns": png_asset("SizeNS", &palette, size),
        "we": png_asset("SizeWE", &palette, size),
        "nwse": png_asset("SizeNWSE", &palette, size),
        "nesw": png_asset("SizeNESW", &palette, size)
    })
}

fn le_u16(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}

fn le_u32(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn le_i32(b: &[u8], o: usize) -> Option<i32> {
    b.get(o..o + 4).map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

struct CurEntry {
    width: u32,
    height: u32,
    hotspot: (u16, u16),
    offset: usize,
    size: usize,
}

fn parse_cur_directory(data: &[u8]) -> Result<(u16, Vec<CurEntry>), String> {
    if data.len() < 6 { return Err("Файл курсора слишком короткий".into()); }
    if le_u16(data, 0) != Some(0) { return Err("Повреждённый заголовок курсора".into()); }
    let typ = le_u16(data, 2).ok_or_else(|| "Повреждённый заголовок курсора".to_string())?;
    if typ != 1 && typ != 2 { return Err("Файл не является курсором (.cur/.ico)".into()); }
    let count = le_u16(data, 4).unwrap_or(0) as usize;
    if count == 0 || count > 256 { return Err("В файле нет изображений курсора".into()); }
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let base = 6 + i * 16;
        if base + 16 > data.len() { return Err("Таблица изображений курсора повреждена".into()); }
        let wb = data[base];
        let hb = data[base + 1];
        let width = if wb == 0 { 256 } else { wb as u32 };
        let height = if hb == 0 { 256 } else { hb as u32 };
        let hs_x = le_u16(data, base + 4).unwrap_or(0);
        let hs_y = le_u16(data, base + 6).unwrap_or(0);
        let hotspot = if typ == 2 { (hs_x, hs_y) } else { ((width / 2) as u16, (height / 2) as u16) };
        let size = le_u32(data, base + 8).unwrap_or(0) as usize;
        let offset = le_u32(data, base + 12).unwrap_or(0) as usize;
        if size == 0 || offset.checked_add(size).map(|e| e > data.len()).unwrap_or(true) {
            return Err("Изображение курсора выходит за пределы файла".into());
        }
        entries.push(CurEntry { width, height, hotspot, offset, size });
    }
    Ok((typ, entries))
}

fn find_icon_chunk(data: &[u8], start: usize, end: usize) -> Option<Vec<u8>> {
    let mut off = start;
    let end = end.min(data.len());
    while off + 8 <= end {
        let id = data.get(off..off + 4)?;
        let size = le_u32(data, off + 4)? as usize;
        let ds = off + 8;
        if ds > end { break; }
        let de = ds.saturating_add(size).min(end);
        if id == b"icon" { return Some(data[ds..de].to_vec()); }
        if id == b"LIST" && ds + 4 <= de {
            if let Some(v) = find_icon_chunk(data, ds + 4, de) { return Some(v); }
        }
        off = de + (size & 1);
    }
    None
}

fn extract_ani_first_frame(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"ACON" {
        return Err("Повреждённый анимированный курсор (.ani)".into());
    }
    find_icon_chunk(data, 12, data.len()).ok_or_else(|| "В .ani не найден кадр курсора".into())
}

fn decode_single_image(image: &[u8]) -> Result<image::RgbaImage, String> {
    const PNG_SIG: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    if image.len() >= 8 && &image[0..8] == PNG_SIG {
        let img = image::load_from_memory_with_format(image, image::ImageFormat::Png)
            .map_err(|e| format!("PNG в курсоре не читается: {e}"))?;
        return Ok(img.to_rgba8());
    }
    if image.len() < 40 { return Err("Слишком короткое изображение курсора".into()); }
    let header_size = le_u32(image, 0).unwrap_or(0) as usize;
    if header_size < 40 || header_size > image.len() { return Err("Некорректный BITMAPINFOHEADER".into()); }
    let width = le_i32(image, 4).unwrap_or(0);
    let raw_height = le_i32(image, 8).unwrap_or(0);
    if width <= 0 || width > 512 || raw_height == 0 { return Err("Некорректный размер изображения курсора".into()); }
    let top_down = raw_height < 0;
    let full_h = raw_height.unsigned_abs() as usize;
    let pix_h = if full_h % 2 == 0 { full_h / 2 } else { full_h };
    if pix_h == 0 || pix_h > 512 { return Err("Некорректная высота изображения курсора".into()); }
    let bpp = le_u16(image, 14).unwrap_or(0);
    let compression = le_u32(image, 16).unwrap_or(0);
    if compression != 0 { return Err("Сжатые DIB-курсоры не поддерживаются".into()); }
    if !matches!(bpp, 1 | 4 | 8 | 24 | 32) { return Err(format!("Формат курсора {bpp} бит не поддерживается")); }
    let colors_used = le_u32(image, 32).unwrap_or(0) as usize;
    let palette_entries = if bpp <= 8 {
        let c = if colors_used > 0 { colors_used } else { 1usize << bpp };
        c.min(256)
    } else { 0 };
    let palette_start = header_size;
    let data_start = palette_start.saturating_add(palette_entries * 4);
    let w = width as usize;
    let xor_stride = ((w * bpp as usize + 31) / 32) * 4;
    let xor_size = xor_stride.saturating_mul(pix_h);
    if data_start.checked_add(xor_size).map(|e| e > image.len()).unwrap_or(true) {
        return Err("Данные изображения курсора обрезаны".into());
    }
    let mask_start = data_start + xor_size;
    let mask_stride = ((w + 31) / 32) * 4;
    let mask_available = mask_start.checked_add(mask_stride.saturating_mul(pix_h)).map(|e| e <= image.len()).unwrap_or(false);
    let mut palette = [[0u8; 3]; 256];
    for i in 0..palette_entries {
        let o = palette_start + i * 4;
        if o + 4 <= image.len() { palette[i] = [image[o + 2], image[o + 1], image[o]]; }
    }
    let mut img = image::RgbaImage::new(width as u32, pix_h as u32);
    let mut any_alpha = false;
    for y in 0..pix_h {
        let src_row = if top_down { y } else { pix_h - 1 - y };
        let row_off = data_start + src_row * xor_stride;
        for x in 0..w {
            let (r, g, b, a) = match bpp {
                32 => {
                    let o = row_off + x * 4;
                    if o + 4 <= image.len() {
                        (image[o + 2], image[o + 1], image[o], image[o + 3])
                    } else { (0, 0, 0, 0) }
                }
                24 => {
                    let o = row_off + x * 3;
                    if o + 3 <= image.len() { (image[o + 2], image[o + 1], image[o], 255) } else { (0, 0, 0, 255) }
                }
                8 => {
                    let idx = image.get(row_off + x).copied().unwrap_or(0) as usize;
                    let c = palette[idx.min(255)];
                    (c[0], c[1], c[2], 255)
                }
                4 => {
                    let byte = image.get(row_off + x / 2).copied().unwrap_or(0);
                    let idx = if x % 2 == 0 { (byte >> 4) & 0x0f } else { byte & 0x0f } as usize;
                    let c = palette[idx.min(255)];
                    (c[0], c[1], c[2], 255)
                }
                1 => {
                    let byte = image.get(row_off + x / 8).copied().unwrap_or(0);
                    let idx = if byte & (0x80 >> (x % 8)) != 0 { 1 } else { 0 };
                    let c = palette[idx.min(255)];
                    (c[0], c[1], c[2], 255)
                }
                _ => (0, 0, 0, 255),
            };
            if a > 0 { any_alpha = true; }
            img.put_pixel(x as u32, y as u32, image::Rgba([r, g, b, a]));
        }
    }
    if bpp != 32 || !any_alpha {
        if mask_available {
            for y in 0..pix_h {
                let src_row = if top_down { y } else { pix_h - 1 - y };
                for x in 0..w {
                    let mo = mask_start + src_row * mask_stride + x / 8;
                    let bit = image.get(mo).map(|b| (b >> (7 - (x % 8))) & 1).unwrap_or(0);
                    let p = img.get_pixel_mut(x as u32, y as u32);
                    p[3] = if bit == 0 { 255 } else { 0 };
                }
            }
        } else if bpp == 32 {
            for p in img.pixels_mut() { if p[3] == 0 { p[3] = 255; } }
        }
    }
    Ok(img)
}

fn decode_cur_best(data: &[u8], target: usize) -> Result<(image::RgbaImage, (u16, u16)), String> {
    let target = clamp_render_size(target as u32) as usize;
    let ani_frame;
    let bytes: &[u8] = if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"ACON" {
        ani_frame = extract_ani_first_frame(data)?;
        &ani_frame
    } else { data };
    let (_typ, mut entries) = parse_cur_directory(bytes)?;
    entries.sort_by_key(|e| {
        let w = e.width as i32;
        let t = target as i32;
        if w >= t { w - t } else { (t - w) * 2 }
    });
    let mut last_err = String::new();
    for e in entries {
        let slice = &bytes[e.offset..e.offset + e.size];
        match decode_single_image(slice) {
            Ok(img) => {
                let orig_w = img.width().max(1) as usize;
                let orig_h = img.height().max(1) as usize;
                let mut hs = e.hotspot;
                let out = if orig_w == target && orig_h == target {
                    img
                } else {
                    let scaled = image::imageops::resize(&img, target as u32, target as u32, image::imageops::FilterType::Lanczos3);
                    let kx = target as f32 / orig_w as f32;
                    let ky = target as f32 / orig_h as f32;
                    hs = (
                        ((hs.0 as f32 * kx).round() as i32).clamp(0, target as i32 - 1) as u16,
                        ((hs.1 as f32 * ky).round() as i32).clamp(0, target as i32 - 1) as u16,
                    );
                    scaled
                };
                let hs = (hs.0.min(target as u16 - 1), hs.1.min(target as u16 - 1));
                return Ok((out, hs));
            }
            Err(err) => last_err = err,
        }
    }
    Err(if last_err.is_empty() { "В файле нет читаемых изображений курсора".into() } else { last_err })
}

fn average_color_hex(img: &image::RgbaImage) -> String {
    let mut r = 0u64;
    let mut g = 0u64;
    let mut b = 0u64;
    let mut n = 0u64;
    for p in img.pixels() {
        if p[3] > 128 { r += p[0] as u64; g += p[1] as u64; b += p[2] as u64; n += 1; }
    }
    if n == 0 { return "#94a3b8".into(); }
    format!("#{:02x}{:02x}{:02x}", (r / n) as u8, (g / n) as u8, (b / n) as u8)
}

const APP_ROLE_MAP: &[(&str, &str)] = &[
    ("arrow", "Arrow"), ("pointer", "Hand"), ("text", "IBeam"), ("crosshair", "Crosshair"),
    ("wait", "Wait"), ("progress", "AppStarting"), ("help", "Help"), ("not_allowed", "No"),
    ("move", "SizeAll"), ("ns", "SizeNS"), ("we", "SizeWE"), ("nwse", "SizeNWSE"), ("nesw", "SizeNESW"),
];

fn imported_asset_for_role(up: &UserPack, role: &str, size: usize) -> Option<serde_json::Value> {
    let fname = up.files.get(role)?;
    let path = imported_pack_dir(&up.id).join(fname);
    let data = std::fs::read(path).ok()?;
    let (img, hs) = decode_cur_best(&data, size).ok()?;
    let asset = image_asset(&img, hs);
    if asset.as_object().map(|o| o.is_empty()).unwrap_or(true) { None } else { Some(asset) }
}

fn imported_pack_assets(up: &UserPack, size: usize) -> serde_json::Value {
    let mut obj = serde_json::Map::new();
    for (key, role) in APP_ROLE_MAP {
        if let Some(asset) = imported_asset_for_role(up, role, size) {
            obj.insert((*key).to_string(), asset);
        }
    }
    serde_json::Value::Object(obj)
}

fn role_from_filename(name: &str) -> Option<&'static str> {
    let base = Path::new(name).file_stem()?.to_string_lossy().to_lowercase();
    let norm: String = base.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let role = match norm.as_str() {
        "arrow" | "normal" | "default" | "normalselect" | "pointer" | "pointerarrow" | "select" => "Arrow",
        "help" | "helpselect" | "whatsthis" => "Help",
        "working" | "appstarting" | "work" | "workinginbackground" => "AppStarting",
        "busy" | "wait" | "wait1" => "Wait",
        "cross" | "crosshair" | "precision" | "precisionselect" => "Crosshair",
        "text" | "ibeam" | "textselect" => "IBeam",
        "pen" | "nwpen" | "handwriting" => "NWPen",
        "unavail" | "unavailable" | "no" | "notallowed" => "No",
        "sizens" | "ns" | "vert" | "vertical" | "verticalresize" => "SizeNS",
        "sizewe" | "we" | "horz" | "horizontal" | "horizontalresize" => "SizeWE",
        "sizenwse" | "nwse" | "diag1" | "diagonal1" => "SizeNWSE",
        "sizenesw" | "nesw" | "diag2" | "diagonal2" => "SizeNESW",
        "sizeall" | "all" | "move" | "move4way" => "SizeAll",
        "uparrow" | "alternate" | "alternateselect" => "UpArrow",
        "hand" | "link" | "linkselect" | "pointinghand" => "Hand",
        "pin" | "location" | "locationselect" => "Pin",
        _ => {
            if base.contains("стрелк") || base.contains("указател") { "Arrow" }
            else if base.contains("ссылк") || base.contains("рук") { "Hand" }
            else if base.contains("текст") { "IBeam" }
            else if base.contains("занят") || base.contains("ожидан") { "Wait" }
            else { return None; }
        }
    };
    Some(role)
}

fn new_pack_id(prefix: &str, name: &str, existing: &[UserPack]) -> String {
    let slug: String = name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .take(16)
        .collect();
    let slug = if slug.is_empty() { "pack".to_string() } else { slug };
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut id = format!("{prefix}-{slug}-{:x}", millis & 0xffff_ffff);
    while existing.iter().any(|p| p.id == id) || builtin_packs().iter().any(|p| p.id == id) {
        id.push('x');
    }
    id
}

#[derive(Deserialize)]
pub struct CursorImportFile {
    pub name: String,
    pub data: String,
}

#[tauri::command]
pub fn cmd_cursor_pack_save_custom(name: String, accent: String, fill: String) -> Result<CursorPackInfo, String> {
    let name: String = name.trim().chars().take(48).collect();
    if name.is_empty() { return Err("Введите название набора".into()); }
    let accent = normalize_hex(&accent).ok_or("Некорректный цвет контура")?;
    let fill = normalize_hex(&fill).ok_or("Некорректный цвет заливки")?;
    let mut list = read_user_packs();
    let id = new_pack_id("custom", &name, &list);
    let description = format!("Свой набор · контур {accent}, заливка {fill}");
    let up = UserPack {
        id: id.clone(),
        name: name.clone(),
        description: description.clone(),
        accent: accent.clone(),
        fill: fill.clone(),
        kind: "custom".into(),
        files: BTreeMap::new(),
    };
    list.push(up);
    write_user_packs(&list)?;
    Ok(CursorPackInfo { id, name, description, accent, fill, custom: true, imported: false })
}

#[tauri::command]
pub fn cmd_cursor_pack_import(name: String, files: Vec<CursorImportFile>) -> Result<CursorPackInfo, String> {
    let name: String = {
        let n = name.trim();
        if n.is_empty() { "Импортированный набор".to_string() } else { n.chars().take(48).collect() }
    };
    let mut list = read_user_packs();
    let id = new_pack_id("imported", &name, &list);
    let dir = imported_pack_dir(&id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку набора: {e}"))?;
    let cleanup = || { let _ = std::fs::remove_dir_all(&dir); };
    let mut mapped: BTreeMap<String, String> = BTreeMap::new();
    let mut accent = String::from("#94a3b8");
    let mut total = 0usize;
    for f in &files {
        let p = Path::new(&f.name);
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext != "cur" && ext != "ani" { continue; }
        let Some(role) = role_from_filename(&f.name) else { continue };
        if mapped.contains_key(role) {
            cleanup();
            return Err(format!("Роль «{role}» встречается в наборе дважды (файл {}).", f.name));
        }
        let data_str = f.data.find(',').map(|i| &f.data[i + 1..]).unwrap_or(f.data.as_str());
        let bytes = match base64::engine::general_purpose::STANDARD.decode(data_str.trim()) {
            Ok(b) => b,
            Err(_) => { cleanup(); return Err(format!("Не удалось прочитать файл {}.", f.name)); }
        };
        if bytes.is_empty() || bytes.len() > 4 * 1024 * 1024 {
            cleanup();
            return Err(format!("Файл {} пустой или слишком большой (максимум 4 МБ).", f.name));
        }
        let decoded = match decode_cur_best(&bytes, 32) {
            Ok(d) => d,
            Err(e) => { cleanup(); return Err(format!("Файл {} не подходит: {e}", f.name)); }
        };
        if role == "Arrow" { accent = average_color_hex(&decoded.0); }
        let fname = format!("{}.{}", role.to_lowercase(), ext);
        if let Err(e) = std::fs::write(dir.join(&fname), &bytes) {
            cleanup();
            return Err(format!("Не удалось сохранить {}: {e}", f.name));
        }
        mapped.insert(role.to_string(), fname);
        total += 1;
    }
    if total == 0 {
        cleanup();
        return Err("Не выбрано ни одного файла .cur или .ani с распознанной ролью (arrow.cur, hand.cur, text.cur, busy.cur…).".into());
    }
    if !mapped.contains_key("Arrow") {
        cleanup();
        return Err("В наборе не найден файл для обычной стрелки (например, arrow.cur или normal.cur).".into());
    }
    let description = format!("Импортированный набор · {total} курсоров");
    let fill = "#111827".to_string();
    let up = UserPack {
        id: id.clone(),
        name: name.clone(),
        description: description.clone(),
        accent: accent.clone(),
        fill: fill.clone(),
        kind: "imported".into(),
        files: mapped,
    };
    list.push(up);
    if let Err(e) = write_user_packs(&list) {
        cleanup();
        return Err(e);
    }
    Ok(CursorPackInfo { id, name, description, accent, fill, custom: true, imported: true })
}

#[tauri::command]
pub fn cmd_cursor_packs_list() -> Vec<CursorPackInfo> { packs_data() }

#[tauri::command]
pub fn cmd_cursor_state_get() -> CursorState {
    let mut st = read_state();
    if st.scope == "system" {
        let (base, eff) = actual_system_sizes();
        st.size = clamp_system_size(base);
        st.effective_size = eff;
    } else {
        st.size = clamp_cursor_size(st.size);
        st.effective_size = st.size;
    }
    st
}

#[tauri::command]
pub fn cmd_cursor_set_size(size: u32, scope: Option<String>) -> Result<CursorState, String> {
    let mut st = read_state();
    if let Some(sc) = scope {
        st.scope = if sc == "app" { "app".into() } else { "system".into() };
    }
    if st.scope == "app" {
        st.size = clamp_cursor_size(size);
        st.effective_size = st.size;
        write_state(&st)?;
        return Ok(st);
    }
    let requested = clamp_system_size(size);
    if st.pack.is_empty() {
        // Без активного набора размер можно менять сразу для текущей схемы Windows.
        let _ = apply_system_size(requested);
        let (base, eff) = actual_system_sizes();
        st.size = clamp_system_size(base);
        st.effective_size = eff;
    } else {
        st.size = requested;
        st.effective_size = actual_system_sizes().1;
    }
    write_state(&st)?;
    Ok(st)
}

#[tauri::command]
pub fn cmd_cursor_pack_assets(pack_id: String, size: Option<u32>) -> serde_json::Value {
    let size = clamp_render_size(size.unwrap_or_else(|| read_state().effective_size));
    if packs_data().iter().any(|p| p.id == pack_id) {
        pack_assets(&pack_id, size as usize)
    } else {
        serde_json::json!({})
    }
}

#[tauri::command]
pub fn cmd_cursor_pack_apply(pack_id: String, scope: Option<String>, size: Option<u32>) -> Result<serde_json::Value, String> {
    let pack = packs_data().into_iter().find(|p| p.id == pack_id).ok_or("Набор курсоров не найден")?;
    let scope = if scope.as_deref() == Some("app") { "app" } else { "system" };
    let prev = read_state();
    let requested_raw = size.unwrap_or(prev.size);
    if scope == "app" {
        let sz = clamp_cursor_size(requested_raw);
        if prev.scope == "system" && !prev.pack.is_empty() { restore_registry_internal()?; }
        let assets = pack_assets(&pack.id, sz as usize);
        let st = CursorState { pack: pack.id.clone(), scope: "app".into(), size: sz, effective_size: sz };
        write_state(&st)?;
        return Ok(serde_json::json!({
            "state": st,
            "assets": assets,
            "message": format!("Набор «{}» ({} px) применён только в DeskPilot", pack.name, sz)
        }));
    }
    let requested = clamp_system_size(requested_raw);
    let imported = find_user_pack(&pack.id).filter(|p| p.kind == "imported");
    let predicted_eff = effective_size_for_base(requested);
    let dir = app_data_dir().join(&pack.id);
    let palette = palette_for(&pack.id);
    let mut paths: Vec<(&'static str, PathBuf)> = Vec::new();
    if let Some(up) = &imported {
        let idir = imported_pack_dir(&up.id);
        for (role, fname) in &up.files {
            if let Some((role_static, _)) = ROLES.iter().find(|(r, _)| *r == role.as_str()) {
                let path = idir.join(fname);
                if !path.exists() { return Err(format!("Не найден файл курсора {fname}")); }
                paths.push((*role_static, path));
            }
        }
        if paths.is_empty() { return Err("В импортированном наборе нет подходящих курсоров".into()); }
    } else {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (role, file) in ROLES {
            let (img, hs) = render_cursor(role, &palette, predicted_eff as usize);
            let p = dir.join(file);
            write_cur(&p, &img, hs)?;
            paths.push((*role, p));
        }
    }
    #[cfg(windows)]
    for (_, p) in &paths {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            if windows::Win32::UI::WindowsAndMessaging::LoadCursorFromFileW(windows::core::PCWSTR(wide.as_ptr())).is_err() {
                return Err(format!("Windows не смог загрузить курсор {}", p.display()));
            }
        }
    }
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = hkcu.open_subkey_with_flags("Control Panel\\Cursors", winreg::enums::KEY_READ | winreg::enums::KEY_WRITE)
        .map_err(|e| format!("Нет доступа к настройкам курсоров Windows: {e}"))?;
    backup_registry(&key);
    for (role, p) in &paths {
        key.set_value(*role, &p.to_string_lossy().to_string()).map_err(|e| format!("Не удалось записать курсор {role}: {e}"))?;
    }
    let _ = key.set_value("", &format!("DeskPilot — {}", pack.name));
    let (applied_base, predicted_after) = apply_system_size(requested);
    let mut final_eff = predicted_after;
    if imported.is_none() && final_eff != predicted_eff {
        for (role, file) in ROLES {
            let p = dir.join(file);
            let (img, hs) = render_cursor(role, &palette, final_eff as usize);
            write_cur(&p, &img, hs)?;
        }
        refresh_system_cursors(())?;
        let (_, eff2) = actual_system_sizes();
        final_eff = eff2;
    }
    let actual_base = if applied_base == requested { requested } else { applied_base };
    let effective = clamp_render_size(final_eff);
    let st = CursorState {
        pack: pack.id.clone(),
        scope: "system".into(),
        size: clamp_system_size(actual_base),
        effective_size: effective,
    };
    write_state(&st)?;
    let assets = pack_assets(&pack.id, effective as usize);
    let message = if actual_base != requested {
        format!("Windows не применил выбранный размер {} px — фактически используется {} px. Набор «{}» применён, предпросмотр синхронизирован.", requested, actual_base, pack.name)
    } else if effective != actual_base {
        format!("Набор «{}» применён ко всему компьютеру: {} px (Windows отображает {} px с учётом масштаба экрана).", pack.name, actual_base, effective)
    } else {
        format!("Набор «{}» ({} px) применён ко всему компьютеру", pack.name, effective)
    };
    Ok(serde_json::json!({ "state": st, "assets": assets, "message": message }))
}

#[tauri::command]
pub fn cmd_cursor_restore_system() -> Result<serde_json::Value, String> {
    restore_registry_internal()?;
    let mut st = read_state();
    if st.scope == "system" { st.pack.clear(); }
    if st.scope == "system" {
        let (base, eff) = actual_system_sizes();
        st.size = clamp_system_size(base);
        st.effective_size = eff;
    } else {
        st.size = clamp_cursor_size(st.size);
        st.effective_size = st.size;
    }
    write_state(&st)?;
    Ok(serde_json::json!({
        "state": st,
        "message": "Системные курсоры Windows восстановлены"
    }))
}

#[tauri::command]
pub fn cmd_cursor_reset_app() -> Result<serde_json::Value, String> {
    let prev = read_state();
    let sz = clamp_cursor_size(prev.size);
    let st = CursorState { pack: String::new(), scope: "app".into(), size: sz, effective_size: sz };
    write_state(&st)?;
    Ok(serde_json::json!({
        "state": st,
        "message": "Курсор приложения сброшен"
    }))
}

