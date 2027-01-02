//! Daftar perintah editor. Antarmuka dan Agent AI memakai perintah yang sama,
//! dan semuanya lewat satu pintu (`Editor::apply`) sehingga selalu bisa di-undo.
use crate::model::*;
use crate::simpul;
use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

pub const MIN_CLIP: Ticks = TPS / 60;

/// Analisis yang dibutuhkan sebagian perintah.
pub trait Services {
    /// Rentang hening di media (tick sumber).
    fn silences(&self, media: &Media, threshold_db: f32, min_len: Ticks) -> Result<Vec<(Ticks, Ticks)>>;
    /// Transkrip lokal: (mulai, selesai, teks) dalam tick sumber.
    fn transcript(&self, media: &Media) -> Result<Vec<(Ticks, Ticks, String)>>;
    /// Waktu ketukan musik (tick sumber).
    fn beats(&self, _: &Media) -> Result<Vec<Ticks>> {
        bail!("Analisis musik belum siap")
    }
    /// Awal tiap adegan baru (tick sumber).
    fn scenes(&self, _: &Media) -> Result<Vec<Ticks>> {
        bail!("Analisis adegan belum siap")
    }
    /// Koreksi warna otomatis dari gambar pada waktu sumber.
    fn auto_color(&self, _: &Media, _: Ticks) -> Result<ColorAdj> {
        bail!("Gambar klip belum siap")
    }
    /// Kurva warna supaya media pertama mirip media kedua.
    fn match_color(&self, _: (&Media, Ticks), _: (&Media, Ticks)) -> Result<[Vec<[f32; 2]>; 4]> {
        bail!("Gambar klip belum siap")
    }
    /// Selisih waktu rekaman kedua terhadap yang pertama, dicocokkan lewat suaranya.
    fn audio_offset(&self, _: &Media, _: &Media) -> Result<Ticks> {
        bail!("Audio belum siap")
    }
}
pub struct NoServices;
impl Services for NoServices {
    fn silences(&self, _: &Media, _: f32, _: Ticks) -> Result<Vec<(Ticks, Ticks)>> {
        bail!("Analisis audio belum siap")
    }
    fn transcript(&self, _: &Media) -> Result<Vec<(Ticks, Ticks, String)>> {
        bail!("Transkrip belum tersedia")
    }
}

/// `null` di JSON berarti "matikan", tidak ada berarti "jangan ubah".
fn some<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_in: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_fade_in: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_fade_out: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_ramp: Option<Vec<SpeedPoint>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_pitch: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub denoise_audio: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub denoise_video: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flip_h: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flip_v: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorAdj>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub lut: Option<Option<Lut>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub chroma: Option<Option<Chroma>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub mask: Option<Option<Mask>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stabilize: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remove_bg: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub follow: Option<Option<Follow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx: Option<Vec<Fx>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<Blend>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub anim_in: Option<Option<Anim>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub anim_out: Option<Option<Anim>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub anim_loop: Option<Option<Anim>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub filter: Option<Option<Filter>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub grade: Option<Option<Grade>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg_blur: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub cutout: Option<Option<Outline>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin_bright: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin_tone: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figure: Option<Box<Figure>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub relight: Option<Option<Relight>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion_blur: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline_color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub gradient: Option<Option<[u8; 3]>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub glow: Option<Option<[u8; 3]>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub highlight: Option<Option<[u8; 3]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<WordFx>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upper: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some")]
    pub bubble: Option<Option<Bubble>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lyric: Option<bool>,
}
impl TextPatch {
    /// Semua gaya dari satu teks, tanpa isinya.
    pub fn style_of(s: &TextStyle) -> TextPatch {
        TextPatch {
            text: None,
            font: Some(s.font.clone()),
            size: Some(s.size),
            bold: Some(s.bold),
            italic: Some(s.italic),
            color: Some(s.color),
            outline: Some(s.outline),
            outline_color: Some(s.outline_color),
            shadow: Some(s.shadow),
            background: Some(s.background),
            background_color: Some(s.background_color),
            background_opacity: Some(s.background_opacity),
            align: Some(s.align),
            spacing: Some(s.spacing),
            gradient: Some(s.gradient),
            glow: Some(s.glow),
            highlight: Some(s.highlight),
            word: Some(s.word),
            upper: Some(s.upper),
            bubble: Some(s.bubble),
            lyric: Some(s.lyric),
        }
    }
    pub(crate) fn apply(&self, s: &mut TextStyle) {
        macro_rules! set { ($($f:ident),*) => { $( if let Some(v) = &self.$f { s.$f = v.clone(); } )* } }
        set!(text, font, size, bold, italic, color, outline, outline_color, shadow, background, background_color, background_opacity, align, spacing, gradient, glow, highlight, word, upper, bubble, lyric);
        s.spacing = if s.spacing.is_finite() { s.spacing.clamp(-0.1, 1.0) } else { 0.0 };
        s.size = if s.size.is_finite() { s.size.clamp(0.01, 0.5) } else { 0.08 };
        s.outline = if s.outline.is_finite() { s.outline.clamp(0.0, 0.3) } else { 0.0 };
        s.background_opacity = s.background_opacity.clamp(0.0, 1.0);
        s.align = s.align.min(2);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Start,
    End,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubtitleItem {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

fn d_one() -> f32 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyledSubtitle {
    pub start: f64,
    pub end: f64,
    pub style: TextStyle,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "d_one")]
    pub opacity: f32,
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    #[serde(default)]
    pub layer: i32,
}

fn d_thr() -> f32 {
    -38.0
}
fn d_min() -> f64 {
    0.6
}
fn d_pad() -> f64 {
    0.12
}
fn d_beat() -> f64 {
    0.4
}
fn d_gap() -> f32 {
    0.006
}
fn d_duck() -> f32 {
    0.25
}
fn d_text() -> f64 {
    3.0
}

/// Bagian koreksi warna yang diubah.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ColorSet {
    /// Terang, merah, hijau, biru.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lift: Option<[f32; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<[f32; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<[f32; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contrast: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saturation: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lum_mix: Option<f32>,
    /// Gabungan, merah, hijau, biru.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curves: Option<[Vec<[f32; 2]>; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub curve_mix: Option<[f32; 4]>,
    /// Berlaku untuk merah, hijau, dan biru sekaligus.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soft_clip: Option<SoftClip>,
}
impl ColorSet {
    fn apply(&self, g: &mut Grade) -> Result<()> {
        let u = &mut g.primaries;
        for (v, d, a, b, n) in [(&self.lift, &mut u.lift, -1.0, 1.0, "Lift"), (&self.gamma, &mut u.gamma, -1.0, 1.0, "Gamma"), (&self.gain, &mut u.gain, 0.0, 4.0, "Gain")] {
            if let Some(v) = v {
                for k in 0..4 {
                    d[k] = num(v[k], a, b, n)?;
                }
            }
        }
        if let Some(v) = &self.offset {
            for k in 0..3 {
                u.offset[k] = num(v[k], -1.0, 1.0, "Offset")?;
            }
        }
        for (v, d, a, b, n) in [(self.contrast, &mut u.contrast, 0.0, 2.0, "Kontras"), (self.pivot, &mut u.pivot, 0.0, 1.0, "Pivot"), (self.saturation, &mut u.saturation, 0.0, 2.0, "Saturasi"), (self.hue, &mut u.hue, -1.0, 1.0, "Rona"), (self.lum_mix, &mut u.lum_mix, 0.0, 1.0, "Campuran terang")] {
            if let Some(v) = v {
                *d = num(v, a, b, n)?;
            }
        }
        if let Some(v) = &self.curves {
            for p in v.iter().flatten().flatten() {
                num(*p, 0.0, 1.0, "Titik kurva")?;
            }
            g.curves = v.clone();
        }
        if let Some(v) = &self.curve_mix {
            for k in 0..4 {
                g.curve_mix[k] = num(v[k], 0.0, 1.0, "Kekuatan kurva")?;
            }
        }
        if let Some(s) = &self.soft_clip {
            num(s.low, 0.0, 0.45, "Soft Clip low")?;
            num(s.high, 0.55, 1.0, "Soft Clip high")?;
            num(s.low_soft, 0.0, 1.0, "Soft Clip low_soft")?;
            num(s.high_soft, 0.0, 1.0, "Soft Clip high_soft")?;
            g.soft_clip = [*s; 3];
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeAction {
    AddSerial,
    AddParallel,
    Delete,
    On,
    Off,
    Rename,
    Clear,
    Connect,
    Disconnect,
}

/// Semua waktu dalam detik.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    AddMedia { media: Media },
    RemoveMedia { media: u64 },
    RelinkMedia { media: u64, info: Media },
    AddClip { media: u64, #[serde(default)] track: Option<u64>, #[serde(default)] start: Option<f64>, #[serde(default, rename = "in")] src_in: Option<f64>, #[serde(default, rename = "out")] src_out: Option<f64> },
    AddText { text: String, #[serde(default)] start: f64, #[serde(default = "d_text")] duration: f64, #[serde(default)] track: Option<u64>, #[serde(default)] style: TextPatch, #[serde(default)] x: f32, #[serde(default)] y: f32 },
    AddSubtitles { items: Vec<SubtitleItem>, #[serde(default)] style: TextPatch },
    AddStyledSubtitles { items: Vec<StyledSubtitle> },
    AutoSubtitle { #[serde(default)] clips: Vec<u64>, #[serde(default)] style: TextPatch },
    DeleteClips { clips: Vec<u64>, #[serde(default)] ripple: bool },
    MoveClip { clip: u64, start: f64, #[serde(default)] track: Option<u64> },
    MoveClips { clips: Vec<u64>, delta: f64 },
    TrimClip { clip: u64, edge: Edge, to: f64, #[serde(default)] ripple: bool },
    SplitClip { #[serde(default)] clip: Option<u64>, at: f64 },
    DuplicateClip { clip: u64 },
    ArrangeClips { clips: Vec<u64>, #[serde(default)] start: f64 },
    CloseGaps { track: u64 },
    /// Sambung klip terpilih tanpa celah; potongan yang berasal dari rekaman yang sama disatukan lagi.
    MergeClips { clips: Vec<u64> },
    /// Tampilkan beberapa klip sekaligus dalam satu layar.
    SplitScreen { clips: Vec<u64>, layout: Layout, #[serde(default = "d_gap")] gap: f32 },
    /// Jadikan beberapa klip satu klip gabungan.
    GroupClips { clips: Vec<u64> },
    /// Urai klip gabungan kembali ke timeline.
    Ungroup { clip: u64 },
    RemoveSilence { clip: u64, #[serde(default = "d_thr")] threshold_db: f32, #[serde(default = "d_min")] min_silence: f64, #[serde(default = "d_pad")] padding: f64 },
    SetClip { clip: u64, set: ClipPatch },
    SetText { clip: u64, set: TextPatch },
    SetTransition { clip: u64, #[serde(default)] kind: Option<TransitionKind>, #[serde(default)] duration: Option<f64> },
    SetKeyframe { clip: u64, prop: Prop, at: f64, value: f32, #[serde(default)] ease: Ease, #[serde(default, skip_serializing_if = "Option::is_none")] bezier: Option<Bezier> },
    RemoveKeyframe { clip: u64, prop: Prop, #[serde(default)] at: Option<f64> },
    AddTracker { clip: u64, name: String, samples: Vec<TrackSample> },
    RemoveTracker { clip: u64, tracker: u64 },
    DetachAudio { clip: u64 },
    AddTrack { kind: TrackKind },
    DeleteTrack { track: u64 },
    SetTrack { track: u64, #[serde(default)] name: Option<String>, #[serde(default)] muted: Option<bool>, #[serde(default)] hidden: Option<bool>, #[serde(default)] locked: Option<bool> },
    SetCanvas { #[serde(default)] ratio: Option<Ratio>, #[serde(default)] follow: Option<bool>, #[serde(default)] fps: Option<u32>, #[serde(default)] background: Option<[u8; 3]>, #[serde(default)] background_blur: Option<f32> },
    /// Lapisan penyesuaian di atas semua klip pada rentang waktu itu.
    /// Nyalakan atau matikan outro logo. Hanya untuk pengguna: sengaja tidak ada di `AGENT_COMMANDS`.
    SetOutro { outro: Option<crate::outro::Outro> },
    AddAdjustment { #[serde(default)] start: f64, #[serde(default = "d_text")] duration: f64, #[serde(default)] set: Box<ClipPatch> },
    /// Ganti semua keyframe satu properti: (detik timeline, nilai).
    SetKeys { clip: u64, prop: Prop, keys: Vec<(f64, f32)>, #[serde(default)] ease: Ease },
    SetMarkers { at: Vec<f64> },
    /// Penanda dari ketukan musik sebuah klip.
    AddBeats { clip: u64 },
    /// Pendekkan klip di satu track supaya pergantiannya jatuh di penanda.
    CutToBeat { track: u64, #[serde(default = "d_beat")] min: f64 },
    /// Kecilkan musik saat ada ucapan di klip lain.
    Duck { clip: u64, #[serde(default = "d_duck")] level: f32 },
    /// Roda, kurva, dan Soft Clip satu node. Yang tidak disebut tidak berubah.
    SetColorGrade { clip: u64, #[serde(default)] node: Option<u32>, set: Box<ColorSet> },
    EditNode { clip: u64, action: NodeAction, #[serde(default)] node: Option<u32>, #[serde(default)] to: Option<u32>, #[serde(default)] name: Option<String> },
    AutoColor { clip: u64 },
    MatchColor { clip: u64, reference: u64 },
    SplitScenes { clip: u64 },
    /// Buang rentang waktu sumber (detik) dari klip lalu rapatkan.
    CutRanges { clip: u64, ranges: Vec<(f64, f64)> },
    /// Geser `clip` supaya suaranya pas dengan `reference`.
    SyncAudio { clip: u64, reference: u64 },
    /// Pakai media olahan untuk rentang sumber klip ini.
    ReplaceSource { clip: u64, media: Media, #[serde(default)] reversed: bool },
    /// Sisipkan gambar diam pada waktu timeline `at`.
    Freeze { clip: u64, media: Media, at: f64, duration: f64 },
    Rename { name: String },
    #[serde(skip_deserializing)]
    Batch { label: String, commands: Vec<Command>, atomic: bool },
}

/// Perintah yang boleh dipakai agent: nama, kegunaan, contoh.
pub const AGENT_COMMANDS: &[(&str, &str, &str)] = &[
    ("set_canvas", "Atur rasio (16:9, 9:16, 1:1, 4:3, 3:4, 4:5, 2:1, 1.85:1, 2.35:1, 21:9, atau ukuran lain seperti 1080:1350) atau follow:true untuk mengikuti klip pertama, fps (24/25/30/50/60), warna latar, dan background_blur 0..1 (isi tepi kosong dengan gambar buram).", r#"{"cmd":"set_canvas","ratio":"9:16","fps":30,"background_blur":0.6}"#),
    ("add_clip", "Taruh media di timeline. in/out = potongan sumber (detik). Tanpa start: disambung di akhir track utama; musik/audio mulai dari 0.", r#"{"cmd":"add_clip","media":3,"start":0,"in":1.5,"out":6}"#),
    ("move_clip", "Pindahkan klip ke waktu lain.", r#"{"cmd":"move_clip","clip":7,"start":4.2}"#),
    ("trim_clip", "Geser tepi klip (edge start/end) ke waktu timeline `to`. ripple menutup celah.", r#"{"cmd":"trim_clip","clip":7,"edge":"end","to":8.0,"ripple":true}"#),
    ("split_clip", "Potong klip pada waktu timeline `at`.", r#"{"cmd":"split_clip","clip":7,"at":3.0}"#),
    ("delete_clips", "Hapus klip; ripple menutup celahnya.", r#"{"cmd":"delete_clips","clips":[7],"ripple":true}"#),
    ("arrange_clips", "Susun klip video berurutan tanpa celah mulai dari `start`.", r#"{"cmd":"arrange_clips","clips":[9,7,8],"start":0}"#),
    ("merge_clips", "Sambung klip-klip di satu track tanpa celah; potongan dari rekaman yang sama disatukan lagi.", r#"{"cmd":"merge_clips","clips":[7,8]}"#),
    ("split_screen", "Tampilkan beberapa klip video sekaligus dalam satu layar. layout: two_h, two_v, three_h, three_v, one_two, two_one, four, six, nine, corner.", r#"{"cmd":"split_screen","clips":[7,8],"layout":"two_h"}"#),
    ("group_clips", "Jadikan beberapa klip satu klip gabungan.", r#"{"cmd":"group_clips","clips":[7,8]}"#),
    ("close_gaps", "Rapatkan semua celah di satu track.", r#"{"cmd":"close_gaps","track":1}"#),
    ("remove_silence", "Buang bagian hening dari klip yang punya suara dan rapatkan.", r#"{"cmd":"remove_silence","clip":7,"threshold_db":-38,"min_silence":0.6}"#),
    ("add_text", "Tambah teks/judul. x,y: 0,0 = tengah, y 0.35 = bawah. size = bagian tinggi kanvas.", r#"{"cmd":"add_text","text":"Judul","start":0,"duration":3,"y":-0.3,"style":{"size":0.09,"bold":true}}"#),
    ("add_subtitles", "Tambah subtitle dari teks yang kamu tulis sendiri (waktu timeline).", r#"{"cmd":"add_subtitles","items":[{"start":0.5,"end":2.4,"text":"Halo semua"}]}"#),
    ("auto_subtitle", "Buat subtitle otomatis dari ucapan di klip (transkrip lokal). clips kosong = semua klip bersuara di track video.", r#"{"cmd":"auto_subtitle","clips":[]}"#),
    ("set_text", "Ubah isi atau gaya teks.", r#"{"cmd":"set_text","clip":12,"set":{"text":"Baru","color":[255,220,80]}}"#),
    ("set_transition", "Transisi di awal klip. Pilih `kind` dari daftar NAMA TRANSISI.", r#"{"cmd":"set_transition","clip":8,"kind":"dissolve","duration":0.6}"#),
    ("set_clip", "Ubah properti klip: volume, muted, fade_in, fade_out, video_fade_in, video_fade_out, speed (0.1..100), x, y, scale, rotation, opacity, flip_h, flip_v, crop, color {exposure,brightness,contrast,saturation,brilliance,temperature,tint,hue,highlights,shadows,sharpen,vignette,fade,grain,hdr} (-1..1), denoise_audio, stabilize, motion_blur, skin, skin_bright, skin_tone, blend, filter {name,amount}, fx [{kind,amount,speed}] (maks 4), anim_in/anim_out/anim_loop {kind,duration}, sound {voice,pitch,vocals,eq,level,enhance}. Nama filter dan fx ada di daftar NAMA FILTER dan NAMA EFEK (body_* hanya untuk video yang ada orangnya). anim: fade, slide_left, slide_right, slide_up, slide_down, zoom_in, zoom_out, spin, bounce, blur, typewriter (teks); anim_loop: pulse, sway, float, shake, rotate, heartbeat.", r#"{"cmd":"set_clip","clip":10,"set":{"volume":0.25,"filter":{"name":"sinema","amount":0.7},"anim_in":{"kind":"zoom_in","duration":0.5}}}"#),
    ("add_adjustment", "Lapisan penyesuaian: filter, warna, atau efek untuk semua gambar di rentang waktu itu. Isi set sama dengan set_clip.", r#"{"cmd":"add_adjustment","start":0,"duration":10,"set":{"filter":{"name":"film_hangat","amount":0.6}}}"#),
    ("set_color_grade", "Koreksi warna lanjutan pada satu node (tanpa `node` = node 1). Hanya yang disebut yang berubah. lift (gelap), gamma (tengah), gain (terang) = [terang, merah, hijau, biru]; lift dan gamma -1..1 netral 0, gain 0..4 netral 1; offset [merah, hijau, biru] -1..1 netral 0; contrast 0..2 netral 1; pivot 0..1 bawaan 0.435; saturation 0..2 netral 1; hue -1..1 netral 0; lum_mix 0..1; curves [semua, merah, hijau, biru] berisi titik [masuk, keluar] 0..1, [] = lurus; curve_mix 4 angka 0..1; soft_clip {low 0..0.45, low_soft 0..1, high 0.55..1, high_soft 0..1}. Ubah sedikit-sedikit: 0.02 sampai 0.1 sudah terlihat.", r#"{"cmd":"set_color_grade","clip":7,"node":1,"set":{"lift":[-0.02,0,0,0.02],"gain":[1.05,1.04,1,0.97],"contrast":1.1}}"#),
    ("edit_node", "Atur rangkaian node warna sebuah klip. action: add_serial (sesudah `node`), add_parallel (sejajar `node`), delete, on, off, rename (`name`), clear, connect dan disconnect (`node` ke `to`; 0 = gambar masuk, 255 = hasil akhir). Paling banyak 12 node. Hasilnya nomor node baru.", r#"{"cmd":"edit_node","clip":7,"action":"add_serial","node":1}"#),
    ("auto_color", "Perbaiki terang dan keseimbangan warna klip secara otomatis.", r#"{"cmd":"auto_color","clip":7}"#),
    ("match_color", "Samakan warna klip dengan klip acuan.", r#"{"cmd":"match_color","clip":8,"reference":7}"#),
    ("add_beats", "Cari ketukan musik di sebuah klip dan jadikan penanda timeline.", r#"{"cmd":"add_beats","clip":10}"#),
    ("cut_to_beat", "Pendekkan klip-klip di satu track agar pergantiannya jatuh di penanda ketukan (jalankan add_beats dulu).", r#"{"cmd":"cut_to_beat","track":1}"#),
    ("duck", "Kecilkan musik saat ada ucapan di klip lain. level = volume saat ada ucapan (0..1).", r#"{"cmd":"duck","clip":10,"level":0.25}"#),
    ("set_keyframe", "Animasikan x, y, scale, rotation, opacity, volume, atau warna (exposure, brightness, contrast, saturation, temperature, tint, hue) pada waktu timeline `at`. ease: linear, smooth, in, out, cubic, bounce, back, elastic, hold. Kurva bebas (opsional, menggantikan ease): bezier [x1,y1,x2,y2], x 0..1, y -1..2.", r#"{"cmd":"set_keyframe","clip":7,"prop":"scale","at":0,"value":1.0}"#),
    ("remove_keyframe", "Hapus keyframe satu properti pada waktu timeline `at`. Tanpa at: semua keyframe properti itu.", r#"{"cmd":"remove_keyframe","clip":7,"prop":"scale","at":2.0}"#),
    ("ungroup", "Urai klip gabungan kembali menjadi klip-klip asalnya.", r#"{"cmd":"ungroup","clip":7}"#),
    ("duplicate_clip", "Gandakan klip; salinannya tepat setelah klip asal.", r#"{"cmd":"duplicate_clip","clip":7}"#),
    ("move_clips", "Geser beberapa klip bersamaan sejauh `delta` detik (boleh negatif).", r#"{"cmd":"move_clips","clips":[7,8],"delta":-1.5}"#),
    ("split_scenes", "Potong klip video di setiap pergantian adegan. Analisisnya bisa memakan waktu.", r#"{"cmd":"split_scenes","clip":7}"#),
    ("cut_ranges", "Buang beberapa rentang dari klip lalu rapatkan. Waktunya detik SUMBER (di antara in dan out klip), bukan waktu timeline.", r#"{"cmd":"cut_ranges","clip":7,"ranges":[[2.0,3.5],[8.0,9.2]]}"#),
    ("sync_audio", "Geser klip supaya suaranya pas dengan klip acuan dari kejadian yang sama.", r#"{"cmd":"sync_audio","clip":8,"reference":7}"#),
    ("detach_audio", "Pisahkan suara dari klip video menjadi klip audio sendiri.", r#"{"cmd":"detach_audio","clip":7}"#),
    ("add_track", "Tambah track kosong. kind: video, audio, atau text.", r#"{"cmd":"add_track","kind":"audio"}"#),
    ("set_track", "Bisukan, sembunyikan, atau ganti nama track.", r#"{"cmd":"set_track","track":1,"muted":false,"hidden":false}"#),
];

/// Nama filter, efek, transisi, dan sorotan kata yang boleh dipakai agent.
pub fn agent_names() -> String {
    let filters: Vec<&str> = crate::look::FILTERS.iter().map(|f| f.id).collect();
    let fx: Vec<String> = FxKind::ALL.iter().map(|k| k.id()).collect();
    let tr: Vec<String> = TransitionKind::ALL.iter().map(|k| k.id()).collect();
    let words: Vec<String> = WordFx::ALL.iter().map(|k| k.id()).collect();
    format!("NAMA FILTER: {}\nNAMA EFEK: {}\nNAMA TRANSISI: {}\nSOROTAN KATA (style.word, butuh style.highlight [r,g,b]): {}", filters.join(", "), fx.join(", "), tr.join(", "), words.join(", "))
}

pub fn agent_allowed(name: &str) -> bool {
    AGENT_COMMANDS.iter().any(|c| c.0 == name)
}

/// Baca satu perintah dari agent. Yang tidak terdaftar ditolak.
pub fn parse_agent_command(v: &Value) -> Result<Command> {
    let name = v.get("cmd").and_then(|c| c.as_str()).ok_or_else(|| anyhow!("Perintah tanpa \"cmd\""))?;
    if !agent_allowed(name) {
        bail!("Perintah \"{name}\" tidak terdaftar untuk agent");
    }
    let cmd: Command = serde_json::from_value(v.clone()).map_err(|e| anyhow!("Isi perintah \"{name}\" tidak sesuai: {e}"))?;
    let set: Option<&ClipPatch> = match &cmd {
        Command::SetClip { set, .. } => Some(set),
        Command::AddAdjustment { set, .. } => Some(set),
        _ => None,
    };
    // LUT menunjuk file di perangkat ini; hanya pengguna yang boleh memilihnya.
    if set.is_some_and(|s| matches!(s.lut, Some(Some(_)))) {
        bail!("Agent tidak boleh memilih file LUT");
    }
    // Pengguna mengunci track supaya isinya tidak berubah, jadi agent tidak boleh membukanya.
    if matches!(cmd, Command::SetTrack { locked: Some(_), .. }) {
        bail!("Kunci track hanya boleh diubah pengguna");
    }
    Ok(cmd)
}

struct Undo {
    label: String,
    before: Arc<Project>,
    merge: Option<String>,
    /// Langkah ini dikerjakan Agent AI.
    agent: bool,
}

/// Hasil satu perintah yang sudah dihitung tetapi belum dipasang ke timeline.
pub struct Siap {
    dasar: Arc<Project>,
    pub project: Arc<Project>,
    pub out: Value,
    label: String,
}
impl Siap {
    pub fn berubah(&self) -> bool {
        !Arc::ptr_eq(&self.dasar, &self.project)
    }
}
/// Hitung hasil perintah tanpa mengubah timeline.
pub fn coba(dasar: &Arc<Project>, cmd: &Command, sv: &dyn Services) -> Result<Siap> {
    let mut p = (**dasar).clone();
    let out = run(&mut p, cmd, sv)?;
    let project = if p == **dasar {
        dasar.clone()
    } else {
        tidy(&mut p);
        Arc::new(p)
    };
    Ok(Siap { dasar: dasar.clone(), project, out, label: label(cmd) })
}

pub struct Editor {
    project: Arc<Project>,
    undo: Vec<Undo>,
    redo: Vec<(String, Arc<Project>)>,
    /// Keadaan sebelum tiap permintaan ke Agent AI, supaya hasilnya bisa diurungkan sekaligus.
    tanda: Vec<Arc<Project>>,
    /// Naik setiap ada perubahan.
    pub revision: u64,
}

const UNDO_LIMIT: usize = 500;

impl Editor {
    pub fn new(p: Project) -> Self {
        Editor { project: Arc::new(p), undo: vec![], redo: vec![], tanda: vec![], revision: 0 }
    }
    pub fn project(&self) -> &Project {
        &self.project
    }
    pub fn snapshot(&self) -> Arc<Project> {
        self.project.clone()
    }
    pub fn apply(&mut self, cmd: &Command, sv: &dyn Services) -> Result<Value> {
        self.apply_merged(cmd, sv, None)
    }
    /// Perubahan beruntun dengan kunci yang sama (mis. menggeser slider) jadi satu langkah undo.
    pub fn apply_merged(&mut self, cmd: &Command, sv: &dyn Services, merge: Option<String>) -> Result<Value> {
        let s = coba(&self.project, cmd, sv)?;
        Ok(self.masuk(s, merge, false))
    }
    /// Pasang hasil dari `coba` yang dikerjakan agent. Kosong bila timeline sudah berubah sejak dihitung.
    pub fn pasang(&mut self, s: Siap) -> Option<Value> {
        Arc::ptr_eq(&s.dasar, &self.project).then(|| self.masuk(s, None, true))
    }
    fn masuk(&mut self, s: Siap, merge: Option<String>, agent: bool) -> Value {
        if !s.berubah() {
            return s.out;
        }
        let before = std::mem::replace(&mut self.project, s.project);
        let same = merge.is_some() && self.redo.is_empty() && self.undo.last().is_some_and(|u| u.merge == merge);
        if !same {
            self.undo.push(Undo { label: s.label, before, merge, agent });
            if self.undo.len() > UNDO_LIMIT {
                // Awal permintaan agent disimpan; yang dibuang langkah biasa di dekatnya.
                let i = self.undo.iter().position(|u| !self.tanda.iter().any(|t| Arc::ptr_eq(t, &u.before))).unwrap_or(0);
                self.undo.remove(i);
            }
        }
        self.redo.clear();
        self.revision += 1;
        s.out
    }
    /// Ingat keadaan sekarang sebagai awal satu permintaan ke agent.
    pub fn tandai(&mut self) {
        if !self.tanda.last().is_some_and(|t| Arc::ptr_eq(t, &self.project)) {
            self.tanda.push(self.project.clone());
        }
        if self.tanda.len() > 20 {
            self.tanda.remove(0);
        }
    }
    /// Permintaan terakhir tidak mengubah apa pun, jadi tidak ada yang perlu diurungkan.
    pub fn buang_tanda(&mut self) {
        self.tanda.pop();
    }
    /// Tempat permintaan agent terakhir yang masih bisa diurungkan: (urutan tanda, urutan langkah undo).
    fn tanda_terakhir(&self) -> Option<(usize, usize)> {
        (0..self.tanda.len()).rev().find_map(|i| self.undo.iter().position(|u| Arc::ptr_eq(&u.before, &self.tanda[i])).map(|j| (i, j)))
    }
    pub fn bisa_urung_agent(&self) -> bool {
        self.tanda_terakhir().is_some()
    }
    /// Ada perubahan pengguna sesudah permintaan itu, yang akan ikut diurungkan.
    pub fn agent_campur(&self) -> bool {
        self.tanda_terakhir().is_some_and(|(_, j)| self.undo[j..].iter().any(|u| !u.agent))
    }
    /// Kembalikan timeline seperti sebelum permintaan agent terakhir. Tetap bisa diulangi dengan `redo`.
    pub fn urungkan_agent(&mut self) -> bool {
        let Some((i, j)) = self.tanda_terakhir() else { return false };
        while self.undo.len() > j {
            self.undo();
        }
        self.tanda.truncate(i);
        true
    }
    /// Akhiri penggabungan, mis. saat slider dilepas.
    pub fn seal(&mut self) {
        if let Some(u) = self.undo.last_mut() {
            u.merge = None;
        }
    }
    /// Ganti nama langkah undo terakhir, untuk gabungan beberapa perintah.
    pub fn relabel(&mut self, label: &str) {
        if let Some(u) = self.undo.last_mut() {
            u.label = label.into();
        }
    }
    pub fn undo(&mut self) -> Option<String> {
        let u = self.undo.pop()?;
        let cur = std::mem::replace(&mut self.project, u.before);
        self.redo.push((u.label.clone(), cur));
        self.seal();
        self.revision += 1;
        Some(u.label)
    }
    pub fn redo(&mut self) -> Option<String> {
        let (label, p) = self.redo.pop()?;
        let before = std::mem::replace(&mut self.project, p);
        self.undo.push(Undo { label: label.clone(), before, merge: None, agent: false });
        self.revision += 1;
        Some(label)
    }
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|u| u.label.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|u| u.0.as_str())
    }
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }
}

/// Urutkan klip dan hilangkan tumpang tindih sebesar pembulatan (beberapa tick).
fn tidy(p: &mut Project) {
    if p.follow
        && let Some((w, h)) = p.main_size()
    {
        p.ratio = Ratio::of(w, h);
    }
    for t in &mut p.tracks {
        t.clips.sort_by_key(|c| c.start);
        for i in 1..t.clips.len() {
            let next = t.clips[i].start;
            let c = &mut t.clips[i - 1];
            let over = c.end() - next;
            if (1..=16).contains(&over) {
                for _ in 0..400 {
                    if c.end() <= next || c.src_len() < 2.0 {
                        break;
                    }
                    c.src_out -= 1;
                }
            }
        }
    }
}

pub fn label(c: &Command) -> String {
    use Command::*;
    match c {
        AddMedia { .. } => "Impor media",
        RemoveMedia { .. } => "Hapus media",
        RelinkMedia { .. } => "Hubungkan ulang media",
        AddClip { .. } => "Tambah klip",
        AddText { .. } => "Tambah teks",
        AddSubtitles { .. } | AddStyledSubtitles { .. } | AutoSubtitle { .. } => "Tambah subtitle",
        DeleteClips { .. } => "Hapus klip",
        MoveClip { .. } | MoveClips { .. } => "Geser klip",
        TrimClip { .. } => "Trim klip",
        SplitClip { .. } => "Potong klip",
        DuplicateClip { .. } => "Gandakan klip",
        ArrangeClips { .. } => "Susun klip",
        CloseGaps { .. } => "Rapatkan celah",
        MergeClips { .. } => "Gabung klip",
        SplitScreen { .. } => "Layar terbagi",
        GroupClips { .. } => "Buat klip gabungan",
        Ungroup { .. } => "Urai klip gabungan",
        RemoveSilence { .. } => "Buang bagian hening",
        SetClip { .. } => "Ubah klip",
        SetText { .. } => "Ubah teks",
        SetTransition { .. } => "Ubah transisi",
        SetKeyframe { .. } => "Pasang keyframe",
        RemoveKeyframe { .. } => "Hapus keyframe",
        AddTracker { .. } => "Lacak gerak",
        RemoveTracker { .. } => "Hapus pelacak",
        DetachAudio { .. } => "Pisahkan audio",
        AddTrack { .. } => "Tambah track",
        DeleteTrack { .. } => "Hapus track",
        SetTrack { .. } => "Ubah track",
        SetCanvas { .. } => "Ubah kanvas",
        SetOutro { .. } => "Atur outro",
        AddAdjustment { .. } => "Tambah lapisan penyesuaian",
        SetKeys { .. } => "Pasang keyframe",
        SetMarkers { .. } => "Ubah penanda",
        AddBeats { .. } => "Cari ketukan",
        CutToBeat { .. } => "Potong mengikuti ketukan",
        Duck { .. } => "Kecilkan musik saat bicara",
        SetColorGrade { .. } => "Atur roda dan kurva",
        EditNode { .. } => "Ubah node warna",
        AutoColor { .. } => "Warna otomatis",
        MatchColor { .. } => "Cocokkan warna",
        SplitScenes { .. } => "Potong per adegan",
        CutRanges { .. } => "Buang bagian",
        SyncAudio { .. } => "Sinkronkan suara",
        ReplaceSource { .. } => "Olah klip",
        Freeze { .. } => "Gambar diam",
        Rename { .. } => "Ganti nama proyek",
        Batch { label, .. } => return label.clone(),
    }
    .to_string()
}

fn need<'a>(p: &'a mut Project, id: u64) -> Result<&'a mut Clip> {
    let locked = p.find(id).ok_or_else(|| anyhow!("Klip {id} tidak ditemukan"))?.0.locked;
    if locked {
        bail!("Track terkunci");
    }
    Ok(p.clip_mut(id).unwrap())
}
fn time(v: f64) -> Result<Ticks> {
    if !v.is_finite() || v.abs() > 360_000.0 {
        bail!("Waktu tidak valid");
    }
    Ok(ticks(v))
}
fn free(t: &Track, start: Ticks, end: Ticks, skip: u64) -> bool {
    t.clips.iter().all(|c| c.id == skip || c.end() <= start || c.start >= end)
}
fn kind_for(p: &Project, c: &Clip) -> TrackKind {
    match &c.content {
        Content::Text(_) => TrackKind::Text,
        Content::Adjust => TrackKind::Video,
        Content::Group(t) if t.iter().all(|t| t.kind == TrackKind::Audio) => TrackKind::Audio,
        Content::Group(_) => TrackKind::Video,
        Content::Media(m) => match p.media(*m).map(|m| m.kind) {
            Some(MediaKind::Audio) => TrackKind::Audio,
            _ => TrackKind::Video,
        },
    }
}
/// Taruh klip di track yang diminta; bila terisi, pakai track lain yang kosong atau buat baru.
fn place(p: &mut Project, clip: Clip, track: Option<u64>) -> Result<u64> {
    // Audio yang dipisahkan dari video tetap boleh berada di track audio.
    let want = track.and_then(|t| p.track(t)).map(|t| t.kind);
    let kind = match (kind_for(p, &clip), want) {
        (TrackKind::Video, Some(TrackKind::Audio)) if clip.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.has_audio) => TrackKind::Audio,
        (k, _) => k,
    };
    let (s, e) = (clip.start, clip.end());
    if let Some(tid) = track {
        let t = p.track(tid).ok_or_else(|| anyhow!("Track {tid} tidak ditemukan"))?;
        if t.locked {
            bail!("Track terkunci");
        }
        if t.kind == kind && free(t, s, e, clip.id) {
            p.track_mut(tid).unwrap().clips.push(clip);
            return Ok(tid);
        }
    }
    let after = track.and_then(|id| p.tracks.iter().position(|t| t.id == id)).unwrap_or(0);
    let n = p.tracks.len();
    let found = (0..n).map(|i| &p.tracks[(after + i) % n]).find(|t| t.kind == kind && !t.locked && free(t, s, e, clip.id)).map(|t| t.id);
    let tid = found.unwrap_or_else(|| p.add_track(kind));
    p.track_mut(tid).unwrap().clips.push(clip);
    Ok(tid)
}
fn take(p: &mut Project, id: u64) -> Result<(u64, Clip)> {
    need(p, id)?;
    for t in &mut p.tracks {
        if let Some(i) = t.clips.iter().position(|c| c.id == id) {
            return Ok((t.id, t.clips.remove(i)));
        }
    }
    unreachable!()
}
fn shift_keys(c: &mut Clip, by: Ticks) {
    for k in c.keys.values_mut().flatten() {
        k.t += by;
    }
}
/// Potong klip; mengembalikan bagian kanan.
fn split(p: &mut Project, id: u64, at: Ticks) -> Result<u64> {
    let new_id = p.new_id();
    let c = need(p, id)?;
    if at < c.start + MIN_CLIP || at > c.end() - MIN_CLIP {
        bail!("Titik potong terlalu dekat dengan tepi klip");
    }
    let src = c.source_time(at);
    let f = (src - c.src_in) as f64 / c.src_len();
    let (l, r) = c.speed.split(f);
    let mut right = c.clone();
    let end = c.end();
    c.speed = l;
    c.src_out = src;
    c.fade_out = 0;
    c.video_fade_out = 0;
    c.anim_out = None;
    right.id = new_id;
    right.speed = r;
    right.src_in = src;
    right.start = at;
    right.fade_in = 0;
    right.video_fade_in = 0;
    right.anim_in = None;
    right.transition = None;
    shift_keys(&mut right, -(at - c.start));
    // Jaga agar sisi kanan berakhir persis di tempat semula.
    if right.end() > end {
        right.start -= (right.end() - end).min(2);
    }
    let left_end = c.end();
    if left_end > right.start {
        right.start = left_end;
    }
    let tid = p.find(id).unwrap().0.id;
    p.track_mut(tid).unwrap().clips.push(right);
    Ok(new_id)
}
/// Dua klip berurutan yang sebenarnya satu rekaman yang pernah dipotong.
fn same_piece(l: &Clip, r: &Clip) -> bool {
    let near = (l.src_out - r.src_in).abs() <= TPS / 200;
    let constant = matches!(l.speed, Speed::Constant(_));
    let x = Clip {
        id: l.id,
        start: l.start,
        src_in: l.src_in,
        src_out: l.src_out,
        keys: l.keys.clone(),
        transition: l.transition,
        fade_in: l.fade_in,
        fade_out: l.fade_out,
        video_fade_in: l.video_fade_in,
        video_fade_out: l.video_fade_out,
        anim_in: l.anim_in,
        anim_out: l.anim_out,
        ..r.clone()
    };
    near && constant && r.transition.is_none() && x == *l
}
fn ripple_after(p: &mut Project, track: u64, from: Ticks, by: Ticks) {
    if let Some(t) = p.track_mut(track) {
        for c in t.clips.iter_mut().filter(|c| c.start >= from) {
            c.start = (c.start + by).max(0);
        }
    }
}
fn num(v: f32, lo: f32, hi: f32, what: &str) -> Result<f32> {
    if !v.is_finite() {
        bail!("{what} tidak valid");
    }
    Ok(v.clamp(lo, hi))
}

fn patch(p: &mut Project, id: u64, s: &ClipPatch) -> Result<()> {
    if let Some(Some(f)) = &s.follow {
        if f.clip == id {
            bail!("Klip tidak bisa mengikuti dirinya sendiri");
        }
        let c = p.clip(f.clip).ok_or_else(|| anyhow!("Klip sumber pelacak tidak ditemukan"))?;
        if !c.trackers.iter().any(|t| t.id == f.tracker) {
            bail!("Pelacak tidak ditemukan");
        }
    }
    let c = need(p, id)?;
    if let Some(v) = s.volume {
        c.volume = num(v, 0.0, 4.0, "Volume")?;
    }
    if let Some(v) = s.x {
        c.transform.x = num(v, -3.0, 3.0, "Posisi")?;
    }
    if let Some(v) = s.y {
        c.transform.y = num(v, -3.0, 3.0, "Posisi")?;
    }
    if let Some(v) = s.scale {
        c.transform.scale = num(v, 0.01, 10.0, "Skala")?;
    }
    if let Some(v) = s.rotation {
        c.transform.rotation = num(v, -3600.0, 3600.0, "Rotasi")?;
    }
    if let Some(v) = s.opacity {
        c.transform.opacity = num(v, 0.0, 1.0, "Opasitas")?;
    }
    if let Some(v) = s.stabilize {
        c.stabilize = num(v, 0.0, 1.0, "Stabilisasi")?;
    }
    if let Some(v) = s.denoise_video {
        c.denoise_video = num(v, 0.0, 1.0, "Pengurang noise")?;
    }
    macro_rules! set { ($($f:ident),*) => { $( if let Some(v) = &s.$f { c.$f = v.clone(); } )* } }
    set!(muted, keep_pitch, denoise_audio, lut, chroma, mask, remove_bg, follow, blend);
    if let Some(v) = &s.fx {
        c.fx = v.iter().filter(|f| f.amount.is_finite() && f.speed.is_finite()).map(|f| Fx { amount: f.amount.clamp(0.0, 1.0), speed: f.speed.clamp(0.0, 4.0), ..*f }).take(MAX_FX).collect();
    }
    let anim = |a: &Option<Anim>, looped: bool| -> Result<Option<Anim>> {
        a.map(|a| {
            if a.kind.is_loop() != looped {
                bail!("Animasi {} tidak cocok di posisi ini", a.kind.label());
            }
            Ok(Anim { duration: num(a.duration, 0.1, 10.0, "Lama animasi")?, ..a })
        })
        .transpose()
    };
    if let Some(a) = &s.anim_in {
        c.anim_in = anim(a, false)?;
    }
    if let Some(a) = &s.anim_out {
        c.anim_out = anim(a, false)?;
    }
    if let Some(a) = &s.anim_loop {
        c.anim_loop = anim(a, true)?;
    }
    if let Some(v) = &s.filter {
        if let Some(f) = v
            && crate::look::recipe(&f.name).is_none()
        {
            bail!("Filter \"{}\" tidak ada", f.name);
        }
        c.filter = match v {
            Some(f) => Some(Filter { amount: num(f.amount, 0.0, 1.0, "Kekuatan filter")?, ..f.clone() }),
            None => None,
        };
    }
    if let Some(v) = &s.grade {
        c.grade = v.as_ref().map(|g| g.sanitized()).filter(|g| !g.is_empty());
    }
    if let Some(v) = s.skin {
        c.skin = num(v, 0.0, 1.0, "Penghalus kulit")?;
    }
    if let Some(v) = s.bg_blur {
        c.bg_blur = num(v, 0.0, 1.0, "Buram latar")?;
    }
    if let Some(v) = s.cutout {
        c.cutout = v.map(|o| Outline { width: if o.width.is_finite() { o.width.clamp(0.0, 0.05) } else { 0.01 }, ..o });
    }
    if let Some(v) = s.sound {
        c.sound = v.sanitized();
    }
    if let Some(v) = s.flip_h {
        c.transform.flip_h = v;
    }
    if let Some(v) = s.flip_v {
        c.transform.flip_v = v;
    }
    if let Some(v) = s.skin_bright {
        c.skin_bright = num(v, -1.0, 1.0, "Cerah kulit")?;
    }
    if let Some(v) = s.skin_tone {
        c.skin_tone = num(v, -1.0, 1.0, "Warna kulit")?;
    }
    if let Some(v) = s.motion_blur {
        c.motion_blur = num(v, 0.0, 1.0, "Buram gerak")?;
    }
    if let Some(v) = &s.figure {
        c.figure = (**v).clone().sanitized();
    }
    if let Some(v) = s.relight {
        c.relight = v.map(|r| r.sanitized());
    }
    if let Some(v) = s.crop {
        c.crop = v.sanitized();
    }
    if let Some(v) = s.color {
        c.color = v.sanitized();
    }
    let speed = match (&s.speed_ramp, s.speed) {
        (Some(r), _) => Some(Speed::Ramp(r.clone()).sanitized()),
        (_, Some(v)) => Some(Speed::Constant(v).sanitized()),
        _ => None,
    };
    if let Some(sp) = speed {
        let (old_end, old_dur) = (c.end(), c.duration());
        c.speed = sp;
        let d = c.duration();
        for k in c.keys.values_mut().flatten() {
            k.t = (k.t as f64 * d as f64 / old_dur as f64).round() as Ticks;
        }
        let by = c.end() - old_end;
        let tid = p.find(id).unwrap().0.id;
        // Klip di belakang ikut bergeser hanya bila tertabrak atau menempel.
        let touching = p.track(tid).unwrap().clips.iter().any(|o| o.id != id && o.start >= old_end && (o.start == old_end || o.start < old_end + by));
        if touching {
            if let Some(t) = p.track_mut(tid) {
                for o in t.clips.iter_mut().filter(|o| o.id != id && o.start >= old_end) {
                    o.start += by;
                }
            }
        }
    }
    let c = need(p, id)?;
    let d = c.duration();
    let fade = |v: Option<f64>, cur: Ticks| -> Result<Ticks> { Ok(v.map(time).transpose()?.unwrap_or(cur).clamp(0, d)) };
    c.fade_in = fade(s.fade_in, c.fade_in)?;
    c.fade_out = fade(s.fade_out, c.fade_out)?;
    c.video_fade_in = fade(s.video_fade_in, c.video_fade_in)?;
    c.video_fade_out = fade(s.video_fade_out, c.video_fade_out)?;
    Ok(())
}

fn subtitle(p: &mut Project, items: &[(Ticks, Ticks, String)], style: &TextPatch) -> Result<Vec<u64>> {
    let mut ids = vec![];
    if items.is_empty() {
        return Ok(ids);
    }
    // Satu track khusus subtitle supaya mudah dirapikan.
    let existing = p.tracks.iter().find(|t| t.kind == TrackKind::Text && !t.locked && t.name == "Subtitle").map(|t| t.id);
    let tid = existing.unwrap_or_else(|| {
        let id = p.add_track(TrackKind::Text);
        p.track_mut(id).unwrap().name = "Subtitle".into();
        id
    });
    for (s, e, text) in items {
        if text.trim().is_empty() || e <= s {
            continue;
        }
        let mut st = TextStyle { size: 0.05, outline: 0.08, subtitle: true, ..Default::default() };
        style.apply(&mut st);
        st.text = text.trim().to_string();
        let id = p.new_id();
        let mut c = Clip::new(id, Content::Text(st), (*s).max(0), 0, (e - s).max(MIN_CLIP));
        c.transform.y = 0.38;
        place(p, c, Some(tid))?;
        ids.push(id);
    }
    Ok(ids)
}

fn styled_subtitles(p: &mut Project, items: &[StyledSubtitle]) -> Result<Vec<u64>> {
    let mut ids = vec![];
    if items.is_empty() {
        return Ok(ids);
    }
    let existing = p.tracks.iter().find(|t| t.kind == TrackKind::Text && !t.locked && t.name == "Subtitle").map(|t| t.id);
    let base_tid = existing.unwrap_or_else(|| {
        let id = p.add_track(TrackKind::Text);
        p.track_mut(id).unwrap().name = "Subtitle".into();
        id
    });
    // Urutkan berdasarkan layer menaik agar layer lebih tinggi selalu berada di track lebih atas
    // (digambar belakangan di scene::evaluate), walau mulai lebih awal atau lebih akhir.
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| (items[i].layer, i));
    let mut layer_tracks: std::collections::BTreeMap<i32, Vec<u64>> = std::collections::BTreeMap::new();
    let mut first_layer: Option<i32> = None;

    for idx in order {
        let item = &items[idx];
        let (s, e) = (time(item.start)?, time(item.end)?);
        if item.style.text.trim().is_empty() || e <= s {
            continue;
        }
        let mut st = item.style.clone();
        st.subtitle = true;
        st.text = st.text.trim().to_string();
        let dur = (e - s).max(MIN_CLIP);
        let id = p.new_id();
        let mut c = Clip::new(id, Content::Text(st), s.max(0), 0, dur);
        c.transform.x = num(item.x, -3.0, 3.0, "Posisi")?;
        c.transform.y = num(item.y, -3.0, 3.0, "Posisi")?;
        c.transform.opacity = num(item.opacity, 0.0, 1.0, "Opasitas")?;
        let fi = time(item.fade_in.max(0.0))?.min(dur);
        let fo = time(item.fade_out.max(0.0))?.min(dur - fi);
        c.video_fade_in = fi;
        c.video_fade_out = fo;

        let tracks_for_layer = layer_tracks.entry(item.layer).or_insert_with(|| {
            if first_layer.is_none() {
                first_layer = Some(item.layer);
                vec![base_tid]
            } else {
                let tid = p.add_track(TrackKind::Text);
                p.track_mut(tid).unwrap().name = format!("Subtitle L{}", item.layer);
                vec![tid]
            }
        });
        let free_tid = tracks_for_layer
            .iter()
            .copied()
            .find(|&tid| p.track(tid).is_some_and(|t| !t.locked && free(t, c.start, c.end(), c.id)));
        let tid = match free_tid {
            Some(tid) => tid,
            None => {
                let tid = p.add_track(TrackKind::Text);
                p.track_mut(tid).unwrap().name = if first_layer == Some(item.layer) { "Subtitle".into() } else { format!("Subtitle L{}", item.layer) };
                tracks_for_layer.push(tid);
                tid
            }
        };
        p.track_mut(tid).unwrap().clips.push(c);
        ids.push(id);
    }
    Ok(ids)
}

/// Media bersuara milik klip.
fn voiced(p: &Project, c: &Clip) -> Result<Media> {
    c.media_id().and_then(|m| p.media(m)).filter(|m| m.has_audio).cloned().ok_or_else(|| anyhow!("Klip ini tidak punya suara"))
}
/// Media bergambar milik klip.
fn seen(p: &Project, c: &Clip) -> Result<Media> {
    c.media_id().and_then(|m| p.media(m)).filter(|m| m.kind != MediaKind::Audio).cloned().ok_or_else(|| anyhow!("Pilih klip video atau gambar"))
}
fn add_media(p: &mut Project, media: &Media) -> u64 {
    if let Some(m) = p.media.iter().find(|m| m.path == media.path) {
        return m.id;
    }
    let id = p.new_id();
    p.media.push(Media { id, ..media.clone() });
    id
}
/// Buang rentang waktu sumber dari satu klip, lalu rapatkan sisanya.
fn cut_ranges(p: &mut Project, clip: u64, ranges: Vec<(Ticks, Ticks)>, all: &str) -> Result<Value> {
    let c = need(p, clip)?.clone();
    let mut cuts: Vec<(Ticks, Ticks)> = ranges.into_iter().map(|(a, b)| (a.max(c.src_in), b.min(c.src_out))).filter(|(a, b)| b - a >= MIN_CLIP * 2).collect();
    cuts.sort();
    // Rentang yang bersentuhan digabung.
    let mut v: Vec<(Ticks, Ticks)> = vec![];
    for (a, b) in cuts {
        match v.last_mut() {
            Some(l) if a <= l.1 + MIN_CLIP * 2 => l.1 = l.1.max(b),
            _ => v.push((a, b)),
        }
    }
    if v.iter().any(|(a, b)| *a <= c.src_in && *b >= c.src_out) {
        bail!("{all}");
    }
    let (mut removed, mut count) = (0, 0);
    let mut tail = clip;
    let tid = p.find(clip).unwrap().0.id;
    for (a, b) in v {
        let Some(cur) = p.clip(tail).cloned() else { break };
        let (ta, tb) = (cur.timeline_time(a.max(cur.src_in)), cur.timeline_time(b.min(cur.src_out)));
        let hole = if ta <= cur.start + MIN_CLIP { tail } else { split(p, tail, ta)? };
        tail = if tb < cur.end() - MIN_CLIP { split(p, hole, tb)? } else { 0 };
        let (_, h) = take(p, hole)?;
        ripple_after(p, tid, h.end(), -h.duration());
        removed += h.duration();
        count += 1;
    }
    Ok(json!({"removed_seconds": secs(removed), "cuts": count}))
}

fn run(p: &mut Project, cmd: &Command, sv: &dyn Services) -> Result<Value> {
    use Command::*;
    match cmd {
        AddMedia { media } => {
            Ok(json!({"media": add_media(p, media)}))
        }
        RemoveMedia { media } => {
            fn sweep(t: &mut [Track], media: u64) {
                for t in t {
                    t.clips.retain(|c| c.media_id() != Some(media));
                    for c in &mut t.clips {
                        if let Content::Group(t) = &mut c.content {
                            sweep(t, media);
                        }
                    }
                }
            }
            sweep(&mut p.tracks, *media);
            p.media.retain(|m| m.id != *media);
            Ok(Value::Null)
        }
        RelinkMedia { media, info } => {
            let m = p.media.iter_mut().find(|m| m.id == *media).ok_or_else(|| anyhow!("Media tidak ditemukan"))?;
            if m.kind != info.kind {
                bail!("Jenis file berbeda dari media semula");
            }
            *m = Media { id: *media, ..info.clone() };
            Ok(Value::Null)
        }
        AddClip { media, track, start, src_in, src_out } => {
            let m = p.media(*media).ok_or_else(|| anyhow!("Media {media} tidak ditemukan"))?.clone();
            let image = m.kind == MediaKind::Image;
            let a = time(src_in.unwrap_or(0.0))?.max(0);
            let max = if image { ticks(36_000.0) } else { m.duration };
            let default_out = if image { a + 5 * TPS } else { m.duration };
            let b = src_out.map(time).transpose()?.unwrap_or(default_out).min(max);
            if b - a < MIN_CLIP {
                bail!("Potongan media {media} terlalu pendek atau di luar durasinya ({:.2} dtk)", secs(m.duration));
            }
            let audio = m.kind == MediaKind::Audio;
            let kind = if audio { TrackKind::Audio } else { TrackKind::Video };
            let tid = track.or_else(|| p.tracks.iter().find(|t| t.kind == kind && !t.locked).map(|t| t.id));
            let at = match start {
                Some(s) => time(*s)?.max(0),
                None if audio => 0,
                None => tid.and_then(|t| p.track(t)).and_then(|t| t.clips.iter().map(|c| c.end()).max()).unwrap_or(0),
            };
            let id = p.new_id();
            let c = Clip::new(id, Content::Media(*media), at, a, b);
            let end = c.end();
            let t = place(p, c, tid)?;
            Ok(json!({"clip": id, "track": t, "start": secs(at), "end": secs(end)}))
        }
        AddText { text, start, duration, track, style, x, y } => {
            let mut st = TextStyle::default();
            style.apply(&mut st);
            st.text = text.clone();
            let id = p.new_id();
            let mut c = Clip::new(id, Content::Text(st), time(*start)?.max(0), 0, time(*duration)?.max(MIN_CLIP));
            c.transform.x = num(*x, -3.0, 3.0, "Posisi")?;
            c.transform.y = num(*y, -3.0, 3.0, "Posisi")?;
            let t = place(p, c, *track)?;
            Ok(json!({"clip": id, "track": t}))
        }
        AddSubtitles { items, style } => {
            let v = items.iter().map(|i| Ok((time(i.start)?, time(i.end)?, i.text.clone()))).collect::<Result<Vec<_>>>()?;
            Ok(json!({"clips": subtitle(p, &v, style)?}))
        }
        AddStyledSubtitles { items } => Ok(json!({"clips": styled_subtitles(p, items)?})),
        AutoSubtitle { clips, style } => {
            let targets: Vec<Clip> = p
                .tracks
                .iter()
                .filter(|t| !t.muted && (t.kind == TrackKind::Video || !clips.is_empty()))
                .flat_map(|t| &t.clips)
                .filter(|c| if clips.is_empty() { !c.muted } else { clips.contains(&c.id) })
                .filter(|c| c.media_id().and_then(|m| p.media(m)).is_some_and(|m| m.has_audio))
                .cloned()
                .collect();
            if targets.is_empty() {
                bail!("Tidak ada klip bersuara untuk dibuatkan subtitle");
            }
            let mut v = vec![];
            for c in &targets {
                let m = p.media(c.media_id().unwrap()).unwrap();
                for (s, e, text) in sv.transcript(m)? {
                    let mid = (s + e) / 2;
                    if mid < c.src_in || mid >= c.src_out {
                        continue;
                    }
                    let (a, b) = (c.timeline_time(s.max(c.src_in)), c.timeline_time(e.min(c.src_out)));
                    v.push((a, b.max(a + MIN_CLIP), text));
                }
            }
            v.sort_by_key(|x| x.0);
            for i in 1..v.len() {
                if v[i - 1].1 > v[i].0 {
                    v[i - 1].1 = v[i].0;
                }
            }
            let ids = subtitle(p, &v, style)?;
            Ok(json!({"clips": ids, "count": ids.len()}))
        }
        DeleteClips { clips, ripple } => {
            for id in clips {
                let (tid, c) = take(p, *id)?;
                if *ripple {
                    ripple_after(p, tid, c.end(), -c.duration());
                }
            }
            for c in p.tracks.iter_mut().flat_map(|t| &mut t.clips) {
                if c.follow.is_some_and(|f| clips.contains(&f.clip)) {
                    c.follow = None;
                }
            }
            Ok(Value::Null)
        }
        MoveClip { clip, start, track } => {
            let at = time(*start)?.max(0);
            let (tid, mut c) = take(p, *clip)?;
            c.start = at;
            let t = place(p, c, Some(track.unwrap_or(tid)))?;
            Ok(json!({"clip": clip, "track": t, "start": secs(at)}))
        }
        MoveClips { clips, delta } => {
            let first = clips.iter().filter_map(|c| p.clip(*c)).map(|c| c.start).min().unwrap_or(0);
            let d = time(*delta)?.max(-first);
            let mut held = vec![];
            for id in clips {
                held.push(take(p, *id)?);
            }
            held.sort_by_key(|h| h.1.start);
            for (tid, mut c) in held {
                c.start += d;
                place(p, c, Some(tid))?;
            }
            Ok(Value::Null)
        }
        TrimClip { clip, edge, to, ripple } => {
            let to = time(*to)?;
            let media_len = {
                let c = need(p, *clip)?;
                let m = c.media_id();
                m.and_then(|m| p.media(m)).filter(|m| m.kind != MediaKind::Image).map(|m| m.duration)
            };
            let tid = p.find(*clip).unwrap().0.id;
            let (prev_end, next_start) = {
                let t = p.track(tid).unwrap();
                let c = t.clips.iter().find(|c| c.id == *clip).unwrap();
                (
                    t.clips.iter().filter(|o| o.id != c.id && o.end() <= c.start).map(|o| o.end()).max().unwrap_or(0),
                    t.clips.iter().filter(|o| o.id != c.id && o.start >= c.end()).map(|o| o.start).min().unwrap_or(i64::MAX),
                )
            };
            let c = need(p, *clip)?;
            let free_len = media_len.is_none();
            let ramp = matches!(c.speed, Speed::Ramp(_));
            let (old_start, old_end) = (c.start, c.end());
            match edge {
                Edge::Start => {
                    let lo = if *ripple { i64::MIN / 4 } else { prev_end };
                    let mut to = to.max(lo).min(old_end - MIN_CLIP);
                    if ramp {
                        to = to.max(old_start);
                    }
                    let mut src = c.source_time(to);
                    if free_len {
                        // Gambar/teks tidak punya batas sumber: panjangkan dari kanan.
                        let grow = c.src_in - src;
                        c.src_out += grow;
                        src = c.src_in;
                    } else if src < 0 {
                        to = c.timeline_time(0);
                        src = 0;
                    }
                    if !free_len {
                        if ramp && src > c.src_in {
                            c.speed = c.speed.split((src - c.src_in) as f64 / c.src_len()).1;
                        }
                        c.src_in = src;
                    }
                    shift_keys(c, old_start - to);
                    c.start = if *ripple { old_start } else { to.max(0) };
                    if c.end() > old_end && !*ripple {
                        c.start -= c.end() - old_end;
                    }
                }
                Edge::End => {
                    let hi = if *ripple { i64::MAX / 4 } else { next_start };
                    let mut to = to.min(hi).max(old_start + MIN_CLIP);
                    if ramp {
                        to = to.min(old_end);
                    }
                    let mut src = c.source_time(to);
                    if let Some(l) = media_len {
                        src = src.min(l);
                    }
                    if ramp && src < c.src_out {
                        c.speed = c.speed.split((src - c.src_in) as f64 / c.src_len()).0;
                    }
                    c.src_out = src.max(c.src_in + 1);
                }
            }
            let d = c.duration();
            c.fade_in = c.fade_in.min(d);
            c.fade_out = c.fade_out.min(d);
            c.video_fade_in = c.video_fade_in.min(d);
            c.video_fade_out = c.video_fade_out.min(d);
            let new_end = c.end();
            let (s, e) = (c.start, c.end());
            if *ripple {
                let by = new_end - old_end;
                if let Some(t) = p.track_mut(tid) {
                    for o in t.clips.iter_mut().filter(|o| o.id != *clip && o.start >= old_end) {
                        o.start += by;
                    }
                }
            }
            Ok(json!({"start": secs(s), "end": secs(e)}))
        }
        SplitClip { clip, at } => {
            let at = time(*at)?;
            let ids: Vec<u64> = match clip {
                Some(c) => vec![*c],
                None => p.tracks.iter().filter(|t| !t.locked).flat_map(|t| &t.clips).filter(|c| at >= c.start + MIN_CLIP && at <= c.end() - MIN_CLIP).map(|c| c.id).collect(),
            };
            if ids.is_empty() {
                bail!("Tidak ada klip di posisi ini");
            }
            let v = ids.iter().map(|i| split(p, *i, at)).collect::<Result<Vec<_>>>()?;
            Ok(json!({"new_clips": v}))
        }
        DuplicateClip { clip } => {
            let id = p.new_id();
            need(p, *clip)?;
            let (t, c) = p.find(*clip).unwrap();
            let (tid, mut c) = (t.id, c.clone());
            c.start = c.end();
            c.id = id;
            c.transition = None;
            place(p, c, Some(tid))?;
            Ok(json!({"clip": id}))
        }
        ArrangeClips { clips, start } => {
            let mut at = time(*start)?.max(0);
            let mut held = vec![];
            for id in clips {
                held.push(take(p, *id)?);
            }
            let Some(tid) = held.first().map(|h| h.0) else { bail!("Tidak ada klip") };
            for (_, mut c) in held {
                c.start = at;
                at = c.end();
                place(p, c, Some(tid))?;
            }
            Ok(json!({"end": secs(at)}))
        }
        CloseGaps { track } => {
            let t = p.track_mut(*track).ok_or_else(|| anyhow!("Track {track} tidak ditemukan"))?;
            if t.locked {
                bail!("Track terkunci");
            }
            t.clips.sort_by_key(|c| c.start);
            let mut at = 0;
            for c in &mut t.clips {
                c.start = at;
                at = c.end();
            }
            Ok(json!({"end": secs(at)}))
        }
        MergeClips { clips } => {
            let mut by: std::collections::BTreeMap<u64, Vec<Clip>> = Default::default();
            for id in clips {
                let (tid, c) = take(p, *id)?;
                by.entry(tid).or_default().push(c);
            }
            if by.values().all(|v| v.len() < 2) {
                bail!("Pilih dua klip atau lebih di track yang sama");
            }
            let (mut joined, mut left) = (0, vec![]);
            for (tid, mut v) in by {
                v.sort_by_key(|c| c.start);
                let mut out: Vec<Clip> = vec![];
                for mut c in v {
                    if let Some(l) = out.last_mut() {
                        c.start = l.end();
                        if same_piece(l, &c) {
                            let by = l.duration();
                            shift_keys(&mut c, by);
                            for (k, v) in c.keys {
                                l.keys.entry(k).or_default().extend(v);
                            }
                            l.src_out = c.src_out;
                            (l.fade_out, l.video_fade_out, l.anim_out) = (c.fade_out, c.video_fade_out, c.anim_out);
                            joined += 1;
                            continue;
                        }
                    }
                    out.push(c);
                }
                for c in out {
                    left.push(c.id);
                    place(p, c, Some(tid))?;
                }
            }
            Ok(json!({"clips": left, "joined": joined}))
        }
        SplitScreen { clips, layout, gap } => {
            let gap = num(*gap, 0.0, 0.1, "Jarak")?;
            let a = p.ratio.aspect() as f32;
            let cells = layout.cells();
            if clips.len() > cells.len() {
                bail!("Susunan {} hanya untuk {} klip. Pilih susunan yang lebih besar.", layout.label(), cells.len());
            }
            let mut held = vec![];
            for id in clips {
                let c = need(p, *id)?.clone();
                let m = seen(p, &c)?;
                held.push((take(p, *id)?, m.width.max(1) as f32 / m.height.max(1) as f32));
            }
            if held.len() < 2 {
                bail!("Pilih dua klip video atau foto atau lebih");
            }
            let at = held.iter().map(|h| h.0.1.start).min().unwrap();
            let mut last = held[0].0.0;
            for (i, ((tid, mut c), media)) in held.into_iter().enumerate() {
                c.start = at;
                c.transition = None;
                if let Some([x, y, w, h]) = cells.get(i) {
                    // Celah antar-kotak sama lebar ke dua arah.
                    let (w, h) = ((w - gap / a).max(0.02), (h - gap).max(0.02));
                    let want = w * a / h;
                    let cut = |v: f32| ((1.0 - v) / 2.0).clamp(0.0, 0.45);
                    let (cx, cy) = if media > want { (cut(want / media), 0.0) } else { (0.0, cut(media / want)) };
                    c.crop = Crop { left: cx, right: cx, top: cy, bottom: cy };
                    c.transform = Transform { x: x + (w + gap / a) / 2.0 - 0.5, y: y + (h + gap) / 2.0 - 0.5, scale: w.max(h), opacity: c.transform.opacity, flip_h: c.transform.flip_h, flip_v: c.transform.flip_v, rotation: 0.0 };
                    for k in Prop::PLACE {
                        c.keys.remove(&k);
                    }
                }
                last = place(p, c, Some(if i == 0 { tid } else { last }))?;
            }
            Ok(json!({"start": secs(at)}))
        }
        GroupClips { clips } => {
            if clips.len() < 2 {
                bail!("Pilih dua klip atau lebih untuk digabungkan");
            }
            let mut tracks: Vec<Track> = p.tracks.iter().map(|t| Track { clips: vec![], locked: false, ..t.clone() }).collect();
            let mut home = None;
            for id in clips {
                let (tid, c) = take(p, *id)?;
                let i = tracks.iter().position(|t| t.id == tid).unwrap();
                if tracks[i].kind == TrackKind::Video && home.is_none_or(|h| i < h) {
                    home = Some(i);
                }
                tracks[i].clips.push(c);
            }
            let home = home.map(|i| tracks[i].id);
            tracks.retain(|t| !t.clips.is_empty());
            let at = tracks.iter().flat_map(|t| &t.clips).map(|c| c.start).min().unwrap();
            let end = tracks.iter().flat_map(|t| &t.clips).map(|c| c.end()).max().unwrap();
            for t in &mut tracks {
                t.clips.sort_by_key(|c| c.start);
                t.clips.iter_mut().for_each(|c| c.start -= at);
            }
            for c in p.tracks.iter_mut().flat_map(|t| &mut t.clips) {
                if c.follow.is_some_and(|f| clips.contains(&f.clip)) {
                    c.follow = None;
                }
            }
            let id = p.new_id();
            place(p, Clip::new(id, Content::Group(tracks), at, 0, end - at), home)?;
            Ok(json!({"clip": id}))
        }
        Ungroup { clip } => {
            let g = need(p, *clip)?.clone();
            let Content::Group(tracks) = &g.content else { bail!("Klip ini bukan klip gabungan") };
            if !g.speed.is_normal() {
                bail!("Kembalikan kecepatan klip gabungan ke 1x dulu");
            }
            let (_, g2) = take(p, *clip)?;
            debug_assert_eq!(g2.id, g.id);
            let (from, to) = (g.start, g.end());
            let mut out = vec![];
            for t in tracks {
                // Isi satu track tetap bersama di satu track.
                let mut tid = p.tracks.iter().find(|x| x.kind == t.kind && !x.locked && x.clips.iter().all(|c| c.end() <= from || c.start >= to)).map(|x| x.id);
                for c in &t.clips {
                    let mut c = c.clone();
                    c.start += g.start - g.src_in;
                    if c.end() <= from + MIN_CLIP || c.start >= to - MIN_CLIP {
                        continue;
                    }
                    if p.clip(c.id).is_some() {
                        c.id = p.new_id();
                    }
                    let mut id = c.id;
                    let (s, e) = (c.start, c.end());
                    c.start = s;
                    let home = place(p, c, tid)?;
                    tid = Some(home);
                    if s < from - MIN_CLIP {
                        let right = split(p, id, from)?;
                        take(p, id)?;
                        id = right;
                    }
                    if e > to + MIN_CLIP {
                        let right = split(p, id, to)?;
                        take(p, right)?;
                    }
                    out.push(id);
                }
            }
            Ok(json!({"clips": out}))
        }
        RemoveSilence { clip, threshold_db, min_silence, padding } => {
            let c = need(p, *clip)?.clone();
            let m = c.media_id().and_then(|m| p.media(m)).filter(|m| m.has_audio).ok_or_else(|| anyhow!("Klip ini tidak punya suara"))?.clone();
            let pad = time(*padding)?.max(0);
            let gaps = sv.silences(&m, *threshold_db, time(*min_silence)?.max(TPS / 20))?;
            let cuts: Vec<(Ticks, Ticks)> = gaps
                .into_iter()
                .map(|(a, b)| (if a <= c.src_in { c.src_in } else { a + pad }, if b >= c.src_out { c.src_out } else { b - pad }))
                .collect();
            cut_ranges(p, *clip, cuts, "Seluruh klip ini hening; tidak ada yang disisakan")
        }
        CutRanges { clip, ranges } => {
            let v = ranges.iter().map(|(a, b)| Ok((time(*a)?, time(*b)?))).collect::<Result<Vec<_>>>()?;
            cut_ranges(p, *clip, v, "Semua bagian klip ini dipilih; hapus saja klipnya")
        }
        SetClip { clip, set } => {
            patch(p, *clip, set)?;
            Ok(Value::Null)
        }
        SetColorGrade { clip, node, set } => {
            if p.find(*clip).is_some_and(|(t, _)| t.kind != TrackKind::Video) {
                bail!("Koreksi warna hanya untuk klip video, gambar, atau lapisan penyesuaian");
            }
            let c = need(p, *clip)?;
            let mut g = c.grade.clone().unwrap_or_default();
            let n = node.unwrap_or(simpul::POKOK);
            let Some(isi) = simpul::isi_mut(&mut g, n) else { bail!("Node {n} tidak ada di klip {clip}") };
            set.apply(isi)?;
            c.grade = Some(g.sanitized()).filter(|g| !g.is_empty());
            Ok(Value::Null)
        }
        EditNode { clip, action, node, to, name } => {
            if p.find(*clip).is_some_and(|(t, _)| t.kind != TrackKind::Video) {
                bail!("Node warna hanya untuk klip video, gambar, atau lapisan penyesuaian");
            }
            let c = need(p, *clip)?;
            let mut g = c.grade.clone().unwrap_or_default();
            let n = node.unwrap_or(simpul::POKOK);
            let koreksi = simpul::semua(&g).iter().any(|t| t.id == n);
            if !koreksi && !matches!(action, NodeAction::Connect | NodeAction::Disconnect) {
                bail!("Node {n} tidak ada di klip {clip}");
            }
            let mut hasil = n;
            match action {
                NodeAction::AddSerial | NodeAction::AddParallel => hasil = simpul::tambah(&mut g, n, *action == NodeAction::AddParallel)?,
                NodeAction::Delete => {
                    simpul::hapus(&mut g, n)?;
                    hasil = simpul::POKOK;
                }
                NodeAction::On | NodeAction::Off => simpul::matikan(&mut g, n, *action == NodeAction::Off),
                NodeAction::Rename => simpul::namai(&mut g, n, name.as_deref().unwrap_or("")),
                NodeAction::Clear => simpul::kosongkan(&mut g, n),
                NodeAction::Connect | NodeAction::Disconnect => {
                    let Some(ke) = *to else { bail!("Sebutkan `to`, node tujuannya") };
                    if *action == NodeAction::Connect { simpul::sambung(&mut g, n, ke)? } else { simpul::putus(&mut g, n, ke) }
                }
            }
            c.grade = Some(g.sanitized()).filter(|g| !g.is_empty());
            Ok(json!({ "node": hasil }))
        }
        SetText { clip, set } => {
            match &mut need(p, *clip)?.content {
                Content::Text(t) => set.apply(t),
                _ => bail!("Klip {clip} bukan teks"),
            }
            Ok(Value::Null)
        }
        SetTransition { clip, kind, duration } => {
            if p.find(*clip).is_some_and(|(t, _)| t.kind == TrackKind::Audio) {
                bail!("Transisi hanya untuk klip video, gambar, atau teks");
            }
            let c = need(p, *clip)?;
            c.transition = match kind {
                None => None,
                Some(k) => {
                    let d = time(duration.unwrap_or(0.5))?.clamp(TPS / 10, 3 * TPS).min(c.duration());
                    Some(Transition { kind: *k, duration: d })
                }
            };
            Ok(Value::Null)
        }
        SetKeyframe { clip, prop, at, value, ease, bezier } => {
            let bezier = bezier.map(Bezier::sanitized);
            let at = time(*at)?;
            let frame = p.frame_ticks();
            let c = need(p, *clip)?;
            let (lo, hi) = prop.range();
            let v = num(*value, lo, hi, "Nilai keyframe")?;
            let t = (at - c.start).clamp(0, c.duration());
            let keys = c.keys.entry(*prop).or_default();
            match keys.iter_mut().find(|k| (k.t - t).abs() < frame / 2) {
                Some(k) => {
                    k.v = v;
                    (k.ease, k.bezier) = (*ease, bezier);
                }
                None => keys.push(Key { t, v, ease: *ease, bezier }),
            }
            keys.sort_by_key(|k| k.t);
            Ok(Value::Null)
        }
        RemoveKeyframe { clip, prop, at } => {
            let frame = p.frame_ticks();
            let c = need(p, *clip)?;
            match at {
                None => {
                    c.keys.remove(prop);
                }
                Some(at) => {
                    let t = time(*at)? - c.start;
                    if let Some(k) = c.keys.get_mut(prop) {
                        k.retain(|k| (k.t - t).abs() >= frame / 2);
                        if k.is_empty() {
                            c.keys.remove(prop);
                        }
                    }
                }
            }
            Ok(Value::Null)
        }
        AddTracker { clip, name, samples } => {
            let id = p.new_id();
            need(p, *clip)?.trackers.push(Tracker { id, name: name.clone(), samples: samples.clone() });
            Ok(json!({"tracker": id}))
        }
        RemoveTracker { clip, tracker } => {
            need(p, *clip)?.trackers.retain(|t| t.id != *tracker);
            for c in p.tracks.iter_mut().flat_map(|t| &mut t.clips) {
                if c.follow.is_some_and(|f| f.tracker == *tracker) {
                    c.follow = None;
                }
            }
            Ok(Value::Null)
        }
        DetachAudio { clip } => {
            let c = need(p, *clip)?.clone();
            let m = c.media_id().and_then(|m| p.media(m)).ok_or_else(|| anyhow!("Klip ini tidak punya suara"))?;
            if m.kind != MediaKind::Video || !m.has_audio {
                bail!("Klip ini tidak punya suara");
            }
            let id = p.new_id();
            let mut a = Clip::new(id, c.content.clone(), c.start, c.src_in, c.src_out);
            a.speed = c.speed.clone();
            a.keep_pitch = c.keep_pitch;
            a.volume = c.volume;
            a.fade_in = c.fade_in;
            a.fade_out = c.fade_out;
            a.denoise_audio = c.denoise_audio;
            a.sound = c.sound;
            if let Some(k) = c.keys.get(&Prop::Volume) {
                a.keys.insert(Prop::Volume, k.clone());
            }
            let (s, e) = (a.start, a.end());
            let tid = p.tracks.iter().find(|t| t.kind == TrackKind::Audio && !t.locked && free(t, s, e, 0)).map(|t| t.id);
            let tid = tid.unwrap_or_else(|| p.add_track(TrackKind::Audio));
            p.track_mut(tid).unwrap().clips.push(a);
            p.clip_mut(*clip).unwrap().muted = true;
            Ok(json!({"clip": id}))
        }
        AddTrack { kind } => Ok(json!({"track": p.add_track(*kind)})),
        DeleteTrack { track } => {
            if p.track(*track).is_some_and(|t| t.locked) {
                bail!("Track terkunci");
            }
            p.tracks.retain(|t| t.id != *track);
            Ok(Value::Null)
        }
        SetTrack { track, name, muted, hidden, locked } => {
            let t = p.track_mut(*track).ok_or_else(|| anyhow!("Track {track} tidak ditemukan"))?;
            if let Some(v) = name {
                t.name = v.clone();
            }
            t.muted = muted.unwrap_or(t.muted);
            t.hidden = hidden.unwrap_or(t.hidden);
            t.locked = locked.unwrap_or(t.locked);
            Ok(Value::Null)
        }
        SetCanvas { ratio, follow, fps, background, background_blur } => {
            if let Some(v) = background_blur {
                p.background_blur = num(*v, 0.0, 1.0, "Buram latar")?;
            }
            if let Some(f) = fps {
                if !FPS.contains(f) {
                    bail!("FPS harus 24, 25, 30, 50, atau 60");
                }
                p.fps = *f;
            }
            p.ratio = ratio.unwrap_or(p.ratio);
            if ratio.is_some() {
                p.follow = false;
            }
            p.follow = follow.unwrap_or(p.follow);
            p.background = background.unwrap_or(p.background);
            Ok(Value::Null)
        }
        SetOutro { outro } => {
            p.outro = outro.map(|o| o.sanitized());
            Ok(Value::Null)
        }
        AddAdjustment { start, duration, set } => {
            let id = p.new_id();
            let c = Clip::new(id, Content::Adjust, time(*start)?.max(0), 0, time(*duration)?.max(MIN_CLIP));
            // Selalu di track paling atas yang kosong, supaya mengenai semua yang di bawahnya.
            let top = p.tracks.iter().rev().find(|t| t.kind == TrackKind::Video);
            let own = top.filter(|t| !t.locked && free(t, c.start, c.end(), id) && t.clips.iter().all(|c| c.content == Content::Adjust) && !t.clips.is_empty()).map(|t| t.id);
            let tid = own.unwrap_or_else(|| {
                let id = p.add_track(TrackKind::Video);
                p.track_mut(id).unwrap().name = "Penyesuaian".into();
                id
            });
            p.track_mut(tid).unwrap().clips.push(c);
            patch(p, id, set)?;
            Ok(json!({"clip": id, "track": tid}))
        }
        SetKeys { clip, prop, keys, ease } => {
            let mut v = vec![];
            let c = need(p, *clip)?;
            for (at, val) in keys {
                v.push(Key { t: (time(*at)? - c.start).clamp(0, c.duration()), v: num(*val, prop.range().0, prop.range().1, "Nilai keyframe")?, ease: *ease, bezier: None });
            }
            v.sort_by_key(|k| k.t);
            v.dedup_by_key(|k| k.t);
            if v.is_empty() {
                c.keys.remove(prop);
            } else {
                c.keys.insert(*prop, v);
            }
            Ok(Value::Null)
        }
        SetMarkers { at } => {
            p.markers = at.iter().map(|t| time(*t)).collect::<Result<Vec<_>>>()?;
            p.markers.retain(|t| *t >= 0);
            p.markers.sort();
            p.markers.dedup();
            Ok(json!({"count": p.markers.len()}))
        }
        AddBeats { clip } => {
            let c = need(p, *clip)?.clone();
            let m = voiced(p, &c)?;
            let v: Vec<Ticks> = sv.beats(&m)?.into_iter().filter(|t| *t >= c.src_in && *t < c.src_out).map(|t| c.timeline_time(t)).collect();
            if v.is_empty() {
                bail!("Tidak ada ketukan yang jelas di klip ini");
            }
            p.markers.retain(|t| *t < c.start || *t >= c.end());
            p.markers.extend(&v);
            p.markers.sort();
            p.markers.dedup();
            Ok(json!({"count": v.len(), "beats": v.iter().map(|t| (secs(*t) * 1000.0).round() / 1000.0).collect::<Vec<_>>()}))
        }
        CutToBeat { track, min } => {
            if p.markers.is_empty() {
                bail!("Belum ada penanda ketukan");
            }
            let marks = p.markers.clone();
            let min = time(*min)?.max(MIN_CLIP);
            let t = p.track_mut(*track).ok_or_else(|| anyhow!("Track {track} tidak ditemukan"))?;
            if t.locked {
                bail!("Track terkunci");
            }
            t.clips.sort_by_key(|c| c.start);
            let mut at = t.clips.first().map_or(0, |c| c.start);
            let mut hits = 0;
            for c in &mut t.clips {
                c.start = at;
                let end = c.end();
                if let Some(m) = marks.iter().rev().find(|m| **m <= end && **m >= at + min) {
                    let src = c.source_time(*m);
                    if src < c.src_out && src > c.src_in {
                        c.speed = c.speed.split((src - c.src_in) as f64 / c.src_len()).0;
                        c.src_out = src;
                    }
                    hits += 1;
                }
                let d = c.duration();
                (c.fade_in, c.fade_out, c.video_fade_in, c.video_fade_out) = (c.fade_in.min(d), c.fade_out.min(d), c.video_fade_in.min(d), c.video_fade_out.min(d));
                at = c.end();
            }
            Ok(json!({"on_beat": hits, "end": secs(at)}))
        }
        Duck { clip, level } => {
            let level = num(*level, 0.0, 1.0, "Volume")?;
            let music = need(p, *clip)?.clone();
            let mut talk: Vec<(Ticks, Ticks)> = vec![];
            for t in p.tracks.iter().filter(|t| !t.muted && t.kind != TrackKind::Text) {
                for c in t.clips.iter().filter(|c| c.id != music.id && !c.muted && c.volume > 0.0 && c.end() > music.start && c.start < music.end()) {
                    let Ok(m) = voiced(p, c) else { continue };
                    let mut from = c.src_in;
                    for (a, b) in sv.silences(&m, -38.0, TPS / 2)?.into_iter().chain([(c.src_out, i64::MAX)]) {
                        let to = a.min(c.src_out);
                        if to - from > TPS / 8 {
                            talk.push((c.timeline_time(from), c.timeline_time(to)));
                        }
                        from = from.max(b);
                        if from >= c.src_out {
                            break;
                        }
                    }
                }
            }
            talk.sort();
            let mut v: Vec<(Ticks, Ticks)> = vec![];
            for (a, b) in talk {
                match v.last_mut() {
                    Some(l) if a <= l.1 + TPS => l.1 = l.1.max(b),
                    _ => v.push((a, b)),
                }
            }
            if v.is_empty() {
                bail!("Tidak ada ucapan di klip lain");
            }
            let (full, ramp) = (music.volume, TPS * 3 / 10);
            let c = need(p, *clip)?;
            let d = c.duration();
            let mut keys = vec![Key { t: 0, v: full, ease: Ease::Smooth, bezier: None }];
            for (a, b) in &v {
                for (t, v) in [(a - ramp, full), (*a, full * level), (*b, full * level), (b + ramp, full)] {
                    keys.push(Key { t: (t - c.start).clamp(0, d), v, ease: Ease::Smooth, bezier: None });
                }
            }
            keys.sort_by_key(|k| k.t);
            // Di waktu yang sama, nilai terakhir yang berlaku.
            keys.reverse();
            keys.dedup_by_key(|k| k.t);
            keys.reverse();
            c.keys.insert(Prop::Volume, keys);
            Ok(json!({"parts": v.len()}))
        }
        AutoColor { clip } => {
            let c = need(p, *clip)?.clone();
            let m = seen(p, &c)?;
            let v = sv.auto_color(&m, (c.src_in + c.src_out) / 2)?;
            let old = need(p, *clip)?;
            old.color = ColorAdj { sharpen: old.color.sharpen, vignette: old.color.vignette, ..v };
            Ok(serde_json::to_value(v)?)
        }
        MatchColor { clip, reference } => {
            let (a, b) = (need(p, *clip)?.clone(), p.clip(*reference).ok_or_else(|| anyhow!("Klip acuan tidak ditemukan"))?.clone());
            let (ma, mb) = (seen(p, &a)?, seen(p, &b)?);
            let curves = sv.match_color((&ma, (a.src_in + a.src_out) / 2), (&mb, (b.src_in + b.src_out) / 2))?;
            let c = need(p, *clip)?;
            let g = Grade { curves, ..c.grade.clone().unwrap_or_default() }.sanitized();
            c.grade = Some(g);
            Ok(Value::Null)
        }
        SplitScenes { clip } => {
            let c = need(p, *clip)?.clone();
            let m = seen(p, &c)?;
            let mut n = 1;
            let mut tail = *clip;
            for t in sv.scenes(&m)? {
                let at = c.timeline_time(t);
                if t > c.src_in && t < c.src_out && at > c.start + MIN_CLIP * 6 && at < c.end() - MIN_CLIP * 6 {
                    tail = split(p, tail, at)?;
                    n += 1;
                }
            }
            Ok(json!({"parts": n}))
        }
        SyncAudio { clip, reference } => {
            let (a, r) = (need(p, *clip)?.clone(), p.clip(*reference).ok_or_else(|| anyhow!("Klip acuan tidak ditemukan"))?.clone());
            if !a.speed.is_normal() || !r.speed.is_normal() {
                bail!("Kembalikan kecepatan kedua klip ke 1x dulu");
            }
            let off = sv.audio_offset(&voiced(p, &r)?, &voiced(p, &a)?)?;
            // Waktu timeline untuk awal rekaman acuan, lalu untuk awal rekaman klip ini.
            let at = r.start - r.src_in + off + a.src_in;
            let (tid, mut c) = take(p, *clip)?;
            if at < 0 {
                c.src_in -= at;
                if c.src_out - c.src_in < MIN_CLIP {
                    bail!("Kedua rekaman tidak bertemu di timeline");
                }
            }
            c.start = at.max(0);
            place(p, c, Some(tid))?;
            Ok(json!({"offset": secs(off), "start": secs(at.max(0))}))
        }
        ReplaceSource { clip, media, reversed } => {
            need(p, *clip)?;
            let id = add_media(p, media);
            let c = need(p, *clip)?;
            let (a, b) = (c.src_in, c.src_out);
            c.content = Content::Media(id);
            for s in c.trackers.iter_mut().flat_map(|t| &mut t.samples) {
                s.t = if *reversed { b - s.t } else { s.t - a };
            }
            for t in &mut c.trackers {
                t.samples.sort_by_key(|s| s.t);
            }
            c.src_in = 0;
            c.src_out = (b - a).min(media.duration).max(1);
            Ok(json!({"media": id}))
        }
        Freeze { clip, media, at, duration } => {
            let at = time(*at)?;
            let d = time(*duration)?.max(MIN_CLIP);
            let c = need(p, *clip)?.clone();
            let tid = p.find(*clip).unwrap().0.id;
            let mid = add_media(p, media);
            let at = if at <= c.start + MIN_CLIP {
                c.start
            } else if at >= c.end() - MIN_CLIP {
                c.end()
            } else {
                split(p, *clip, at)?;
                at
            };
            ripple_after(p, tid, at, d);
            let id = p.new_id();
            let mut n = Clip { id, content: Content::Media(mid), start: at, src_in: 0, src_out: d, speed: Speed::default(), transition: None, keys: Default::default(), trackers: vec![], fade_in: 0, fade_out: 0, video_fade_in: 0, video_fade_out: 0, stabilize: 0.0, remove_bg: false, bg_blur: 0.0, anim_in: None, anim_out: None, motion_blur: 0.0, figure: Figure { paint: None, ..c.figure.clone() }, ..c.clone() };
            for k in Prop::ALL {
                n.set_base(k, c.value(k, at));
            }
            p.track_mut(tid).unwrap().clips.push(n);
            Ok(json!({"clip": id}))
        }
        Rename { name } => {
            if name.trim().is_empty() {
                bail!("Nama tidak boleh kosong");
            }
            p.name = name.trim().into();
            Ok(Value::Null)
        }
        Batch { commands, atomic, .. } => {
            let mut out = vec![];
            for c in commands {
                let backup = p.clone();
                match run(p, c, sv) {
                    Ok(v) => out.push(json!({"ok": true, "result": v})),
                    Err(e) if *atomic => return Err(e),
                    Err(e) => {
                        *p = backup;
                        out.push(json!({"ok": false, "error": e.to_string()}));
                    }
                }
                tidy(p);
            }
            Ok(Value::Array(out))
        }
    }
}
