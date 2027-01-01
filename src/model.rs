//! Data proyek: media, track, klip, waktu, kecepatan, dan keyframe.
pub use crate::figure::*;
use crate::style::kinds;
pub use crate::style::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Satuan waktu. 240.000 per detik: pas untuk 24/30/60 fps dan audio 48 kHz.
pub type Ticks = i64;
/// Pilihan gambar per detik.
pub const FPS: [u32; 5] = [24, 25, 30, 50, 60];
pub const TPS: i64 = 240_000;
pub const SAMPLE_RATE: i64 = 48_000;
pub const TICKS_PER_SAMPLE: i64 = TPS / SAMPLE_RATE;

pub fn secs(t: Ticks) -> f64 {
    t as f64 / TPS as f64
}
pub fn ticks(s: f64) -> Ticks {
    (s * TPS as f64).round() as Ticks
}

/// Bentuk kanvas, lebar banding tinggi; di file ditulis "16:9".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ratio {
    w: u32,
    h: u32,
}
#[allow(non_upper_case_globals)]
impl Ratio {
    pub const Wide: Ratio = Ratio { w: 16, h: 9 };
    pub const Tall: Ratio = Ratio { w: 9, h: 16 };
    pub const Square: Ratio = Ratio { w: 1, h: 1 };
    pub const Classic: Ratio = Ratio { w: 4, h: 3 };
    pub const Portrait: Ratio = Ratio { w: 3, h: 4 };
    pub const Feed: Ratio = Ratio { w: 4, h: 5 };
    pub const Cinema: Ratio = Ratio { w: 21, h: 9 };
    pub const Double: Ratio = Ratio { w: 2, h: 1 };
    pub const Scope: Ratio = Ratio { w: 47, h: 20 };
    pub const Flat: Ratio = Ratio { w: 37, h: 20 };
    /// Layar HP 5,8 inci.
    pub const Phone: Ratio = Ratio { w: 375, h: 812 };
    /// Urutan di daftar pilihan.
    pub const ALL: [Ratio; 11] = [Ratio::Tall, Ratio::Wide, Ratio::Square, Ratio::Classic, Ratio::Double, Ratio::Scope, Ratio::Flat, Ratio::Phone, Ratio::Portrait, Ratio::Feed, Ratio::Cinema];
    /// Rasio dari ukuran gambar; bentuk yang terlalu pipih dibatasi 4:1.
    pub fn of(w: u32, h: u32) -> Ratio {
        let (w, h) = (w.clamp(1, 1 << 20), h.clamp(1, 1 << 20));
        let (w, h) = (w.min(h * 4), h.min(w * 4));
        let (mut a, mut b) = (w, h);
        while b > 0 {
            (a, b) = (b, a % b);
        }
        // Yang ada di daftar memakai penulisan daftarnya: 21:9, bukan 7:3.
        Ratio::ALL.into_iter().find(|r| r.w as u64 * h as u64 == r.h as u64 * w as u64).unwrap_or(Ratio { w: w / a, h: h / a })
    }
    pub fn label(self) -> String {
        match self {
            Ratio::Scope => "2.35:1".into(),
            Ratio::Flat => "1.85:1".into(),
            Ratio::Phone => "5.8\"".into(),
            r => format!("{}:{}", r.w, r.h),
        }
    }
    /// Ukuran kanvas untuk sisi pendek tertentu (selalu genap).
    pub fn size(self, short: u32) -> (u32, u32) {
        let even = |v: u32| ((v + 1) & !1).max(2);
        let (long, k) = (even(short * 16 / 9), |a: u32, b: u32| (short as u64 * a as u64 / b as u64) as u32);
        let (w, h) = (self.w, self.h);
        if w >= h {
            // Lebih lebar dari 16:9: lebarnya tetap supaya 4K tidak melewati batas encoder.
            if w * 9 > h * 16 { (long, even((long as u64 * h as u64 / w as u64) as u32)) } else { (even(k(w, h)), even(short)) }
        } else {
            // Lebih jangkung dari 9:16: tingginya mengikuti gambar, sampai batas encoder.
            let (t, max) = (even(k(h, w)), long.max(4096));
            if t > max { (even((max as u64 * w as u64 / h as u64) as u32), even(max)) } else { (even(short), t) }
        }
    }
    pub fn aspect(self) -> f64 {
        self.w as f64 / self.h as f64
    }
}
impl From<Ratio> for String {
    fn from(r: Ratio) -> String {
        format!("{}:{}", r.w, r.h)
    }
}
impl TryFrom<String> for Ratio {
    type Error = String;
    fn try_from(s: String) -> Result<Ratio, String> {
        let n = |v: &str| v.trim().parse::<f64>().ok().filter(|v| (0.01..=100_000.0).contains(v));
        match s.split_once(':').and_then(|(a, b)| Some((n(a)?, n(b)?))) {
            // 2.35:1 dan sejenisnya boleh memakai pecahan.
            Some((a, b)) if a.fract() == 0.0 && b.fract() == 0.0 => Ok(Ratio::of(a as u32, b as u32)),
            Some((a, b)) => Ok(Ratio::of((a * 100.0).round() as u32, (b * 100.0).round() as u32)),
            None => Err(format!("Rasio {s:?} tidak dikenal. Tulis misalnya 9:16.")),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Media {
    pub id: u64,
    pub path: String,
    pub name: String,
    pub kind: MediaKind,
    pub duration: Ticks,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub fps: f64,
    #[serde(default)]
    pub has_audio: bool,
    #[serde(default)]
    pub hdr: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mtime: u64,
    /// Pembuat dan lisensinya, untuk suara dari pustaka daring.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub credit: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Video,
    Audio,
    Text,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Track {
    pub id: u64,
    pub kind: TrackKind,
    pub name: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub locked: bool,
    pub clips: Vec<Clip>,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct SpeedPoint {
    /// Posisi di dalam potongan sumber, 0..1.
    pub p: f64,
    pub v: f64,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    Constant(f64),
    Ramp(Vec<SpeedPoint>),
}
impl Default for Speed {
    fn default() -> Self {
        Speed::Constant(1.0)
    }
}
pub const MIN_SPEED: f64 = 0.1;
pub const MAX_SPEED: f64 = 100.0;
/// Batas tertinggi titik kurva kecepatan.
pub const MAX_CURVE: f64 = 10.0;

impl Speed {
    pub fn is_normal(&self) -> bool {
        matches!(self, Speed::Constant(v) if (*v - 1.0).abs() < 1e-9)
    }
    /// Rapikan titik: urut, dibatasi, ujung 0 dan 1 selalu ada.
    pub fn sanitized(&self) -> Speed {
        let top = if matches!(self, Speed::Constant(_)) { MAX_SPEED } else { MAX_CURVE };
        let c = |v: f64| if v.is_finite() { v.clamp(MIN_SPEED, top) } else { 1.0 };
        match self {
            Speed::Constant(v) => Speed::Constant(c(*v)),
            Speed::Ramp(pts) => {
                let mut v: Vec<SpeedPoint> = pts
                    .iter()
                    .filter(|p| p.p.is_finite())
                    .map(|p| SpeedPoint { p: p.p.clamp(0.0, 1.0), v: c(p.v) })
                    .collect();
                v.sort_by(|a, b| a.p.total_cmp(&b.p));
                v.dedup_by(|b, a| (a.p - b.p).abs() < 1e-6);
                if v.is_empty() {
                    return Speed::Constant(1.0);
                }
                if v[0].p > 0.0 {
                    v.insert(0, SpeedPoint { p: 0.0, v: v[0].v });
                }
                let l = v[v.len() - 1];
                if l.p < 1.0 {
                    v.push(SpeedPoint { p: 1.0, v: l.v });
                }
                Speed::Ramp(v)
            }
        }
    }
    /// Waktu yang dibutuhkan satu ruas dengan kecepatan linear dari v0 ke v1.
    fn seg_time(len: f64, v0: f64, v1: f64) -> f64 {
        if (v1 - v0).abs() < 1e-6 { len / v0 } else { len / (v1 - v0) * (v1 / v0).ln() }
    }
    pub fn value_at(&self, p: f64) -> f64 {
        match self {
            Speed::Constant(v) => *v,
            Speed::Ramp(pts) => {
                let p = p.clamp(0.0, 1.0);
                for w in pts.windows(2) {
                    if p <= w[1].p {
                        let k = (p - w[0].p) / (w[1].p - w[0].p).max(1e-9);
                        return w[0].v + (w[1].v - w[0].v) * k;
                    }
                }
                pts.last().map_or(1.0, |p| p.v)
            }
        }
    }
    /// Waktu timeline (tick) untuk mencapai offset sumber `s` dari panjang `len`.
    pub fn time_at(&self, s: f64, len: f64) -> f64 {
        match self {
            Speed::Constant(v) => {
                let v = if v.is_finite() && *v > 0.0 { *v } else { 1.0 };
                s / v
            }
            Speed::Ramp(pts) => {
                if len <= 0.0 {
                    return 0.0;
                }
                if pts.is_empty() {
                    return s;
                }
                if s < 0.0 {
                    let v0 = if pts[0].v.is_finite() && pts[0].v > 0.0 { pts[0].v } else { 1.0 };
                    return s / v0;
                }
                let mut t = 0.0;
                for w in pts.windows(2) {
                    let (a, b) = (w[0].p * len, w[1].p * len);
                    if s <= b {
                        let k = (s - a) / (b - a).max(1e-9);
                        return t + Self::seg_time(s - a, w[0].v.max(MIN_SPEED), (w[0].v + (w[1].v - w[0].v) * k).max(MIN_SPEED));
                    }
                    t += Self::seg_time(b - a, w[0].v.max(MIN_SPEED), w[1].v.max(MIN_SPEED));
                }
                let vl = pts[pts.len() - 1].v.max(MIN_SPEED);
                t + (s - len) / vl
            }
        }
    }
    /// Kebalikan dari `time_at`: offset sumber pada waktu timeline `t`.
    pub fn src_at(&self, t: f64, len: f64) -> f64 {
        match self {
            Speed::Constant(v) => {
                let v = if v.is_finite() && *v > 0.0 { *v } else { 1.0 };
                t * v
            }
            Speed::Ramp(pts) => {
                if len <= 0.0 {
                    return 0.0;
                }
                if pts.is_empty() {
                    return t;
                }
                if t < 0.0 {
                    return t * pts[0].v.max(MIN_SPEED);
                }
                let mut acc = 0.0;
                for w in pts.windows(2) {
                    let (a, l) = (w[0].p * len, (w[1].p - w[0].p) * len);
                    let (v0, v1) = (w[0].v.max(MIN_SPEED), w[1].v.max(MIN_SPEED));
                    let d = Self::seg_time(l, v0, v1);
                    if t <= acc + d {
                        let u = t - acc;
                        let k = (v1 - v0) / l.max(1e-9);
                        return a + if k.abs() < 1e-12 { v0 * u } else { v0 * ((k * u).exp() - 1.0) / k };
                    }
                    acc += d;
                }
                len + (t - acc) * pts[pts.len() - 1].v.max(MIN_SPEED)
            }
        }
    }
    /// Pecah kurva di posisi sumber `f` (0..1).
    pub fn split(&self, f: f64) -> (Speed, Speed) {
        match self {
            Speed::Constant(_) => (self.clone(), self.clone()),
            Speed::Ramp(pts) => {
                let v = self.value_at(f);
                let mut l: Vec<_> = pts.iter().filter(|p| p.p < f).map(|p| SpeedPoint { p: p.p / f, v: p.v }).collect();
                l.push(SpeedPoint { p: 1.0, v });
                let mut r = vec![SpeedPoint { p: 0.0, v }];
                r.extend(pts.iter().filter(|p| p.p > f).map(|p| SpeedPoint { p: (p.p - f) / (1.0 - f), v: p.v }));
                (Speed::Ramp(l).sanitized(), Speed::Ramp(r).sanitized())
            }
        }
    }
    pub fn label(&self) -> String {
        match self {
            Speed::Constant(v) => format!("{v:.2}x"),
            Speed::Ramp(_) => "Kurva".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Prop {
    X,
    Y,
    Scale,
    Rotation,
    Opacity,
    Volume,
    Exposure,
    Brightness,
    Contrast,
    Saturation,
    Temperature,
    Tint,
    Hue,
}
impl Prop {
    pub const ALL: [Prop; 13] = [Prop::X, Prop::Y, Prop::Scale, Prop::Rotation, Prop::Opacity, Prop::Volume, Prop::Exposure, Prop::Brightness, Prop::Contrast, Prop::Saturation, Prop::Temperature, Prop::Tint, Prop::Hue];
    /// Letak dan opasitas.
    pub const PLACE: [Prop; 5] = [Prop::X, Prop::Y, Prop::Scale, Prop::Rotation, Prop::Opacity];
    pub const COLOR: [Prop; 7] = [Prop::Exposure, Prop::Brightness, Prop::Contrast, Prop::Saturation, Prop::Temperature, Prop::Tint, Prop::Hue];
    pub fn label(self) -> &'static str {
        match self {
            Prop::X => "Posisi X",
            Prop::Y => "Posisi Y",
            Prop::Scale => "Skala",
            Prop::Rotation => "Rotasi",
            Prop::Opacity => "Opasitas",
            Prop::Volume => "Volume",
            Prop::Exposure => "Pencahayaan",
            Prop::Brightness => "Kecerahan",
            Prop::Contrast => "Kontras",
            Prop::Saturation => "Saturasi",
            Prop::Temperature => "Suhu",
            Prop::Tint => "Rona hijau-ungu",
            Prop::Hue => "Rona",
        }
    }
    /// Nilai terendah dan tertinggi.
    pub fn range(self) -> (f32, f32) {
        match self {
            Prop::X | Prop::Y => (-3.0, 3.0),
            Prop::Scale => (0.01, 10.0),
            Prop::Rotation => (-3600.0, 3600.0),
            Prop::Opacity => (0.0, 1.0),
            Prop::Volume => (0.0, 4.0),
            _ => (-1.0, 1.0),
        }
    }
}

kinds!(
    /// Cara nilai bergerak dari satu keyframe ke berikutnya.
    #[derive(Default)]
    Ease {
        Linear = "Lurus",
        #[default]
        Smooth = "Halus",
        Hold = "Tahan",
        In = "Pelan di awal",
        Out = "Pelan di akhir",
        Cubic = "Kubik",
        Bounce = "Memantul",
        Back = "Ancang-ancang",
        Elastic = "Karet",
    }
);
impl Ease {
    /// Kemajuan 0..1 menurut kurvanya.
    pub fn curve(self, k: f32) -> f32 {
        match self {
            Ease::Linear => k,
            Ease::Smooth => k * k * (3.0 - 2.0 * k),
            Ease::Hold => 0.0,
            Ease::In => k * k * k,
            Ease::Out => 1.0 - (1.0 - k).powi(3),
            Ease::Cubic if k < 0.5 => 4.0 * k * k * k,
            Ease::Cubic => 1.0 - (2.0 - 2.0 * k).powi(3) / 2.0,
            Ease::Bounce => {
                let q = |a: f32, b: f32| 7.5625 * (k - a) * (k - a) + b;
                match k * 2.75 {
                    x if x < 1.0 => q(0.0, 0.0),
                    x if x < 2.0 => q(1.5 / 2.75, 0.75),
                    x if x < 2.5 => q(2.25 / 2.75, 0.9375),
                    _ => q(2.625 / 2.75, 0.984375),
                }
            }
            Ease::Back => 1.0 + 2.70158 * (k - 1.0).powi(3) + 1.70158 * (k - 1.0).powi(2),
            Ease::Elastic if k <= 0.0 || k >= 1.0 => k,
            Ease::Elastic => 2f32.powf(-10.0 * k) * ((k * 10.0 - 0.75) * std::f32::consts::TAU / 3.0).sin() + 1.0,
        }
    }
    /// Pegangan kurva bebas yang geraknya paling mirip. Lurus, Halus, Pelan, dan Ancang-ancang sama persis.
    pub fn bezier(self) -> Bezier {
        const T: f32 = 1.0 / 3.0;
        Bezier(match self {
            Ease::Linear => [T, T, 1.0 - T, 1.0 - T],
            Ease::In => [T, 0.0, 1.0 - T, 0.0],
            Ease::Out => [T, 1.0, 1.0 - T, 1.0],
            Ease::Cubic => [0.65, 0.0, 0.35, 1.0],
            Ease::Back => [T, 4.70158 * T, 1.0 - T, 1.0],
            Ease::Smooth | Ease::Hold | Ease::Bounce | Ease::Elastic => [T, 0.0, 1.0 - T, 1.0],
        })
    }
}

/// Kurva gerak bebas dari (0,0) ke (1,1) dengan dua pegangan [x1, y1, x2, y2].
/// x adalah waktu dan selalu 0..1 supaya geraknya tidak pernah mundur; y boleh melewati tujuan.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Bezier(pub [f32; 4]);
impl Bezier {
    /// Batas pegangan tegak.
    pub const Y: (f32, f32) = (-1.0, 2.0);
    pub fn sanitized(self) -> Bezier {
        let f = |v: f32, a: f32, b: f32| if v.is_finite() { v.clamp(a, b) } else { 0.5 };
        let [x1, y1, x2, y2] = self.0;
        Bezier([f(x1, 0.0, 1.0), f(y1, Self::Y.0, Self::Y.1), f(x2, 0.0, 1.0), f(y2, Self::Y.0, Self::Y.1)])
    }
    /// Kemajuan pada waktu `k` (0..1).
    pub fn curve(self, k: f32) -> f32 {
        let [x1, y1, x2, y2] = self.sanitized().0.map(f64::from);
        if k <= 0.0 || k >= 1.0 {
            return k.clamp(0.0, 1.0);
        }
        let at = |a: f64, b: f64, s: f64| ((1.0 + 3.0 * (a - b)) * s + 3.0 * (b - 2.0 * a)) * s * s + 3.0 * a * s;
        // x(s) tidak pernah turun, jadi membelah dua selalu ketemu, dengan jumlah langkah yang tetap.
        let (k, mut lo, mut hi) = (k as f64, 0.0, 1.0);
        for _ in 0..30 {
            let s = (lo + hi) / 2.0;
            if at(x1, x2, s) < k { lo = s } else { hi = s }
        }
        at(y1, y2, (lo + hi) / 2.0) as f32
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Key {
    /// Tick sejak awal klip di timeline.
    pub t: Ticks,
    pub v: f32,
    #[serde(default)]
    pub ease: Ease,
    /// Kurva bebas menuju titik berikutnya; bila ada, menggantikan `ease`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bezier: Option<Bezier>,
}
impl Key {
    /// Kemajuan 0..1 menuju titik berikutnya.
    pub fn curve(&self, k: f32) -> f32 {
        self.bezier.map_or_else(|| self.ease.curve(k), |b| b.curve(k))
    }
}

pub fn eval_keys(keys: &[Key], t: Ticks) -> Option<f32> {
    let first = keys.first()?;
    if t <= first.t {
        return Some(first.v);
    }
    for w in keys.windows(2) {
        if t < w[1].t {
            let k = (t - w[0].t) as f32 / (w[1].t - w[0].t).max(1) as f32;
            return Some(w[0].v + (w[1].v - w[0].v) * w[0].curve(k));
        }
    }
    keys.last().map(|k| k.v)
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform {
    /// Titik tengah klip; 0,0 = tengah kanvas, 0.5 = tepi.
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
    pub opacity: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}
impl Default for Transform {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, scale: 1.0, rotation: 0.0, opacity: 1.0, flip_h: false, flip_v: false }
    }
}

/// Bagian yang dibuang dari tiap sisi, 0..0.9.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Crop {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}
impl Crop {
    pub fn sanitized(self) -> Crop {
        let c = |v: f32| if v.is_finite() { v.clamp(0.0, 0.95) } else { 0.0 };
        let mut r = Crop { left: c(self.left), top: c(self.top), right: c(self.right), bottom: c(self.bottom) };
        if r.left + r.right > 0.95 {
            r.right = 0.95 - r.left;
        }
        if r.top + r.bottom > 0.95 {
            r.bottom = 0.95 - r.top;
        }
        r
    }
}

/// Semua nilai -1..1 (butiran, pudar, dan HDR 0..1), 0 = tidak berubah.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorAdj {
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    pub tint: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub vignette: f32,
    pub sharpen: f32,
    pub brightness: f32,
    /// Angkat bagian gelap dan jinakkan bagian terang tanpa mengubah hitam dan putihnya.
    pub brilliance: f32,
    pub hue: f32,
    pub fade: f32,
    pub grain: f32,
    /// Keluarkan rincian di bagian yang terlalu gelap dan terlalu terang.
    pub hdr: f32,
}
impl ColorAdj {
    pub fn sanitized(self) -> ColorAdj {
        let k = |x: f32, lo: f32| if x.is_finite() { x.clamp(lo, 1.0) } else { 0.0 };
        ColorAdj {
            exposure: k(self.exposure, -1.0),
            contrast: k(self.contrast, -1.0),
            saturation: k(self.saturation, -1.0),
            temperature: k(self.temperature, -1.0),
            tint: k(self.tint, -1.0),
            highlights: k(self.highlights, -1.0),
            shadows: k(self.shadows, -1.0),
            vignette: k(self.vignette, -1.0),
            sharpen: k(self.sharpen, -1.0),
            brightness: k(self.brightness, -1.0),
            brilliance: k(self.brilliance, -1.0),
            hue: k(self.hue, -1.0),
            fade: k(self.fade, 0.0),
            grain: k(self.grain, 0.0),
            hdr: k(self.hdr, 0.0),
        }
    }
    pub fn get(&self, p: Prop) -> f32 {
        match p {
            Prop::Exposure => self.exposure,
            Prop::Brightness => self.brightness,
            Prop::Contrast => self.contrast,
            Prop::Saturation => self.saturation,
            Prop::Temperature => self.temperature,
            Prop::Tint => self.tint,
            Prop::Hue => self.hue,
            _ => 0.0,
        }
    }
    pub fn set(&mut self, p: Prop, v: f32) {
        match p {
            Prop::Exposure => self.exposure = v,
            Prop::Brightness => self.brightness = v,
            Prop::Contrast => self.contrast = v,
            Prop::Saturation => self.saturation = v,
            Prop::Temperature => self.temperature = v,
            Prop::Tint => self.tint = v,
            Prop::Hue => self.hue = v,
            _ => {}
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Lut {
    pub path: String,
    pub amount: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Chroma {
    pub color: [u8; 3],
    pub similarity: f32,
    pub smoothness: f32,
    pub spill: f32,
    /// Pertahankan bayangan objek di atas latar yang dihapus, 0..1.
    pub shadow: f32,
}
impl Default for Chroma {
    fn default() -> Self {
        Self { color: [0, 255, 0], similarity: 0.35, smoothness: 0.12, spill: 0.5, shadow: 0.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskShape {
    #[default]
    Ellipse,
    Rectangle,
    Linear,
    Mirror,
    Heart,
    Star,
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mask {
    pub shape: MaskShape,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: f32,
    pub feather: f32,
    pub invert: bool,
}
impl Default for Mask {
    fn default() -> Self {
        Self { shape: MaskShape::Ellipse, x: 0.0, y: 0.0, width: 0.6, height: 0.6, rotation: 0.0, feather: 0.05, invert: false }
    }
}

kinds!(
    TransitionKind {
        Dissolve = "Larut",
        FadeBlack = "Lewat hitam",
        FadeWhite = "Lewat putih",
        WipeLeft = "Usap ke kiri",
        WipeRight = "Usap ke kanan",
        WipeUp = "Usap ke atas",
        WipeDown = "Usap ke bawah",
        Diagonal = "Usap miring",
        Slide = "Geser masuk",
        SlideUp = "Geser naik",
        Push = "Dorong",
        PushUp = "Dorong naik",
        Whip = "Sapuan cepat",
        Zoom = "Zoom",
        ZoomBlur = "Zoom buram",
        Spin = "Putar",
        Circle = "Lingkaran",
        Star = "Bintang",
        Split = "Buka tengah",
        Clock = "Jarum jam",
        Blinds = "Tirai",
        Blur = "Lewat buram",
        Pixelate = "Lewat piksel",
        Glitch = "Lewat glitch",
        SlideRight = "Geser ke kanan",
        SlideDown = "Geser turun",
        PushRight = "Dorong ke kanan",
        PushDown = "Dorong turun",
        WhipRight = "Sapuan ke kanan",
        WhipUp = "Sapuan ke atas",
        WhipDown = "Sapuan ke bawah",
        ZoomOut = "Zoom mundur",
        ZoomSpin = "Zoom berputar",
        SpinBack = "Putar balik",
        Swing = "Ayun masuk",
        Drop = "Jatuh memantul",
        FlipH = "Balik kartu",
        FlipV = "Balik tegak",
        Cube = "Kubus",
        CubeUp = "Kubus naik",
        Stretch = "Tarik memanjang",
        StretchUp = "Tarik meninggi",
        Shake = "Lewat guncangan",
        SpinBlur = "Buram putar",
        MotionBlur = "Buram gerak",
        LightLeak = "Bocor cahaya",
        Flare = "Kilau lensa",
        Rays = "Sinar terang",
        Bloom = "Lewat cahaya",
        Strobe = "Kilat beruntun",
        Burn = "Terbakar",
        Neon = "Lewat neon",
        Invert = "Lewat negatif",
        RgbSplit = "Pisah warna",
        Static = "Semut TV",
        Blocks = "Blok rusak",
        Vhs = "Pita rusak",
        Hologram = "Hologram",
        Swirl = "Pusaran",
        Ripple = "Riak air",
        Shatter = "Kaca pecah",
        Wave = "Gelombang",
        Fisheye = "Mata ikan",
        Glass = "Kaca buram",
        Heat = "Hawa panas",
        GlassBlocks = "Balok kaca",
        Heart = "Hati",
        Diamond = "Ketupat",
        Triangle = "Segitiga",
        Box = "Kotak",
        Iris = "Lingkaran menutup",
        Cross = "Tanda tambah",
        Hexagons = "Sarang lebah",
        Dots = "Titik-titik",
        Checker = "Papan catur",
        Mosaic = "Kotak acak",
        Scatter = "Kotak menyebar",
        VBlinds = "Tirai tegak",
        Stripes = "Garis miring",
        SplitV = "Buka atas bawah",
        DiagonalBack = "Usap miring balik",
        Fan = "Kipas",
        Spiral = "Spiral",
        Zigzag = "Zigzag",
        WaveEdge = "Tepi ombak",
        Slices = "Irisan",
        Ink = "Tinta",
        Clouds = "Awan",
        Brush = "Sapuan kuas",
        Fog = "Lewat kabut",
        Confetti = "Tabur konfeti",
        Hearts = "Hujan hati",
        Petals = "Kelopak bunga",
        Bubbles = "Gelembung",
        PanZoom = "Kamera maju",
        PanTilt = "Kamera menunduk",
        Roll = "Kamera berguling",
        Bars = "Balok susul (MG)",
        BarsUp = "Balok naik (MG)",
        Curtain = "Layar panggung (MG)",
        Ring = "Cincin warna (MG)",
        Snowfall = "Lewat salju",
        Sparkles = "Lewat kelip",
        Film = "Film lama",
        Mirror = "Lewat cermin",
        Kaleido = "Kaleidoskop",
    }
);
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    pub duration: Ticks,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub text: String,
    pub font: String,
    /// Tinggi huruf sebagai bagian dari tinggi kanvas.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: [u8; 3],
    pub outline: f32,
    pub outline_color: [u8; 3],
    pub shadow: bool,
    pub background: bool,
    pub background_color: [u8; 3],
    pub background_opacity: f32,
    /// 0 = kiri, 1 = tengah, 2 = kanan
    pub align: u8,
    pub subtitle: bool,
    /// Jarak antarhuruf, bagian dari ukuran huruf.
    pub spacing: f32,
    /// Warna bawah huruf untuk gradasi.
    pub gradient: Option<[u8; 3]>,
    pub glow: Option<[u8; 3]>,
    /// Warna kata yang sedang diucapkan (subtitle berjalan).
    pub highlight: Option<[u8; 3]>,
    /// Cara kata itu ditonjolkan; berlaku bila `highlight` diisi.
    pub word: WordFx,
    /// Tampilkan dengan huruf besar semua.
    pub upper: bool,
    /// Balon bicara di belakang teks; warnanya warna latar.
    pub bubble: Option<Bubble>,
    /// Lirik lagu, bukan ucapan.
    pub lyric: bool,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self {
            text: "Teks".into(),
            font: "Segoe UI".into(),
            size: 0.08,
            bold: true,
            italic: false,
            color: [255, 255, 255],
            outline: 0.0,
            outline_color: [0, 0, 0],
            shadow: true,
            background: false,
            background_color: [0, 0, 0],
            background_opacity: 0.6,
            align: 1,
            subtitle: false,
            spacing: 0.0,
            gradient: None,
            glow: None,
            highlight: None,
            word: WordFx::Color,
            upper: false,
            bubble: None,
            lyric: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct TrackSample {
    /// Waktu di media sumber.
    pub t: Ticks,
    /// Posisi 0..1 di dalam gambar sumber.
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Tracker {
    pub id: u64,
    pub name: String,
    pub samples: Vec<TrackSample>,
}
impl Tracker {
    pub fn at(&self, t: Ticks) -> Option<TrackSample> {
        let i = self.samples.partition_point(|s| s.t <= t);
        if i == 0 {
            return self.samples.first().copied();
        }
        let a = self.samples[i - 1];
        let Some(b) = self.samples.get(i) else { return Some(a) };
        let k = (t - a.t) as f32 / (b.t - a.t).max(1) as f32;
        Some(TrackSample { t, x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k, scale: a.scale + (b.scale - a.scale) * k })
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Follow {
    pub clip: u64,
    pub tracker: u64,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    Media(u64),
    Text(TextStyle),
    /// Lapisan penyesuaian: warna dan efeknya mengenai semua yang ada di bawahnya.
    Adjust,
    /// Klip gabungan: beberapa track di dalam satu klip, waktunya mulai dari 0.
    Group(Vec<Track>),
}

fn one() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: u64,
    pub start: Ticks,
    pub content: Content,
    pub src_in: Ticks,
    pub src_out: Ticks,
    #[serde(default)]
    pub speed: Speed,
    #[serde(default = "yes")]
    pub keep_pitch: bool,
    #[serde(default = "one")]
    pub volume: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub fade_in: Ticks,
    #[serde(default)]
    pub fade_out: Ticks,
    #[serde(default)]
    pub video_fade_in: Ticks,
    #[serde(default)]
    pub video_fade_out: Ticks,
    #[serde(default)]
    pub denoise_audio: bool,
    #[serde(default)]
    pub denoise_video: f32,
    #[serde(default)]
    pub transform: Transform,
    #[serde(default)]
    pub crop: Crop,
    #[serde(default)]
    pub color: ColorAdj,
    #[serde(default)]
    pub lut: Option<Lut>,
    #[serde(default)]
    pub chroma: Option<Chroma>,
    #[serde(default)]
    pub mask: Option<Mask>,
    /// 0 = mati, sampai 1 = paling halus.
    #[serde(default)]
    pub stabilize: f32,
    #[serde(default)]
    pub remove_bg: bool,
    #[serde(default)]
    pub keys: BTreeMap<Prop, Vec<Key>>,
    #[serde(default)]
    pub transition: Option<Transition>,
    #[serde(default)]
    pub trackers: Vec<Tracker>,
    #[serde(default)]
    pub follow: Option<Follow>,
    #[serde(default)]
    pub fx: Vec<Fx>,
    #[serde(default)]
    pub blend: Blend,
    #[serde(default)]
    pub anim_in: Option<Anim>,
    #[serde(default)]
    pub anim_out: Option<Anim>,
    #[serde(default)]
    pub anim_loop: Option<Anim>,
    #[serde(default)]
    pub filter: Option<Filter>,
    /// Dirapikan saat dibaca, jadi file dari mana pun (beranda, impor, cloud, cadangan) aman digambar.
    #[serde(default, deserialize_with = "crate::style::grade_rapi")]
    pub grade: Option<Grade>,
    /// Penghalus kulit, 0..1.
    #[serde(default)]
    pub skin: f32,
    /// Buramkan latar di belakang orang, 0..1.
    #[serde(default)]
    pub bg_blur: f32,
    #[serde(default)]
    pub cutout: Option<Outline>,
    #[serde(default)]
    pub sound: Sound,
    /// Cerahkan dan warnai kulit, -1..1.
    #[serde(default)]
    pub skin_bright: f32,
    #[serde(default)]
    pub skin_tone: f32,
    #[serde(default)]
    pub figure: Figure,
    #[serde(default)]
    pub relight: Option<Relight>,
    /// Buram gerak seperti kamera sungguhan, 0..1.
    #[serde(default)]
    pub motion_blur: f32,
}

impl Clip {
    pub fn new(id: u64, content: Content, start: Ticks, src_in: Ticks, src_out: Ticks) -> Self {
        Clip {
            id,
            start,
            content,
            src_in,
            src_out,
            speed: Speed::default(),
            keep_pitch: true,
            volume: 1.0,
            muted: false,
            fade_in: 0,
            fade_out: 0,
            video_fade_in: 0,
            video_fade_out: 0,
            denoise_audio: false,
            denoise_video: 0.0,
            transform: Transform::default(),
            crop: Crop::default(),
            color: ColorAdj::default(),
            lut: None,
            chroma: None,
            mask: None,
            stabilize: 0.0,
            remove_bg: false,
            keys: BTreeMap::new(),
            transition: None,
            trackers: vec![],
            follow: None,
            fx: vec![],
            blend: Blend::Normal,
            anim_in: None,
            anim_out: None,
            anim_loop: None,
            filter: None,
            grade: None,
            skin: 0.0,
            bg_blur: 0.0,
            cutout: None,
            sound: Sound::default(),
            skin_bright: 0.0,
            skin_tone: 0.0,
            figure: Figure::default(),
            relight: None,
            motion_blur: 0.0,
        }
    }
    pub fn src_len(&self) -> f64 {
        (self.src_out - self.src_in) as f64
    }
    pub fn duration(&self) -> Ticks {
        (self.speed.time_at(self.src_len(), self.src_len()).round() as Ticks).max(1)
    }
    pub fn end(&self) -> Ticks {
        self.start + self.duration()
    }
    /// Waktu sumber untuk waktu timeline (boleh di luar klip, dipakai transisi).
    pub fn source_time(&self, t: Ticks) -> Ticks {
        self.src_in + self.speed.src_at((t - self.start) as f64, self.src_len()).round() as Ticks
    }
    /// Kebalikan `source_time`.
    pub fn timeline_time(&self, src: Ticks) -> Ticks {
        self.start + self.speed.time_at((src - self.src_in) as f64, self.src_len()).round() as Ticks
    }
    pub fn media_id(&self) -> Option<u64> {
        match self.content {
            Content::Media(m) => Some(m),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&TextStyle> {
        match &self.content {
            Content::Text(t) => Some(t),
            _ => None,
        }
    }
    /// Perlu memisahkan orang dari latarnya.
    pub fn needs_matte(&self) -> bool {
        self.remove_bg || self.bg_blur > 0.0 || self.figure.needs_matte() || self.fx.iter().any(|f| f.kind.body())
    }
    pub fn base(&self, p: Prop) -> f32 {
        match p {
            Prop::X => self.transform.x,
            Prop::Y => self.transform.y,
            Prop::Scale => self.transform.scale,
            Prop::Rotation => self.transform.rotation,
            Prop::Opacity => self.transform.opacity,
            Prop::Volume => self.volume,
            _ => self.color.get(p),
        }
    }
    pub fn set_base(&mut self, p: Prop, v: f32) {
        match p {
            Prop::X => self.transform.x = v,
            Prop::Y => self.transform.y = v,
            Prop::Scale => self.transform.scale = v,
            Prop::Rotation => self.transform.rotation = v,
            Prop::Opacity => self.transform.opacity = v,
            Prop::Volume => self.volume = v,
            _ => self.color.set(p, v),
        }
    }
    /// Waktu timeline semua keyframe di dalam klip, berurutan tanpa kembar.
    pub fn key_times(&self) -> Vec<Ticks> {
        let mut v: Vec<Ticks> = self.keys.values().flatten().map(|k| self.start + k.t).filter(|t| (self.start..=self.end()).contains(t)).collect();
        v.sort();
        v.dedup();
        v
    }
    /// Nilai properti pada waktu timeline `t`, dengan keyframe bila ada.
    pub fn value(&self, p: Prop, t: Ticks) -> f32 {
        self.keys.get(&p).and_then(|k| {
            let v = eval_keys(k, t - self.start)?;
            // Kurva bebas bisa melewati tujuannya, tetapi nilainya tetap yang masuk akal.
            Some(if k.iter().any(|k| k.bezier.is_some()) { v.clamp(p.range().0, p.range().1) } else { v })
        }).unwrap_or_else(|| self.base(p))
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub ratio: Ratio,
    /// Rasionya selalu mengikuti klip pertama.
    #[serde(default)]
    pub follow: bool,
    pub fps: u32,
    pub background: [u8; 3],
    /// Isi tepi kanvas dengan klip utama yang diburamkan, 0 = mati.
    #[serde(default)]
    pub background_blur: f32,
    /// Outro logo CanCut di akhir video. Kosong = mati, dan itulah bawaannya.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro: Option<crate::outro::Outro>,
    /// Penanda di timeline (mis. ketukan musik).
    #[serde(default)]
    pub markers: Vec<Ticks>,
    pub media: Vec<Media>,
    /// Urutan dari belakang ke depan.
    pub tracks: Vec<Track>,
    pub next_id: u64,
}

impl Project {
    pub fn new(id: &str, name: &str) -> Self {
        let mut p = Project {
            version: 1,
            id: id.into(),
            name: name.into(),
            ratio: Ratio::Wide,
            follow: false,
            fps: 30,
            background: [0, 0, 0],
            background_blur: 0.0,
            outro: None,
            markers: vec![],
            media: vec![],
            tracks: vec![],
            next_id: 1,
        };
        p.add_track(TrackKind::Video);
        p.add_track(TrackKind::Audio);
        p
    }
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }
    /// Tambah track; teks selalu di depan video, audio di belakang.
    pub fn add_track(&mut self, kind: TrackKind) -> u64 {
        let id = self.new_id();
        let n = self.tracks.iter().filter(|t| t.kind == kind).count() + 1;
        let label = match kind {
            TrackKind::Video => "Video",
            TrackKind::Audio => "Audio",
            TrackKind::Text => "Teks",
        };
        let track = Track { id, kind, name: format!("{label} {n}"), muted: false, hidden: false, locked: false, clips: vec![] };
        let at = match kind {
            TrackKind::Audio => 0,
            TrackKind::Text => self.tracks.len(),
            TrackKind::Video => self.tracks.iter().rposition(|t| t.kind != TrackKind::Text).map_or(0, |i| i + 1),
        };
        self.tracks.insert(at, track);
        id
    }
    pub fn duration(&self) -> Ticks {
        self.tracks.iter().flat_map(|t| &t.clips).map(|c| c.end()).max().unwrap_or(0)
    }
    pub fn frame_ticks(&self) -> Ticks {
        TPS / self.fps.max(1) as i64
    }
    pub fn media(&self, id: u64) -> Option<&Media> {
        self.media.iter().find(|m| m.id == id)
    }
    pub fn track(&self, id: u64) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }
    pub fn track_mut(&mut self, id: u64) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }
    pub fn find(&self, id: u64) -> Option<(&Track, &Clip)> {
        self.tracks.iter().find_map(|t| t.clips.iter().find(|c| c.id == id).map(|c| (t, c)))
    }
    pub fn clip(&self, id: u64) -> Option<&Clip> {
        self.find(id).map(|x| x.1)
    }
    pub fn clip_mut(&mut self, id: u64) -> Option<&mut Clip> {
        self.tracks.iter_mut().find_map(|t| t.clips.iter_mut().find(|c| c.id == id))
    }
    pub fn clips(&self) -> impl Iterator<Item = &Clip> {
        self.tracks.iter().flat_map(|t| &t.clips)
    }
    /// Ukuran gambar klip pertama di track utama.
    pub fn main_size(&self) -> Option<(u32, u32)> {
        let first = self.tracks.iter().filter(|t| t.kind == TrackKind::Video).find_map(|t| t.clips.iter().filter(|c| c.content != Content::Adjust).min_by_key(|c| c.start))?;
        let v = first.media_id().and_then(|m| self.media(m)).filter(|m| m.width > 0 && m.height > 0);
        v.map(|m| (m.width, m.height))
    }
    /// Semua klip, termasuk isi klip gabungan.
    pub fn all_clips(&self) -> Vec<&Clip> {
        fn walk<'a>(t: &'a [Track], out: &mut Vec<&'a Clip>) {
            for c in t.iter().flat_map(|t| &t.clips) {
                out.push(c);
                if let Content::Group(t) = &c.content {
                    walk(t, out);
                }
            }
        }
        let mut v = vec![];
        walk(&self.tracks, &mut v);
        v
    }
    /// Semua titik yang bisa dijadikan snap.
    pub fn snap_points(&self, skip: &[u64]) -> Vec<Ticks> {
        let mut v = vec![0];
        for c in self.clips().filter(|c| !skip.contains(&c.id)) {
            v.push(c.start);
            v.push(c.end());
        }
        v.extend(&self.markers);
        v.sort();
        v.dedup();
        v
    }
}
