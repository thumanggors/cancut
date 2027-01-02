//! Berkas takarir: baca dan tulis SRT, VTT, ASS/SSA, LRC, dan TXT berwaktu; cari teks; dan temukan kata pengisi.
use crate::commands::{MIN_CLIP, StyledSubtitle};
use crate::media::Pcm;
use crate::model::*;
use anyhow::{Result, bail};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub type Line = (Ticks, Ticks, String);

/// Baca file teks apa pun: UTF-8, UTF-16, atau huruf Windows lama.
pub fn decode(b: &[u8]) -> String {
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    match b {
        [0xFF, 0xFE, r @ ..] => wide(r, u16::from_le_bytes),
        [0xFE, 0xFF, r @ ..] => wide(r, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        _ => String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|c| *c as char).collect()),
    }
}

/// Satu jalur subtitle di dalam file video (MKV, MP4, WebM).
#[derive(Clone, PartialEq, Debug)]
pub struct Jalur {
    /// Urutan di antara jalur subtitle, mulai dari 0.
    pub ke: usize,
    bahasa: String,
    judul: String,
    /// Salah = subtitle berupa gambar (PGS, DVD), yang tidak bisa menjadi teks.
    pub teks: bool,
}
impl Jalur {
    pub fn label(&self) -> String {
        let b = match self.bahasa.as_str() {
            "ind" | "id" => "Indonesia",
            "eng" | "en" => "Inggris",
            "jpn" | "ja" => "Jepang",
            "kor" | "ko" => "Korea",
            "chi" | "zho" | "zh" => "Mandarin",
            "may" | "msa" | "ms" => "Melayu",
            "ara" | "ar" => "Arab",
            "" | "und" => "",
            b => b,
        };
        let v: Vec<&str> = [b, &self.judul].into_iter().filter(|s| !s.is_empty()).collect();
        format!("{}. {}", self.ke + 1, if v.is_empty() { "Subtitle".into() } else { v.join(" · ") })
    }
}
/// Jalur subtitle di dalam sebuah video. Kosong bila tidak ada.
pub fn dalam(video: &Path) -> Result<Vec<Jalur>> {
    let o = crate::media::tool("ffprobe")?.args(["-v", "error", "-select_streams", "s", "-show_streams", "-of", "json"]).arg(video).output()?;
    if !o.status.success() {
        bail!("Subtitle di video ini tidak bisa dibaca");
    }
    let j: serde_json::Value = serde_json::from_slice(&o.stdout)?;
    let isi = |s: &serde_json::Value, k: &str| s["tags"][k].as_str().unwrap_or("").trim().to_string();
    let gambar = ["hdmv_pgs_subtitle", "dvd_subtitle", "dvb_subtitle", "xsub"];
    Ok(j["streams"].as_array().into_iter().flatten().enumerate().map(|(ke, s)| Jalur { ke, bahasa: isi(s, "language").to_lowercase(), judul: isi(s, "title"), teks: !gambar.contains(&s["codec_name"].as_str().unwrap_or("")) }).collect())
}
/// Isi satu jalur subtitle teks. Seluruh video harus dibaca, jadi file besar perlu waktu.
pub fn ambil(video: &Path, ke: usize, batal: &AtomicBool) -> Result<Vec<Line>> {
    let mut c = crate::media::tool("ffmpeg")?;
    crate::media::background(&mut c).args(["-v", "error", "-i"]).arg(video).args(["-map", &format!("0:s:{ke}"), "-c:s", "srt", "-f", "srt", "-"]);
    let mut b = vec![];
    crate::media::run_stream(c, batal, |x| {
        b.extend_from_slice(x);
        Ok(())
    })?;
    if b.is_empty() {
        bail!("Subtitle ini kosong");
    }
    read(&decode(&b))
}
/// Pindahkan waktu subtitle video ke timeline, untuk klip-klip dari video itu. Yang terpotong tidak ikut.
pub fn ke_timeline(v: &[Line], clips: &[&Clip]) -> Vec<Line> {
    let mut o: Vec<Line> = vec![];
    for c in clips {
        for (s, e, t) in v {
            let mid = (s + e) / 2;
            if mid >= c.src_in && mid < c.src_out {
                let a = c.timeline_time((*s).max(c.src_in));
                o.push((a, c.timeline_time((*e).min(c.src_out)).max(a + MIN_CLIP), t.clone()));
            }
        }
    }
    o.sort_by_key(|x| x.0);
    o
}

/// Waktu di awal `s`: 1:02, 00:01:02,500, 01:02.50, atau 00:01:02:15 (frame). Mengembalikan sisa teksnya.
fn stamp(s: &str) -> Option<(f64, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit() && !matches!(c, ':' | '.' | ',' | ';')).unwrap_or(s.len());
    let t = s[..end].trim_end_matches([':', '.', ',', ';']);
    let rest = &s[t.len()..];
    let (whole, frac) = match t.rfind(['.', ',']) {
        Some(i) => (&t[..i], &t[i + 1..]),
        None => (t, ""),
    };
    let p: Vec<f64> = whole.split([':', ';']).map(|v| v.parse::<u32>().ok().map(f64::from)).collect::<Option<_>>()?;
    let sec = match p[..] {
        [m, s] => m * 60.0 + s,
        [h, m, s] => h * 3600.0 + m * 60.0 + s,
        // Empat angka: yang terakhir nomor frame.
        [h, m, s, f] => h * 3600.0 + m * 60.0 + s + f / 30.0,
        _ => return None,
    };
    let frac = if frac.is_empty() { 0.0 } else { frac.parse::<f64>().ok()? / 10f64.powi(frac.len() as i32) };
    Some((sec + frac, rest))
}
/// Baris yang dimulai dengan waktu: (mulai, selesai bila ditulis, teks sesudahnya).
fn cue(l: &str) -> Option<(f64, Option<f64>, &str)> {
    let l = l.trim();
    let open = l.trim_start_matches(['[', '(', '<']);
    let (a, r) = stamp(open)?;
    let r = r.trim_start();
    let two = ["-->", "->", "–", "—", "-", "~"].iter().find_map(|s| r.strip_prefix(s)).and_then(|r| stamp(r.trim_start_matches([' ', '[', '('])));
    let (b, r) = two.map_or((None, r), |(b, r)| (Some(b), r));
    let mut r = r.trim_start_matches([']', ')', '>', ' ', '\t']);
    // Pemisah sesudah waktu tunggal: "0:05 - Halo".
    if b.is_none() {
        r = r.trim_start_matches(['-', '–', '|', ':', ' ', '\t']);
    }
    Some((a, b, r))
}
/// Buang penanda gaya seperti <i> dan {\an8}.
fn plain(s: &str) -> String {
    let (mut o, mut deep) = (String::new(), 0);
    for c in s.chars() {
        match c {
            '<' | '{' => deep += 1,
            '>' | '}' if deep > 0 => deep -= 1,
            _ if deep == 0 => o.push(c),
            _ => {}
        }
    }
    o.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").trim().to_string()
}

/// Isi SRT, VTT, ASS/SSA, LRC, atau TXT yang tiap barisnya diawali waktu.
pub fn read(s: &str) -> Result<Vec<Line>> {
    if is_ass(s) {
        let ass = read_ass(s, (1920, 1080))?;
        return Ok(ass.cues.into_iter().map(|c| (c.start, c.end, c.style.text)).collect());
    }
    let lines: Vec<&str> = s.lines().map(str::trim_end).collect();
    let mut v: Vec<(f64, Option<f64>, String)> = vec![];
    // Dalam SRT dan VTT, baris kosong menutup sebuah takarir.
    let mut open = false;
    let arrows = lines.iter().any(|l| l.contains("-->"));
    for (i, l) in lines.iter().enumerate() {
        if arrows && !l.contains("-->") {
            let number = l.trim().parse::<u32>().is_ok() && lines.get(i + 1).is_some_and(|n| n.contains("-->"));
            if l.trim().is_empty() {
                open = false;
            } else if open && !number {
                add(&mut v.last_mut().unwrap().2, l);
            }
            continue;
        }
        if let Some((a, b, r)) = cue(l) {
            // Pengaturan posisi VTT di belakang waktu bukan bagian dari teks.
            v.push((a, b, if arrows { String::new() } else { plain(r) }));
            open = true;
        } else if open {
            add(&mut v.last_mut().unwrap().2, l);
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let next: Vec<Option<f64>> = (0..v.len()).map(|i| v[i + 1..].iter().map(|n| n.0).find(|t| *t > v[i].0)).collect();
    let out: Vec<Line> = v
        .into_iter()
        .zip(next)
        .filter(|(x, _)| !x.2.trim().is_empty())
        .map(|((a, b, t), n)| {
            // Tanpa waktu selesai: sampai baris berikutnya, paling lama enam detik.
            let end = b.filter(|b| *b > a).unwrap_or_else(|| n.unwrap_or(a + 3.0).min(a + 6.0));
            (ticks(a), ticks(end), t.trim().to_string())
        })
        .collect();
    if out.is_empty() {
        bail!("Tidak ada baris berwaktu di file ini. Contoh isi TXT: 00:05 Halo semuanya");
    }
    Ok(out)
}
fn add(t: &mut String, l: &str) {
    let l = plain(l);
    if !l.is_empty() {
        if !t.is_empty() {
            t.push('\n');
        }
        t.push_str(&l);
    }
}

// ---------- ASS / SSA ----------

/// Satu baris subtitle dari file `.ass` atau `.ssa` beserta gaya dan posisinya.
#[derive(Clone, Debug, PartialEq)]
pub struct AssCue {
    pub start: Ticks,
    pub end: Ticks,
    pub style: TextStyle,
    pub x: f32,
    pub y: f32,
    pub opacity: f32,
    pub fade_in: Ticks,
    pub fade_out: Ticks,
    pub layer: i32,
}

/// Hasil impor `.ass` / `.ssa`, termasuk daftar huruf yang dipakai dan tag yang belum didukung.
#[derive(Clone, Debug, PartialEq)]
pub struct AssImport {
    pub cues: Vec<AssCue>,
    pub fonts: Vec<String>,
    pub unsupported: Vec<String>,
}
impl AssImport {
    pub fn to_styled_subtitles(&self) -> Vec<StyledSubtitle> {
        self.cues
            .iter()
            .map(|c| StyledSubtitle {
                start: secs(c.start),
                end: secs(c.end),
                style: c.style.clone(),
                x: c.x,
                y: c.y,
                opacity: c.opacity,
                fade_in: secs(c.fade_in),
                fade_out: secs(c.fade_out),
                layer: c.layer,
            })
            .collect()
    }
}

fn is_ass_dialogue_line(t: &str) -> bool {
    let Some(rest) = t.get(..9).filter(|p| p.eq_ignore_ascii_case("dialogue:")).map(|_| &t[9..]) else {
        return false;
    };
    let mut parts = rest.splitn(10, ',');
    let Some(_layer) = parts.next() else { return false };
    let Some(start) = parts.next() else { return false };
    let Some(end) = parts.next() else { return false };
    // Baris Dialogue ASS/SSA selalu punya 10 kolom (9 koma) dan kolom 2-3 berupa waktu valid.
    parts.count() >= 7 && ass_time(start).is_some() && ass_time(end).is_some()
}

/// Benar bila isi teks adalah berkas SubStation Alpha (`.ass` / `.ssa`).
pub fn is_ass(s: &str) -> bool {
    s.lines().take(200).any(|l| {
        let t = l.trim();
        t.eq_ignore_ascii_case("[Script Info]")
            || t.eq_ignore_ascii_case("[V4+ Styles]")
            || t.eq_ignore_ascii_case("[V4 Styles]")
            || t.eq_ignore_ascii_case("[Events]")
            || is_ass_dialogue_line(t)
    })
}

#[derive(Clone, Debug)]
struct AssStyle {
    font: String,
    fontsize: f32,
    primary_color: [u8; 3],
    primary_opacity: f32,
    outline_color: [u8; 3],
    outline_opacity: f32,
    back_color: [u8; 3],
    back_opacity: f32,
    bold: bool,
    italic: bool,
    spacing: f32,
    border_style: u8,
    outline: f32,
    shadow: f32,
    /// Perataan ASS numpad 1..9.
    alignment: u8,
    margin_l: f32,
    margin_r: f32,
    margin_v: f32,
    unsupported: Vec<&'static str>,
}
impl Default for AssStyle {
    fn default() -> Self {
        Self {
            font: "Arial".into(),
            fontsize: 20.0,
            primary_color: [255, 255, 255],
            primary_opacity: 1.0,
            outline_color: [0, 0, 0],
            outline_opacity: 1.0,
            back_color: [0, 0, 0],
            back_opacity: 0.5,
            bold: false,
            italic: false,
            spacing: 0.0,
            border_style: 1,
            outline: 2.0,
            shadow: 2.0,
            alignment: 2,
            margin_l: 10.0,
            margin_r: 10.0,
            margin_v: 10.0,
            unsupported: vec![],
        }
    }
}

/// Konversi nomor perataan SSA v4 (1..11) ke ASS v4+ (numpad 1..9).
fn ssa_to_ass_align(n: i32) -> u8 {
    match n {
        1 => 1,
        2 => 2,
        3 => 3,
        5 => 7,
        6 => 8,
        7 => 9,
        9 => 4,
        10 => 5,
        11 => 6,
        _ => 2,
    }
}

/// Baca warna ASS/SSA: `&HAABBGGRR`, `&HBBGGRR&`, atau bilangan desimal SSA.
/// Mengembalikan `(RGB, opasitas 0..1)`.
fn ass_color(s: &str) -> Option<([u8; 3], f32)> {
    let t = s.trim().trim_end_matches('&');
    let val: u32 = if let Some(hex) = t.strip_prefix("&H").or_else(|| t.strip_prefix("&h")).or_else(|| t.strip_prefix('H')).or_else(|| t.strip_prefix('h')) {
        u32::from_str_radix(hex.trim(), 16).ok()?
    } else if let Ok(v) = t.parse::<i64>() {
        v as u32
    } else {
        return None;
    };
    let r = (val & 0xFF) as u8;
    let g = ((val >> 8) & 0xFF) as u8;
    let b = ((val >> 16) & 0xFF) as u8;
    let aa = ((val >> 24) & 0xFF) as u8;
    Some(([r, g, b], 1.0 - aa as f32 / 255.0))
}

/// Baca satu byte transparansi ASS (`&HAA&`), 0x00 = penuh, 0xFF = transparan.
fn ass_alpha(s: &str) -> Option<f32> {
    let t = s.trim().trim_end_matches('&');
    let hex = t.strip_prefix("&H").or_else(|| t.strip_prefix("&h")).or_else(|| t.strip_prefix('H')).or_else(|| t.strip_prefix('h')).unwrap_or(t);
    let aa = u8::from_str_radix(hex.trim(), 16).ok()?;
    Some(1.0 - aa as f32 / 255.0)
}

fn ass_bool(s: &str) -> bool {
    match s.trim().parse::<i32>() {
        Ok(0) | Err(_) => false,
        Ok(v) if v > 1 => v >= 600,
        Ok(_) => true,
    }
}

fn ass_time(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.starts_with('-') {
        return Some(0.0);
    }
    stamp(t).map(|(sec, _)| sec)
}

fn parse_two_f32(s: &str) -> Option<(f32, f32)> {
    let inner = s.strip_prefix('(')?.split(')').next()?;
    let mut it = inner.split(',');
    Some((it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?))
}

#[derive(Default)]
struct InlineState {
    pos: Option<(f32, f32)>,
    alignment: Option<u8>,
    fade_in_ms: f64,
    fade_out_ms: f64,
}

/// Terapkan satu tag override ASS. Mengembalikan `true` bila tag ini mengubah gaya karakter (bukan tag tingkat baris).
fn apply_tag(tag: &str, st: &mut AssStyle, base: &AssStyle, styles: &HashMap<String, AssStyle>, inline: &mut InlineState, drawing: &mut bool, unsupported: &mut BTreeSet<&'static str>) -> bool {
    let t = tag.trim();
    if t.is_empty() {
        return false;
    }
    // Urutan penting: awalan lebih panjang diperiksa lebih dulu.
    if let Some(rest) = t.strip_prefix("pos") {
        if let Some(p) = parse_two_f32(rest) {
            inline.pos = Some(p);
        }
        return false;
    } else if let Some(rest) = t.strip_prefix("move") {
        if rest.starts_with('(') {
            unsupported.insert("\\move");
            if let Some(p) = parse_two_f32(rest) {
                inline.pos = Some(p);
            }
        }
        return false;
    } else if let Some(rest) = t.strip_prefix("fad") {
        if rest.starts_with('e') {
            unsupported.insert("\\fade");
        } else if let Some((a, b)) = parse_two_f32(rest) {
            inline.fade_in_ms = a.max(0.0) as f64;
            inline.fade_out_ms = b.max(0.0) as f64;
        }
        return false;
    } else if let Some(rest) = t.strip_prefix("an") {
        if let Ok(n) = rest.trim().parse::<u8>()
            && (1..=9).contains(&n)
        {
            inline.alignment = Some(n);
            st.alignment = n;
        }
        return false;
    } else if let Some(rest) = t.strip_prefix("alpha") {
        if let Some(op) = ass_alpha(rest) {
            st.primary_opacity = op;
            return true;
        }
    } else if t.starts_with("1a") {
        // \1a hanya mengubah transparansi isi teks (tepi tetap tampil); CanCut belum memisahkan alpha isi dan tepi.
        unsupported.insert("\\1a");
        return false;
    } else if t.starts_with("2a") || t.starts_with("3a") || t.starts_with("4a") {
        unsupported.insert("\\2a/\\3a/\\4a");
        return false;
    } else if let Some(rest) = t.strip_prefix("1c") {
        if let Some((rgb, _)) = ass_color(rest) {
            st.primary_color = rgb;
            return true;
        }
    } else if t.starts_with("2c") {
        unsupported.insert("\\2c");
        return false;
    } else if let Some(rest) = t.strip_prefix("3c") {
        if let Some((rgb, _)) = ass_color(rest) {
            st.outline_color = rgb;
            return true;
        }
    } else if t.starts_with("4c") {
        unsupported.insert("\\4c");
        return false;
    } else if let Some(rest) = t.strip_prefix("fn") {
        let name = rest.trim();
        st.font = if name.is_empty() { base.font.clone() } else { name.to_string() };
        return true;
    } else if let Some(rest) = t.strip_prefix("fsp") {
        if let Ok(v) = rest.trim().parse::<f32>() {
            st.spacing = v;
            return true;
        }
    } else if t.starts_with("fscx") || t.starts_with("fscy") {
        unsupported.insert("\\fscx/\\fscy");
        return false;
    } else if t.starts_with("fax") || t.starts_with("fay") {
        unsupported.insert("\\fax/\\fay");
        return false;
    } else if let Some(rest) = t.strip_prefix("fs") {
        let arg = rest.trim();
        if arg.is_empty() {
            st.fontsize = base.fontsize;
            return true;
        } else if (arg.starts_with('+') || arg.starts_with('-'))
            && let Ok(delta) = arg.parse::<f32>()
            && delta.is_finite()
        {
            // Di libass, \fs+N / \fs-N dihitung per 10%: ukuran * (1 + N / 10); bila <= 0 kembali ke Style.
            let next = st.fontsize * (1.0 + delta / 10.0);
            st.fontsize = if next > 0.0 { next } else { base.fontsize };
            return true;
        } else if let Ok(v) = arg.parse::<f32>()
            && v.is_finite()
            && v > 0.0
        {
            st.fontsize = v;
            return true;
        }
    } else if t.starts_with("xbord") || t.starts_with("ybord") {
        unsupported.insert("\\xbord/\\ybord");
        return false;
    } else if t.starts_with("xshad") || t.starts_with("yshad") {
        unsupported.insert("\\xshad/\\yshad");
        return false;
    } else if let Some(rest) = t.strip_prefix("bord") {
        if let Ok(v) = rest.trim().parse::<f32>() {
            st.outline = v.max(0.0);
            return true;
        }
    } else if let Some(rest) = t.strip_prefix("shad") {
        if let Ok(v) = rest.trim().parse::<f32>() {
            st.shadow = v.max(0.0);
            return true;
        }
    } else if t.starts_with("clip(") || t.starts_with("iclip(") {
        unsupported.insert("\\clip");
        return false;
    } else if t.starts_with("t(") {
        unsupported.insert("\\t");
        return false;
    } else if t.starts_with("org(") {
        unsupported.insert("\\org");
        return false;
    } else if t.starts_with("blur") || t.starts_with("be") {
        unsupported.insert("\\blur");
        return false;
    } else if t.starts_with("frz") || t.starts_with("frx") || t.starts_with("fry") || t.starts_with("fr") {
        unsupported.insert("\\fr");
        return false;
    } else if t.starts_with("kf") || t.starts_with("ko") || t.starts_with('K') || (t.starts_with('k') && t[1..].chars().next().is_some_and(|c| c.is_ascii_digit())) {
        unsupported.insert("\\k (karaoke)");
        return false;
    } else if let Some(rest) = t.strip_prefix('p')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        if let Ok(n) = rest.trim().parse::<u32>() {
            *drawing = n > 0;
            if *drawing {
                unsupported.insert("\\p (vektor)");
            }
        }
        return false;
    } else if let Some(rest) = t.strip_prefix('u')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        unsupported.insert("\\u");
        return false;
    } else if let Some(rest) = t.strip_prefix('s')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        unsupported.insert("\\s");
        return false;
    } else if let Some(rest) = t.strip_prefix('q')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        unsupported.insert("\\q");
        return false;
    } else if let Some(rest) = t.strip_prefix('c')
        && (rest.starts_with('&') || rest.starts_with('H') || rest.starts_with('h'))
    {
        if let Some((rgb, _)) = ass_color(rest) {
            st.primary_color = rgb;
            return true;
        }
    } else if let Some(rest) = t.strip_prefix('b')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '-')
    {
        st.bold = ass_bool(rest);
        return true;
    } else if let Some(rest) = t.strip_prefix('i')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '-')
    {
        st.italic = ass_bool(rest);
        return true;
    } else if let Some(rest) = t.strip_prefix('a')
        && rest.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        if let Ok(n) = rest.trim().parse::<i32>() {
            let al = ssa_to_ass_align(n);
            inline.alignment = Some(al);
            st.alignment = al;
        }
        return false;
    } else if let Some(rest) = t.strip_prefix('r')
        && !t.starts_with("rb")
    {
        // Di libass, \r mereset gaya teks tetapi tidak mengubah alignment (\an/\a) baris.
        let saved_align = inline.alignment.unwrap_or(st.alignment);
        let name = rest.trim().to_lowercase();
        *st = if name.is_empty() { base.clone() } else { styles.get(&name).cloned().unwrap_or_else(|| base.clone()) };
        st.alignment = saved_align;
        return true;
    }
    false
}

/// Baca teks dialog ASS/SSA: pisahkan blok `{...}`, pakai gaya pada karakter terlihat pertama, dan ubah `\N`/`\n`/`\h`.
fn parse_ass_text(raw: &str, base: &AssStyle, styles: &HashMap<String, AssStyle>, unsupported: &mut BTreeSet<&'static str>) -> (String, AssStyle, InlineState) {
    let mut st = base.clone();
    let mut first_style: Option<AssStyle> = None;
    let mut inline = InlineState::default();
    let mut out = String::with_capacity(raw.len());
    let mut drawing = false;
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(end) = raw[i + 1..].find('}') {
                let block = &raw[i + 1..i + 1 + end];
                // Blok override berisi tag diawali '\'; blok tanpa '\' adalah komentar.
                if block.contains('\\') {
                    // Pisahkan per '\', tetapi jaga tanda kurung (mis. \t(0,500,\fs40)).
                    let mut start = None;
                    let mut depth = 0i32;
                    let mut run_tag = |slice: &str| {
                        let changed = apply_tag(slice, &mut st, base, styles, &mut inline, &mut drawing, unsupported);
                        if changed && first_style.is_some() {
                            unsupported.insert("gaya sebagian baris");
                        }
                    };
                    for (idx, ch) in block.char_indices() {
                        match ch {
                            '(' => depth += 1,
                            ')' if depth > 0 => depth -= 1,
                            '\\' if depth == 0 => {
                                if let Some(s) = start {
                                    run_tag(&block[s..idx]);
                                }
                                start = Some(idx + 1);
                            }
                            _ => {}
                        }
                    }
                    if let Some(s) = start {
                        run_tag(&block[s..]);
                    }
                }
                i += end + 2;
                continue;
            }
        }
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'N' => {
                    if !drawing {
                        out.push('\n');
                    }
                    i += 2;
                    continue;
                }
                b'n' => {
                    if !drawing {
                        out.push(' ');
                    }
                    i += 2;
                    continue;
                }
                b'h' => {
                    if !drawing {
                        if first_style.is_none() {
                            first_style = Some(st.clone());
                        }
                        out.push('\u{00A0}');
                    }
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        if !drawing {
            if first_style.is_none() && !ch.is_whitespace() {
                first_style = Some(st.clone());
            }
            out.push(ch);
        }
        i += ch.len_utf8();
    }
    let mut chosen = first_style.unwrap_or(st);
    if let Some(al) = inline.alignment {
        chosen.alignment = al;
    }
    (out.trim().to_string(), chosen, inline)
}

/// Baca file subtitle `.ass` atau `.ssa` lengkap dengan gaya dasar, posisi, dan skala terhadap `canvas`.
pub fn read_ass(s: &str, canvas: (u32, u32)) -> Result<AssImport> {
    #[derive(Clone, Copy, PartialEq)]
    enum Sec {
        None,
        Info,
        StylesV4Plus,
        StylesV4,
        Events,
    }
    let mut sec = Sec::None;
    let mut play_res_x: Option<f32> = None;
    let mut play_res_y: Option<f32> = None;
    let mut style_cols: Vec<String> = vec![];
    let mut event_cols: Vec<String> = vec![];
    let mut styles: HashMap<String, AssStyle> = HashMap::new();
    let mut raw_events: Vec<(usize, i32, f64, f64, String, f32, f32, f32, String)> = vec![];
    let mut unsupported: BTreeSet<&'static str> = BTreeSet::new();

    for (line_idx, raw_line) in s.lines().enumerate() {
        let l = raw_line.trim();
        if l.is_empty() || l.starts_with(';') || l.starts_with("!:") {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            sec = if l.eq_ignore_ascii_case("[Script Info]") {
                Sec::Info
            } else if l.eq_ignore_ascii_case("[V4+ Styles]") {
                style_cols.clear();
                Sec::StylesV4Plus
            } else if l.eq_ignore_ascii_case("[V4 Styles]") {
                style_cols.clear();
                Sec::StylesV4
            } else if l.eq_ignore_ascii_case("[Events]") {
                event_cols.clear();
                Sec::Events
            } else {
                Sec::None
            };
            continue;
        }
        match sec {
            Sec::Info => {
                if let Some((k, v)) = l.split_once(':') {
                    let (k, v) = (k.trim(), v.trim());
                    if k.eq_ignore_ascii_case("PlayResX") {
                        if let Ok(n) = v.parse::<f32>()
                            && n > 0.0
                        {
                            play_res_x = Some(n);
                        }
                    } else if k.eq_ignore_ascii_case("PlayResY") {
                        if let Ok(n) = v.parse::<f32>()
                            && n > 0.0
                        {
                            play_res_y = Some(n);
                        }
                    } else if k.eq_ignore_ascii_case("WrapStyle") && !v.is_empty() && v != "0" {
                        unsupported.insert("WrapStyle");
                    }
                }
            }
            Sec::StylesV4Plus | Sec::StylesV4 => {
                let Some((k, v)) = l.split_once(':') else { continue };
                if k.trim().eq_ignore_ascii_case("Format") {
                    style_cols = v.split(',').map(|c| c.trim().to_ascii_lowercase()).collect();
                } else if k.trim().eq_ignore_ascii_case("Style") {
                    let cols: Vec<&str> = if style_cols.is_empty() {
                        vec!["name", "fontname", "fontsize", "primarycolour", "secondarycolour", "outlinecolour", "backcolour", "bold", "italic", "underline", "strikeout", "scalex", "scaley", "spacing", "angle", "borderstyle", "outline", "shadow", "alignment", "marginl", "marginr", "marginv", "encoding"]
                    } else {
                        style_cols.iter().map(String::as_str).collect()
                    };
                    let vals: Vec<&str> = v.splitn(cols.len(), ',').map(str::trim).collect();
                    let mut st = AssStyle::default();
                    let mut name = String::new();
                    for (col, val) in cols.iter().zip(&vals) {
                        match *col {
                            "name" => name = (*val).to_string(),
                            "fontname" if !val.is_empty() => st.font = (*val).to_string(),
                            "fontsize" => {
                                if let Ok(n) = val.parse::<f32>()
                                    && n > 0.0
                                {
                                    st.fontsize = n;
                                }
                            }
                            "primarycolour" => {
                                if let Some((rgb, op)) = ass_color(val) {
                                    st.primary_color = rgb;
                                    if op < 0.999 {
                                        st.unsupported.push("PrimaryColour (alpha)");
                                    }
                                }
                            }
                            "outlinecolour" | "tertiarycolour" => {
                                if let Some((rgb, op)) = ass_color(val) {
                                    st.outline_color = rgb;
                                    st.outline_opacity = op;
                                }
                            }
                            "backcolour" => {
                                if let Some((rgb, op)) = ass_color(val) {
                                    st.back_color = rgb;
                                    st.back_opacity = op;
                                }
                            }
                            "bold" => st.bold = ass_bool(val),
                            "italic" => st.italic = ass_bool(val),
                            "underline" if ass_bool(val) => st.unsupported.push("Underline"),
                            "strikeout" if ass_bool(val) => st.unsupported.push("StrikeOut"),
                            "scalex" | "scaley" => {
                                if let Ok(n) = val.parse::<f32>()
                                    && (n - 100.0).abs() > 0.01
                                {
                                    st.unsupported.push("ScaleX/ScaleY");
                                }
                            }
                            "angle" => {
                                if let Ok(n) = val.parse::<f32>()
                                    && n.abs() > 0.01
                                {
                                    st.unsupported.push("Angle");
                                }
                            }
                            "spacing" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    st.spacing = n;
                                }
                            }
                            "borderstyle" => {
                                if let Ok(n) = val.parse::<u8>() {
                                    if n != 1 && n != 3 {
                                        st.unsupported.push("BorderStyle");
                                    }
                                    st.border_style = n;
                                }
                            }
                            "outline" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    st.outline = n.max(0.0);
                                }
                            }
                            "shadow" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    st.shadow = n.max(0.0);
                                }
                            }
                            "alignment" => {
                                if let Ok(n) = val.parse::<i32>() {
                                    st.alignment = if sec == Sec::StylesV4 { ssa_to_ass_align(n) } else { n.clamp(1, 9) as u8 };
                                }
                            }
                            "marginl" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    st.margin_l = n.max(0.0);
                                }
                            }
                            "marginr" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    st.margin_r = n.max(0.0);
                                }
                            }
                            "marginv" => {
                                if let Ok(n) = val.parse::<f32>() {
                                    st.margin_v = n.max(0.0);
                                }
                            }
                            _ => {}
                        }
                    }
                    if !name.is_empty() {
                        styles.insert(name.to_lowercase(), st);
                    }
                }
            }
            Sec::Events | Sec::None => {
                let Some((k, v)) = l.split_once(':') else { continue };
                let k = k.trim();
                if k.eq_ignore_ascii_case("Format") && sec == Sec::Events {
                    event_cols = v.split(',').map(|c| c.trim().to_ascii_lowercase()).collect();
                } else if k.eq_ignore_ascii_case("Dialogue") {
                    let cols: Vec<&str> = if event_cols.is_empty() {
                        vec!["layer", "start", "end", "style", "name", "marginl", "marginr", "marginv", "effect", "text"]
                    } else {
                        event_cols.iter().map(String::as_str).collect()
                    };
                    let vals: Vec<&str> = v.splitn(cols.len(), ',').collect();
                    let get = |name: &str| cols.iter().position(|c| *c == name).and_then(|i| vals.get(i)).copied().unwrap_or("");
                    let Some(start) = ass_time(get("start")) else { continue };
                    let Some(end) = ass_time(get("end")) else { continue };
                    if end <= start {
                        continue;
                    }
                    let layer = get("layer").trim().parse::<i32>().unwrap_or(0);
                    let style_name = get("style").trim().trim_start_matches('*').to_lowercase();
                    let ml = get("marginl").trim().parse::<f32>().unwrap_or(0.0);
                    let mr = get("marginr").trim().parse::<f32>().unwrap_or(0.0);
                    let mv = get("marginv").trim().parse::<f32>().unwrap_or(0.0);
                    let effect = get("effect").trim();
                    if effect.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("banner;"))
                        || effect.get(..10).is_some_and(|p| p.eq_ignore_ascii_case("scroll up;"))
                        || effect.get(..12).is_some_and(|p| p.eq_ignore_ascii_case("scroll down;"))
                    {
                        unsupported.insert("Effect");
                    }
                    let text = get("text").to_string();
                    raw_events.push((line_idx, layer, start, end, style_name, ml, mr, mv, text));
                }
            }
        }
    }

    // Resolusi acuan ASS bawaan 384x288 bila tidak ditulis di [Script Info].
    let (res_x, res_y) = match (play_res_x, play_res_y) {
        (Some(x), Some(y)) => (x, y),
        (Some(x), None) => (x, x * 3.0 / 4.0),
        (None, Some(y)) => (y * 4.0 / 3.0, y),
        (None, None) => (384.0, 288.0),
    };
    let (cw_u, ch_u) = (canvas.0.max(1), canvas.1.max(1));
    let (cw, ch) = (cw_u as f32, ch_u as f32);
    let short = cw.min(ch);
    let default_style = styles.get("default").cloned().unwrap_or_default();
    let mut measurer = crate::text::TextRenderer::new();
    let avail_fonts = measurer.families();

    let mut fonts: Vec<String> = vec![];
    // (orig_idx, has_pos, alignment, box_w, box_h, AssCue)
    let mut cues: Vec<(usize, bool, u8, f32, f32, AssCue)> = vec![];

    for (orig_idx, layer, start, end, style_name, d_ml, d_mr, d_mv, raw_text) in raw_events {
        let base = styles.get(&style_name).unwrap_or(&default_style);
        unsupported.extend(base.unsupported.iter().copied());
        let (text, st, inline) = parse_ass_text(&raw_text, base, &styles, &mut unsupported);
        if text.is_empty() {
            continue;
        }
        // Samakan huruf besar/kecil nama font dengan families() agar cocok dengan perender teks.
        let font = avail_fonts.iter().find(|f| f.eq_ignore_ascii_case(&st.font)).cloned().unwrap_or(st.font);
        if !font.is_empty() && !fonts.iter().any(|f| f.eq_ignore_ascii_case(&font)) {
            fonts.push(font.clone());
        }
        // Ukuran teks di text.rs dihitung sebagai `size * min(cw, ch)`, sedangkan di ASS relatif terhadap PlayResY.
        // Batas clamp disamakan dengan TextPatch::apply (size 0.01..0.5, outline 0.0..0.3, spacing -0.1..1.0).
        let size = ((st.fontsize / res_y) * (ch / short)).clamp(0.01, 0.5);
        let outline = if st.border_style == 3 { 0.0 } else { (st.outline / st.fontsize.max(1.0)).clamp(0.0, 0.3) };
        let align = match st.alignment {
            1 | 4 | 7 => 0,
            3 | 6 | 9 => 2,
            _ => 1,
        };
        let style = TextStyle {
            text,
            font,
            size,
            bold: st.bold,
            italic: st.italic,
            color: st.primary_color,
            outline,
            outline_color: st.outline_color,
            shadow: st.border_style != 3 && st.shadow > 0.0,
            background: st.border_style == 3,
            // Di libass, kotak opaque BorderStyle=3 memakai OutlineColour (bukan BackColour).
            background_color: if st.border_style == 3 { st.outline_color } else { st.back_color },
            background_opacity: if st.border_style == 3 { st.outline_opacity.clamp(0.0, 1.0) } else { st.back_opacity.clamp(0.0, 1.0) },
            align,
            subtitle: true,
            spacing: (st.spacing / st.fontsize.max(1.0)).clamp(-0.1, 1.0),
            ..Default::default()
        };
        let (tw, th) = measurer.measure(&style, cw_u, ch_u);
        let (box_w, box_h) = (tw / cw, th / ch);
        let ml = if d_ml > 0.0 { d_ml } else { st.margin_l } / res_x;
        let mr = if d_mr > 0.0 { d_mr } else { st.margin_r } / res_x;
        let mv = if d_mv > 0.0 { d_mv } else { st.margin_v } / res_y;
        let (x, y) = if let Some((px, py)) = inline.pos {
            // Koordinat \pos adalah titik jangkar sesuai \an1..\an9; geser ke titik tengah kotak teks.
            let (ax, ay) = (px / res_x, py / res_y);
            let x = match st.alignment {
                1 | 4 | 7 => ax + box_w * 0.5 - 0.5,
                3 | 6 | 9 => ax - box_w * 0.5 - 0.5,
                _ => ax - 0.5,
            };
            let y = match st.alignment {
                7..=9 => ay + box_h * 0.5 - 0.5,
                4..=6 => ay - 0.5,
                _ => ay - box_h * 0.5 - 0.5,
            };
            (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))
        } else {
            let x = match align {
                0 => (ml + box_w * 0.5 - 0.5).clamp(-0.48, 0.48),
                2 => (1.0 - mr - box_w * 0.5 - 0.5).clamp(-0.48, 0.48),
                _ => ((ml - mr) * 0.5).clamp(-0.48, 0.48),
            };
            let y = match st.alignment {
                7..=9 => (mv + box_h * 0.5 - 0.5).clamp(-0.48, 0.48),
                4..=6 => 0.0,
                _ => (1.0 - mv - box_h * 0.5 - 0.5).clamp(-0.48, 0.48),
            };
            (x, y)
        };
        cues.push((
            orig_idx,
            inline.pos.is_some(),
            st.alignment,
            box_w,
            box_h,
            AssCue {
                start: ticks(start),
                end: ticks(end),
                style,
                x,
                y,
                opacity: st.primary_opacity.clamp(0.0, 1.0),
                fade_in: ticks(inline.fade_in_ms / 1000.0),
                fade_out: ticks(inline.fade_out_ms / 1000.0),
                layer,
            },
        ));
    }

    if cues.is_empty() {
        bail!("Tidak ada baris dialog di file ASS/SSA ini");
    }
    cues.sort_by_key(|(orig_idx, _, _, _, _, c)| (c.start, c.layer, *orig_idx));

    // Susun vertikal dialog bersamaan tanpa \pos yang berada di Layer, zona vertikal, dan rentang horizontal yang bertabrakan.
    let mut placed: Vec<(Ticks, Ticks, i32, u8, f32, f32, f32, f32)> = vec![];
    for (_, has_pos, alignment, box_w, box_h, cue) in &mut cues {
        if !*has_pos {
            let band = match *alignment {
                7..=9 => 2u8,
                4..=6 => 1u8,
                _ => 0u8,
            };
            let gap = 0.008;
            loop {
                let hit = placed.iter().find(|(s, e, layer, b, px, pw, py, ph)| {
                    *layer == cue.layer
                        && *b == band
                        && *s < cue.end
                        && cue.start < *e
                        && (cue.x - *px).abs() < (*pw + *box_w) * 0.5
                        && (cue.y - *py).abs() < (*ph + *box_h) * 0.5 + gap * 0.5
                });
                let Some(&(_, _, _, _, _, _, py, ph)) = hit else { break };
                if band == 2 {
                    cue.y = (py + (ph + *box_h) * 0.5 + gap).min(0.48);
                } else {
                    cue.y = (py - (ph + *box_h) * 0.5 - gap).max(-0.48);
                }
                if cue.y <= -0.48 || cue.y >= 0.48 {
                    break;
                }
            }
            placed.push((cue.start, cue.end, cue.layer, band, cue.x, *box_w, cue.y, *box_h));
        }
    }

    Ok(AssImport {
        cues: cues.into_iter().map(|(_, _, _, _, _, c)| c).collect(),
        fonts,
        unsupported: unsupported.into_iter().map(String::from).collect(),
    })
}

/// Semua subtitle proyek menurut waktu.
fn list(p: &Project) -> Vec<&Clip> {
    let mut v: Vec<&Clip> = p.clips().filter(|c| c.text().is_some_and(|t| t.subtitle)).collect();
    v.sort_by_key(|c| c.start);
    v
}
pub fn count(p: &Project) -> usize {
    list(p).len()
}
pub fn srt(p: &Project) -> String {
    let f = |t: Ticks| {
        let ms = t * 1000 / TPS;
        format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    };
    list(p).iter().enumerate().map(|(i, c)| format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, f(c.start), f(c.end()), c.text().unwrap().text)).collect()
}
/// TXT berwaktu: satu baris per subtitle.
pub fn txt(p: &Project) -> String {
    list(p)
        .iter()
        .map(|c| {
            let s = c.start / TPS;
            format!("[{:02}:{:02}:{:02}] {}\r\n", s / 3600, s / 60 % 60, s % 60, c.text().unwrap().text.replace('\n', " "))
        })
        .collect()
}
/// Simpan takarir saja; akhiran file menentukan bentuknya.
pub fn save(p: &Project, f: &Path) -> Result<()> {
    if count(p) == 0 {
        bail!("Belum ada subtitle di proyek ini");
    }
    let s = if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) { txt(p) } else { srt(p) };
    crate::store::write_atomic(f, s.as_bytes())
}

// ---------- Pencarian ----------

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}
/// Jarak salah ketik, berhenti menghitung di atas `most`.
fn typo(a: &str, b: &str, most: usize) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > most {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() {
        let mut last = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let v = (last + (a[i] != b[j]) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            last = row[j + 1];
            row[j + 1] = v;
        }
    }
    row[b.len()] <= most
}
/// Seberapa cocok kalimat `text` dengan yang dicari, 0..1. Salah ketik kecil dan awalan kata tetap ketemu.
pub fn score(text: &str, query: &str) -> f32 {
    let (t, q) = (words(text), words(query));
    if q.is_empty() || t.is_empty() {
        return 0.0;
    }
    let whole = t.join(" ").contains(&q.join(" "));
    let sum: f32 = q
        .iter()
        .map(|w| {
            let n = w.chars().count();
            t.iter()
                .map(|x| {
                    if x == w {
                        1.0
                    } else if n >= 3 && x.starts_with(w.as_str()) {
                        0.9
                    } else if n >= 4 && x.contains(w.as_str()) {
                        0.75
                    } else if n >= 4 && typo(x, w, if n >= 8 { 2 } else { 1 }) {
                        0.65
                    } else {
                        0.0
                    }
                })
                .fold(0.0, f32::max)
        })
        .sum::<f32>()
        / q.len() as f32;
    if whole { sum.max(0.95) } else { sum * 0.95 }
}

// ---------- Kata pengisi ----------

/// Benar bila kata ini hanya bunyi pengisi: eee, em, hmm, uh, um, anu, dan sejenisnya.
pub fn filler(w: &str) -> bool {
    let w: String = w.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect();
    if matches!(w.as_str(), "anu" | "er" | "erm" | "euh" | "eh" | "ehm" | "em" | "ah" | "uh" | "um" | "uhm" | "hm" | "mm" | "mh" | "äh" | "ähm" | "öh" | "えー" | "えっと" | "あの" | "음" | "어" | "嗯" | "呃") {
        return true;
    }
    // Yang dipanjangkan: eeee, ummm, hmmmm, aaah.
    let mut short = String::new();
    for c in w.chars() {
        if !short.ends_with(c) {
            short.push(c);
        }
    }
    w.chars().count() >= 2 && short.len() < w.len() && matches!(short.as_str(), "e" | "em" | "eh" | "ehm" | "um" | "uh" | "uhm" | "hm" | "ah" | "m" | "er" | "erm")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub from: Ticks,
    pub to: Ticks,
    pub label: String,
    /// Jeda kosong, bukan kata.
    pub pause: bool,
}
/// Titik paling pelan di sekitar `t`, supaya potongannya tidak terdengar.
fn quiet(p: Option<&Pcm>, t: Ticks, lo: Ticks, hi: Ticks) -> Ticks {
    let Some(p) = p else { return t };
    let step = TPS / 100;
    (-8..=8)
        .map(|k| t + k * step)
        .filter(|x| (lo..=hi).contains(x))
        .min_by(|a, b| {
            let e = |t: Ticks| (0..480).map(|i| p.get(t / TICKS_PER_SAMPLE + i - 240)).map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f32>();
            e(*a).total_cmp(&e(*b))
        })
        .unwrap_or(t)
}
/// Kata pengisi dan jeda kosong lebih dari `gap` detik di antara kata-kata.
pub fn clutter(w: &[Line], pcm: Option<&Pcm>, range: (Ticks, Ticks), gap: f64) -> Vec<Cut> {
    let mut v = vec![];
    let w: Vec<&Line> = w.iter().filter(|w| w.1 > range.0 && w.0 < range.1).collect();
    for (i, x) in w.iter().enumerate() {
        let before = if i > 0 { w[i - 1].1 } else { range.0 };
        let after = w.get(i + 1).map_or(range.1, |n| n.0);
        if filler(&x.2) {
            let (a, b) = (quiet(pcm, x.0, before.min(x.0), x.1), quiet(pcm, x.1, x.0, after.max(x.1)));
            if b - a > TPS / 20 {
                v.push(Cut { from: a.max(range.0), to: b.min(range.1), label: x.2.trim().to_string(), pause: false });
            }
        }
        // Sisakan sedikit jeda supaya bicaranya tetap wajar.
        let keep = TPS * 12 / 100;
        if i + 1 < w.len() && after - x.1 > ticks(gap) {
            v.push(Cut { from: x.1 + keep, to: after - keep, label: format!("Jeda {:.1} detik", secs(after - x.1)), pause: true });
        }
    }
    v
}
