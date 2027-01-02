//! Mengubah teks menjadi gambar: garis tepi, bayangan, dan kotak latar.
use crate::media::Frame;
use crate::model::{Bubble, TextStyle, WordFx};
use cosmic_text::{Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// Folder huruf impor; semua penggambar teks ikut membacanya.
static FONTS: RwLock<(Option<PathBuf>, u64)> = RwLock::new((None, 1));
pub fn use_fonts(dir: PathBuf) {
    let mut f = FONTS.write().unwrap();
    if f.0.as_ref() != Some(&dir) {
        *f = (Some(dir), f.1 + 1);
    }
}
/// Salin file huruf milik pengguna ke folder data dan kembalikan nama hurufnya.
pub fn import_font(dir: &Path, f: &Path) -> anyhow::Result<String> {
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(std::fs::read(f)?);
    let name = db.faces().find_map(|f| f.families.first().map(|n| n.0.clone())).ok_or_else(|| anyhow::anyhow!("File ini bukan huruf. Pilih file .ttf atau .otf."))?;
    std::fs::create_dir_all(dir)?;
    let to = dir.join(f.file_name().unwrap_or_default());
    if to != f {
        std::fs::copy(f, &to)?;
    }
    FONTS.write().unwrap().1 += 1;
    Ok(name)
}

pub struct TextRenderer {
    seen: u64,
    fonts: FontSystem,
    swash: SwashCache,
    cache: HashMap<String, (Arc<Frame>, u64)>,
    clock: u64,
}
impl Default for TextRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Skala gambar teks, dibulatkan supaya animasi tidak menggambar ulang tiap frame.
pub fn raster_scale(scale: f32) -> f32 {
    2f32.powf((scale.clamp(0.25, 4.0).log2() * 2.0).ceil() / 2.0)
}

impl TextRenderer {
    pub fn new() -> Self {
        let mut fonts = FontSystem::new();
        crate::sistem::load_fonts(fonts.db_mut());
        // Stiker bentuk memakai ikon Phosphor (MIT) sebagai huruf.
        fonts.db_mut().load_font_data(egui_phosphor::Variant::Fill.font_bytes().to_vec());
        let mut t = TextRenderer { seen: 0, fonts, swash: SwashCache::new(), cache: HashMap::new(), clock: 0 };
        t.refresh();
        t
    }
    /// Baca huruf yang baru diimpor.
    fn refresh(&mut self) {
        let f = FONTS.read().unwrap();
        if f.1 == self.seen {
            return;
        }
        self.seen = f.1;
        if let Some(d) = &f.0 {
            let have: Vec<PathBuf> = self.fonts.db().faces().filter_map(|f| match &f.source {
                cosmic_text::fontdb::Source::File(p) | cosmic_text::fontdb::Source::SharedFile(p, _) => Some(p.clone()),
                _ => None,
            }).collect();
            for p in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !have.contains(p)) {
                let _ = self.fonts.db_mut().load_font_file(p);
            }
        }
        self.cache.clear();
    }
    pub fn families(&mut self) -> Vec<String> {
        self.refresh();
        let mut v: Vec<String> = self.fonts.db().faces().filter_map(|f| f.families.first().map(|n| n.0.clone())).filter(|n| !n.starts_with('@')).collect();
        v.sort();
        v.dedup();
        v
    }
    /// Ukur lebar dan tinggi kotak teks (piksel) pada kanvas `cw`x`ch` tanpa merasterisasi piksel.
    pub fn measure(&mut self, s: &TextStyle, cw: u32, ch: u32) -> (f32, f32) {
        self.refresh();
        let em = (s.size * cw.min(ch) as f32).clamp(4.0, 1200.0);
        let maxw = (cw as f32 * 0.9).min(8000.0);
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(em, em * 1.25));
        b.set_size(Some(maxw), None);
        let attrs = Attrs::new()
            .family(Family::Name(crate::sistem::font(&s.font)))
            .weight(if s.bold { Weight::BOLD } else { Weight::NORMAL })
            .style(if s.italic { Style::Italic } else { Style::Normal })
            .letter_spacing(s.spacing);
        let align = [Align::Left, Align::Center, Align::Right][s.align.min(2) as usize];
        let upper;
        let text = if s.text.is_empty() {
            " "
        } else if s.upper {
            upper = s.text.to_uppercase();
            &upper
        } else {
            &s.text
        };
        b.set_text(text, &attrs, Shaping::Advanced, Some(align));
        b.shape_until_scroll(&mut self.fonts, false);
        let (mut x0, mut x1, mut h) = (f32::MAX, 0f32, 0f32);
        for r in b.layout_runs() {
            for g in r.glyphs {
                x0 = x0.min(g.x);
                x1 = x1.max(g.x + g.w);
            }
            h = h.max(r.line_top + r.line_height);
        }
        let tw = if x1 > x0 { x1 - x0 } else { 2.0 };
        let th = h.max(em * 1.25);
        (tw, th)
    }
    /// Gambar teks untuk kanvas `cw`x`ch`; resolusi mengikuti skala agar tetap tajam.
    /// `reveal`: bagian yang sudah diketik; `progress`: posisi di dalam klip untuk kata yang disorot.
    pub fn render(&mut self, s: &TextStyle, cw: u32, ch: u32, scale: f32, reveal: f32, progress: f32) -> Arc<Frame> {
        self.refresh();
        let k = raster_scale(scale);
        let shown = if reveal >= 1.0 { usize::MAX } else { (s.text.chars().count() as f32 * reveal.max(0.0)) as usize };
        let mut big;
        let mut s = s;
        if s.upper {
            big = s.clone();
            big.text = s.text.to_uppercase();
            s = &big;
        }
        let mut word = Word::default();
        if let Some(c) = s.highlight {
            let (at, part) = spoken(&s.text, progress);
            word = Word { at, step: 0, color: c, fx: s.word };
            match s.word {
                // Kata membesar lalu mengendap; cukup beberapa langkah supaya tidak digambar ulang tiap frame.
                WordFx::Pop | WordFx::Box => word.step = ((part * 12.0) as usize).min(4),
                WordFx::Karaoke => word.step = (s.text[word.at.clone()].chars().count() as f32 * part).ceil() as usize,
                WordFx::Single => {
                    big = TextStyle { text: s.text[word.at.clone()].to_string(), ..s.clone() };
                    word.at = 0..big.text.len();
                    word.step = ((part * 12.0) as usize).min(4);
                    s = &big;
                }
                _ => {}
            }
        }
        let key = format!("{cw}x{ch}|{k}|{shown}|{word:?}|{s:?}");
        self.clock += 1;
        if let Some(e) = self.cache.get_mut(&key) {
            e.1 = self.clock;
            return e.0.clone();
        }
        let f = Arc::new(self.draw(s, cw, ch, k, shown, word));
        self.cache.insert(key, (f.clone(), self.clock));
        if self.cache.len() > 64 {
            let min = self.clock.saturating_sub(40);
            self.cache.retain(|_, e| e.1 > min);
        }
        f
    }
    fn draw(&mut self, s: &TextStyle, cw: u32, ch: u32, k: f32, shown: usize, word: Word) -> Frame {
        // Relatif ke sisi pendek supaya pas di 9:16 maupun 16:9.
        let em = (s.size * cw.min(ch) as f32 * k).clamp(4.0, 1200.0);
        let maxw = (cw as f32 * 0.9 * k).min(8000.0);
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(em, em * 1.25));
        b.set_size(Some(maxw), None);
        let attrs = Attrs::new()
            .family(Family::Name(crate::sistem::font(&s.font)))
            .weight(if s.bold { Weight::BOLD } else { Weight::NORMAL })
            .style(if s.italic { Style::Italic } else { Style::Normal })
            .letter_spacing(s.spacing);
        let align = [Align::Left, Align::Center, Align::Right][s.align.min(2) as usize];
        let text = if s.text.is_empty() { " " } else { &s.text };
        b.set_text(text, &attrs, Shaping::Advanced, Some(align));
        b.shape_until_scroll(&mut self.fonts, false);
        let (mut x0, mut x1, mut h) = (f32::MAX, 0f32, 0f32);
        for r in b.layout_runs() {
            for g in r.glyphs {
                x0 = x0.min(g.x);
                x1 = x1.max(g.x + g.w);
            }
            h = h.max(r.line_top + r.line_height);
        }
        if x1 <= x0 {
            (x0, x1) = (0.0, 2.0);
        }
        let outline = (s.outline * em).round();
        let shadow = if s.shadow { (em * 0.05).max(1.0) } else { 0.0 };
        let halo = if s.glow.is_some() { em * 0.22 } else { 0.0 };
        let glowing = s.highlight.is_some() && word.fx == WordFx::Glow;
        let room = if s.background { 0.32 } else if s.highlight.is_some() && matches!(word.fx, WordFx::Box | WordFx::Pop | WordFx::Single) { 0.3 } else { 0.12 };
        let halo = if glowing { halo.max(em * 0.22) } else { halo };
        let pad = (outline + shadow * 3.0 + halo * 1.4 + em * room).ceil();
        let (tw, th) = (x1 - x0, h);
        // Balon bicara butuh ruang untuk lengkung dan ekornya.
        let shape = s.bubble.map(|b| Balloon::new(b, tw, th, em));
        let (px, py, foot) = shape.as_ref().map_or((pad, pad, 0.0), |b| (b.half.0 - tw / 2.0 + em * 0.12, b.half.1 - th / 2.0 + em * 0.12, b.foot));
        let (px, py) = (px.max(pad).ceil(), py.max(pad).ceil());
        let (w, h) = ((tw + px * 2.0).ceil().max(2.0) as usize, (th + py * 2.0 + foot).ceil().clamp(2.0, 8000.0) as usize);
        let (ox, oy) = ((px - x0) as i32, py as i32);
        let mid = (px + tw / 2.0, py + th / 2.0);

        // Huruf digambar dulu; emoji berwarna mempertahankan warnanya.
        let f = |c: [u8; 3]| c.map(|v| v as f32 / 255.0);
        let mut ink = vec![[0f32; 4]; w * h];
        let col = Color::rgb(s.color[0], s.color[1], s.color[2]);
        // Awal tiap baris (byte) dan byte terakhir yang sudah diketik.
        let mut starts = vec![0usize];
        starts.extend(text.char_indices().filter(|c| c.1 == '\n').map(|c| c.0 + 1));
        let limit = text.char_indices().nth(shown).map_or(usize::MAX, |c| c.0);
        let pop = [1.06, 1.24, 1.3, 1.22, 1.16][word.step.min(4)];
        // Kotak tiap baris yang memuat kata yang ditonjolkan: tengah, setengah ukuran, lengkung.
        let mut marks: Vec<[f32; 5]> = vec![];
        let mut middle = HashMap::new();
        for r in b.layout_runs() {
            let from = starts.get(r.line_i).copied().unwrap_or(0);
            let v: Vec<_> = r.glyphs.iter().filter(|g| s.highlight.is_some() && word.at.contains(&(from + g.start))).collect();
            let (Some(a), Some(z)) = (v.iter().map(|g| g.x).reduce(f32::min), v.iter().map(|g| g.x + g.w).reduce(f32::max)) else { continue };
            let (cx, half) = ((a + z) / 2.0, (z - a) / 2.0);
            middle.insert(r.line_y.to_bits(), (cx, r.line_y - em * 0.35));
            let grow = [0.86, 0.96, 1.03, 1.0, 1.0][word.step.min(4)];
            match word.fx {
                WordFx::Box => marks.push([cx + ox as f32, r.line_y - em * 0.34 + oy as f32, (half + em * 0.02) * grow, em * 0.42 * grow, em * 0.13]),
                WordFx::Underline => marks.push([cx + ox as f32, r.line_y + em * 0.17 + oy as f32, half - em * 0.02, em * 0.02, em * 0.035]),
                _ => {}
            }
        }
        let big = matches!(word.fx, WordFx::Pop | WordFx::Single) && s.highlight.is_some();
        let runs: Vec<_> = b
            .layout_runs()
            .flat_map(|r| {
                let from = starts.get(r.line_i).copied().unwrap_or(0);
                let c = middle.get(&r.line_y.to_bits()).copied();
                r.glyphs
                    .iter()
                    .map(|g| {
                        let ph = match c {
                            // Diperbesar dari tengah katanya sendiri.
                            Some((cx, cy)) if big && word.at.contains(&(from + g.start)) => g.physical((cx * (1.0 - pop), cy + (r.line_y - cy) * pop), pop),
                            _ => g.physical((0.0, r.line_y), 1.0),
                        };
                        (ph, r.line_i, g.start, r.line_top, r.line_height)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        // Kata yang menyala berinti hampir putih supaya tetap terbaca di atas cahayanya.
        let core = if glowing { word.color.map(|v| 255 - (255 - v) / 6) } else { word.color };
        let lit = Color::rgb(core[0], core[1], core[2]);
        // Batas huruf yang sudah dinyanyikan.
        let sung = text[word.at.clone()].char_indices().nth(word.step).map_or(word.at.end, |c| word.at.start + c.0);
        let mut own = if glowing { vec![0f32; w * h] } else { vec![] };
        for (g, line, at, top, tall) in runs {
            let at = at + starts.get(line).copied().unwrap_or(0);
            if at >= limit {
                continue;
            }
            let here = s.highlight.is_some() && word.at.contains(&at);
            let mut thin = 1.0;
            let col = match word.fx {
                _ if s.highlight.is_none() => col,
                WordFx::Color | WordFx::Pop | WordFx::Glow | WordFx::Dim | WordFx::Single if here => lit,
                WordFx::Karaoke if at < sung => lit,
                WordFx::Reveal if here => lit,
                WordFx::Reveal if at >= word.at.end => continue,
                WordFx::Dim => {
                    thin = 0.42;
                    col
                }
                _ => col,
            };
            self.swash.with_pixels(&mut self.fonts, g.cache_key, col, |x, y, c| {
                let a = c.a() as f32 / 255.0 * thin;
                let (px, py) = (x + g.x + ox, y + g.y + oy);
                if a <= 0.0 || px < 0 || py < 0 || px as usize >= w || py as usize >= h {
                    return;
                }
                let mut v = [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0);
                if let Some(e) = s.gradient
                    && (c.r(), c.g(), c.b()) == (col.r(), col.g(), col.b())
                {
                    let k = (((py - oy) as f32 - top - tall * 0.2) / (tall * 0.65)).clamp(0.0, 1.0);
                    for i in 0..3 {
                        v[i] += (e[i] as f32 / 255.0 - v[i]) * k;
                    }
                }
                let d = &mut ink[py as usize * w + px as usize];
                for i in 0..3 {
                    d[i] = v[i] * a + d[i] * (1.0 - a);
                }
                d[3] = a + d[3] * (1.0 - a);
                if glowing && here {
                    own[py as usize * w + px as usize] = a;
                }
            });
        }
        let alpha: Vec<f32> = ink.iter().map(|p| p[3]).collect();
        let edge = if outline >= 1.0 { dilate(&alpha, w, h, outline) } else { alpha };
        let shade = if s.shadow { blur(&edge, w, h, (shadow * 0.8).ceil() as usize) } else { vec![] };
        let own = if glowing { blur(&dilate(&own, w, h, em * 0.05), w, h, (halo * 0.4).ceil() as usize) } else { own };
        let glow = s.glow.map(|c| (f(c), blur(&dilate(&edge, w, h, em * 0.04), w, h, (halo * 0.4).ceil() as usize)));
        let mut out = vec![0u8; w * h * 4];
        let (bgc, oc) = (f(s.background_color), f(s.outline_color));
        let radius = em * 0.2;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let mut p = [0f32; 4];
                let mut over = |c: [f32; 3], a: f32| {
                    for j in 0..3 {
                        p[j] = c[j] * a + p[j] * (1.0 - a);
                    }
                    p[3] = a + p[3] * (1.0 - a);
                };
                if let Some(b) = &shape {
                    let (d, line) = b.at(x as f32 + 0.5 - mid.0, y as f32 + 0.5 - mid.1);
                    let edge = if s.outline > 0.0 { oc } else { bgc.map(|v| v * 0.72) };
                    over(edge, (0.5 - d).clamp(0.0, 1.0) * s.background_opacity.max(line));
                    let inner = (0.5 - d - em * 0.045).clamp(0.0, 1.0);
                    over(bgc, if line > 0.0 { inner * s.background_opacity } else { inner });
                } else if s.background {
                    let qx = ((x as f32 + 0.5 - w as f32 / 2.0).abs() - w as f32 / 2.0 + radius).max(0.0);
                    let qy = ((y as f32 + 0.5 - h as f32 / 2.0).abs() - h as f32 / 2.0 + radius).max(0.0);
                    over(bgc, (radius - (qx * qx + qy * qy).sqrt() + 0.5).clamp(0.0, 1.0) * s.background_opacity);
                }
                for r in &marks {
                    let (qx, qy) = ((x as f32 + 0.5 - r[0]).abs() - r[2], (y as f32 + 0.5 - r[1]).abs() - r[3]);
                    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r[4];
                    over(f(word.color), (0.5 - d).clamp(0.0, 1.0));
                }
                if s.shadow {
                    let o = shadow as usize;
                    if x >= o && y >= o {
                        over([0.0; 3], shade[(y - o) * w + x - o] * 0.65);
                    }
                }
                if let Some((c, g)) = &glow {
                    over(*c, (g[i] * 1.5).min(1.0));
                }
                if glowing {
                    over(f(word.color), (own[i] * 1.5).min(0.9));
                }
                if outline >= 1.0 {
                    over(oc, edge[i]);
                }
                let g = ink[i];
                for j in 0..4 {
                    let v = g[j] + p[j] * (1.0 - g[3]);
                    out[i * 4 + j] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            }
        }
        Frame::new(w as u32, h as u32, out)
    }
}

/// Bentuk balon di belakang teks; semua ukuran dalam piksel dari tengah teks.
struct Balloon {
    kind: Bubble,
    /// Setengah lebar dan tinggi badan balon.
    half: (f32, f32),
    /// Tinggi ekor di bawahnya.
    foot: f32,
    em: f32,
}
impl Balloon {
    fn new(kind: Bubble, tw: f32, th: f32, em: f32) -> Balloon {
        let (a, b) = (tw / 2.0, th / 2.0);
        // Elips yang memuat seluruh kotak teks: diperbesar akar dua, sedikit lebih kecil untuk sudut kosong huruf.
        let half = match kind {
            Bubble::Round | Bubble::Whisper => (a + em * 0.55, b + em * 0.3),
            Bubble::Box => (a + em * 0.4, b + em * 0.26),
            Bubble::Oval => (a * 1.3 + em * 0.25, b * 1.36 + em * 0.1),
            Bubble::Think => (a * 1.36 + em * 0.45, b * 1.45 + em * 0.3),
            Bubble::Shout => (a * 1.55 + em * 0.7, b * 1.7 + em * 0.55),
            Bubble::Note => (a + em * 0.5, b + em * 0.45),
            Bubble::Tag => (a + em * 0.95, b + em * 0.22),
        };
        let foot = match kind {
            Bubble::Shout | Bubble::Note | Bubble::Tag => 0.0,
            _ => em * 0.62,
        };
        Balloon { kind, half, foot, em }
    }
    /// Jarak ke tepi (negatif = di dalam), dan apakah garis tepinya digambar terpisah.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let ((a, b), em) = (self.half, self.em);
        let rect = |a: f32, b: f32, r: f32| {
            let (qx, qy) = (x.abs() - a + r, y.abs() - b + r);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        };
        let oval = |a: f32, b: f32| {
            let (k, g) = ((x / a).hypot(y / b), (x / (a * a)).hypot(y / (b * b)));
            if g < 1e-6 { -a.min(b) } else { k * (k - 1.0) / g }
        };
        let circle = |cx: f32, cy: f32, r: f32| (x - cx).hypot(y - cy) - r;
        // Ekor meruncing ke kiri bawah.
        let tail = || {
            let t = (y - b * 0.7) / (b * 0.3 + self.foot);
            if !(0.0..=1.0).contains(&t) {
                return f32::MAX;
            }
            (x + a * 0.42 + em * 0.35 * t).abs() - em * 0.3 * (1.0 - t)
        };
        let angle = (y / b).atan2(x / a);
        match self.kind {
            Bubble::Round => (rect(a, b, b.min(em * 0.75)).min(tail()), 0.0),
            Bubble::Box => (rect(a, b, em * 0.1).min(tail()), 0.0),
            Bubble::Oval => (oval(a, b).min(tail()), 0.0),
            Bubble::Think => {
                // Tepi awan dari lengkungan-lengkungan kecil.
                let n = ((a + b) / (em * 0.55)).round().clamp(7.0, 26.0);
                let k = 0.9 + 0.1 * (angle * n / 2.0).sin().abs();
                (oval(a * k, b * k).min(circle(-a * 0.5, b + em * 0.12, em * 0.2)).min(circle(-a * 0.5 - em * 0.36, b + em * 0.44, em * 0.12)), 0.0)
            }
            Bubble::Shout => {
                let n = ((a + b) / (em * 0.7)).round().clamp(9.0, 24.0);
                let t = (angle / std::f32::consts::TAU * n).rem_euclid(1.0);
                let k = 0.74 + 0.26 * (1.0 - (t * 2.0 - 1.0).abs());
                (oval(a * k, b * k), 0.0)
            }
            Bubble::Whisper => {
                let d = rect(a, b, b.min(em * 0.75)).min(tail());
                // Garis putus-putus.
                let on = (angle * (a + b) / (em * 0.42)).sin() > -0.2;
                (d, if on { 1.0 } else { 0.001 })
            }
            Bubble::Note => {
                let d = rect(a, b, em * 0.04);
                // Sudut kanan bawah terlipat.
                (d.max((x - a + y - b + em * 0.5) * 0.707), 0.0)
            }
            Bubble::Tag => {
                let d = rect(a, b, em * 0.1);
                let nose = (-x - a + y.abs() * 0.62) * 0.85;
                (d.max(nose).max(-circle(-a + em * 0.55, 0.0, em * 0.11)), 0.0)
            }
        }
    }
}

/// Kata yang sedang ditonjolkan.
#[derive(Clone, Debug, Default)]
struct Word {
    at: std::ops::Range<usize>,
    /// Langkah gerak, atau jumlah huruf yang sudah dinyanyikan.
    step: usize,
    color: [u8; 3],
    fx: WordFx,
}

/// Rentang byte kata yang sedang diucapkan dan kemajuannya (0..1); panjang kata menentukan lamanya.
pub fn spoken(text: &str, progress: f32) -> (std::ops::Range<usize>, f32) {
    let mut words = vec![];
    let mut from = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_whitespace(), from) {
            (false, None) => from = Some(i),
            (true, Some(a)) => {
                words.push(a..i);
                from = None;
            }
            _ => {}
        }
    }
    let weight = |r: &std::ops::Range<usize>| text[r.clone()].chars().count() as f32 + 2.0;
    let total: f32 = words.iter().map(weight).sum();
    let mut acc = 0.0;
    for w in &words {
        let part = weight(w) / total;
        if progress < acc + part {
            return (w.clone(), ((progress - acc) / part).clamp(0.0, 1.0));
        }
        acc += part;
    }
    (words.last().cloned().unwrap_or(0..0), 1.0)
}

/// Pelebaran bulat memakai transformasi jarak kuadrat (Felzenszwalb).
fn dilate(a: &[f32], w: usize, h: usize, r: f32) -> Vec<f32> {
    const FAR: f32 = 1e10;
    let mut d: Vec<f32> = a.iter().map(|v| if *v > 0.5 { 0.0 } else { FAR }).collect();
    let pass = |f: &[f32]| -> Vec<f32> {
        let n = f.len();
        let (mut v, mut z) = (vec![0usize; n], vec![0f32; n + 1]);
        let mut k = 0;
        (z[0], z[1]) = (-FAR, FAR);
        let s = |q: usize, p: usize| ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * (q as f32 - p as f32));
        for q in 1..n {
            let mut x = s(q, v[k]);
            while x <= z[k] && k > 0 {
                k -= 1;
                x = s(q, v[k]);
            }
            if x > z[k] {
                k += 1;
            }
            v[k] = q;
            z[k] = x;
            z[k + 1] = FAR;
        }
        let mut k = 0;
        (0..n)
            .map(|q| {
                while z[k + 1] < q as f32 {
                    k += 1;
                }
                let dx = q as f32 - v[k] as f32;
                dx * dx + f[v[k]]
            })
            .collect()
    };
    for y in 0..h {
        let r = pass(&d[y * w..(y + 1) * w]);
        d[y * w..(y + 1) * w].copy_from_slice(&r);
    }
    for x in 0..w {
        let c: Vec<f32> = (0..h).map(|y| d[y * w + x]).collect();
        for (y, v) in pass(&c).into_iter().enumerate() {
            d[y * w + x] = v;
        }
    }
    d.iter().zip(a).map(|(d, a)| (r + 0.5 - d.sqrt()).clamp(0.0, 1.0).max(*a)).collect()
}

fn blur(a: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut s = a.to_vec();
    let n = (2 * r + 1) as f32;
    for _ in 0..2 {
        for (len, count, step, stride) in [(w, h, 1, w), (h, w, w, 1)] {
            for l in 0..count {
                let at = |i: usize| l * stride + i * step;
                let line: Vec<f32> = (0..len).map(|i| s[at(i)]).collect();
                let mut sum: f32 = line.iter().take(r + 1).sum();
                for i in 0..len {
                    s[at(i)] = (sum / n).max(0.0);
                    sum += line.get(i + r + 1).copied().unwrap_or(0.0) - if i >= r { line[i - r] } else { 0.0 };
                }
            }
        }
    }
    s
}
