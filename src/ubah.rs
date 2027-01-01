//! Ubah format dan perkecil file tanpa membuka proyek. File asli hanya dibaca.
use crate::export::{Progress, free_bytes, human};
use crate::media::{probe, spawn, tail, tool, video_filter};
use crate::model::*;
use anyhow::{Context, Result, bail};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering::Relaxed;

/// Bentuk hasil: akhiran file, nama, dan apakah berisi gambar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Mp4,
    Mp4Hevc,
    Mov,
    Mkv,
    Webm,
    Gif,
    Mp3,
    M4a,
    Wav,
    Flac,
}
impl Format {
    pub const ALL: [Format; 10] = [Format::Mp4, Format::Mp4Hevc, Format::Mov, Format::Mkv, Format::Webm, Format::Gif, Format::Mp3, Format::M4a, Format::Wav, Format::Flac];
    pub fn label(self) -> &'static str {
        match self {
            Format::Mp4 => "MP4 (H.264)",
            Format::Mp4Hevc => "MP4 (HEVC)",
            Format::Mov => "MOV",
            Format::Mkv => "MKV",
            Format::Webm => "WebM",
            Format::Gif => "GIF",
            Format::Mp3 => "MP3",
            Format::M4a => "AAC (M4A)",
            Format::Wav => "WAV",
            Format::Flac => "FLAC",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Format::Mp4 | Format::Mp4Hevc => "mp4",
            Format::Mov => "mov",
            Format::Mkv => "mkv",
            Format::Webm => "webm",
            Format::Gif => "gif",
            Format::Mp3 => "mp3",
            Format::M4a => "m4a",
            Format::Wav => "wav",
            Format::Flac => "flac",
        }
    }
    pub fn picture(self) -> bool {
        !matches!(self, Format::Mp3 | Format::M4a | Format::Wav | Format::Flac)
    }
    /// Pengodean suara untuk hasil yang hanya berisi suara.
    pub(crate) fn sound(self, c: &mut Command, kbps: u32) {
        let k = format!("{kbps}k");
        match self {
            Format::Mp3 => c.args(["-c:a", "libmp3lame", "-b:a", &k, "-id3v2_version", "3", "-f", "mp3"]),
            Format::Wav => c.args(["-c:a", "pcm_s16le", "-f", "wav"]),
            Format::Flac => c.args(["-c:a", "flac", "-sample_fmt", "s16", "-f", "flac"]),
            _ => {
                if cfg!(any(target_os = "android", target_os = "macos")) {
                    c.args(["-aac_coder", "fast"]);
                }
                c.args(["-c:a", "aac", "-b:a", &k, "-movflags", "+faststart", "-f", "ipod"])
            }
        };
    }
}

/// Format yang benar-benar bisa dibuat FFmpeg di perangkat ini.
pub fn usable() -> &'static [Format] {
    static V: std::sync::LazyLock<Vec<Format>> = std::sync::LazyLock::new(|| {
        let v = tool("ffmpeg").ok().and_then(|mut c| c.args(["-hide_banner", "-encoders"]).output().ok()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let has = |n: &str| v.lines().any(|l| l.split_whitespace().nth(1) == Some(n));
        let needs = |f: &Format| -> &[&str] {
            match f {
                Format::Mp4 | Format::Mov | Format::Mkv => &["libx264", "aac"],
                Format::Mp4Hevc => &["libx265", "aac"],
                Format::Webm => &["libvpx-vp9", "libopus"],
                Format::Gif => &["gif"],
                Format::Mp3 => &["libmp3lame"],
                Format::M4a => &["aac"],
                Format::Wav => &["pcm_s16le"],
                Format::Flac => &["flac"],
            }
        };
        Format::ALL.into_iter().filter(|f| needs(f).iter().all(|n| has(n))).collect()
    });
    &V
}

#[derive(Clone, Debug)]
pub struct Job {
    pub format: Format,
    /// Ukuran file paling besar; `None` = utamakan mutu.
    pub limit: Option<u64>,
    /// Sisi pendek paling besar; `None` = sama seperti asli.
    pub short: Option<u32>,
}

/// Nama hasil di samping `dir`, tidak pernah menimpa file lain.
pub fn target(input: &Path, dir: &Path, f: Format) -> PathBuf {
    let stem = input.file_stem().map_or("Hasil".into(), |s| s.to_string_lossy().into_owned());
    let mut i = 1;
    loop {
        let p = dir.join(format!("{stem}{}.{}", if i == 1 && input.extension().is_none_or(|e| !e.eq_ignore_ascii_case(f.ext())) { String::new() } else { format!(" ({i})") }, f.ext()));
        if !p.exists() {
            return p;
        }
        i += 1;
    }
}

/// Sisi pendek yang masih enak dilihat pada laju data ini.
fn fit_short(m: &Media, kbps: f64) -> u32 {
    let own = m.width.min(m.height);
    let fps = m.fps.clamp(1.0, 60.0);
    let ratio = m.width.max(m.height) as f64 / own.max(1) as f64;
    // Sekitar 0,055 bit per piksel masih rapi untuk H.264.
    let best = (kbps * 1000.0 / (0.055 * fps * ratio)).sqrt();
    [2160, 1440, 1080, 720, 540, 480, 360, 240, 144].into_iter().find(|s| *s <= own && *s as f64 <= best * 1.05).unwrap_or(own.min(144))
}

pub fn convert(input: &Path, out: &Path, j: &Job, pr: &Progress) -> Result<PathBuf> {
    let m = probe(input)?;
    if m.kind == MediaKind::Image {
        bail!("Pilih file video atau suara");
    }
    let f = j.format;
    if f.picture() && m.kind != MediaKind::Video {
        bail!("File ini hanya berisi suara. Pilih MP3, AAC, WAV, atau FLAC.");
    }
    if !f.picture() && !m.has_audio {
        bail!("File ini tidak punya suara");
    }
    if out == input {
        bail!("Nama hasil sama dengan file asli");
    }
    let need = j.limit.unwrap_or(m.size.max(20_000_000)) + 50_000_000;
    if free_bytes(out).is_some_and(|b| b < need) {
        bail!("Ruang disk kurang: butuh sekitar {}", human(need));
    }
    let part = out.with_extension(format!("part.{}", f.ext()));
    let log = std::env::temp_dir().join(format!("cancut-{}", crate::store::new_id()));
    let r = attempts(input, &m, &part, &log, j, pr);
    for s in ["-0.log", "-0.log.mbtree", "-0.log.cutree", ".cutree"] {
        let _ = std::fs::remove_file(format!("{}{s}", log.display()));
    }
    if let Err(e) = r {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, out).context("Hasilnya tidak bisa disimpan")?;
    Ok(out.to_path_buf())
}

fn attempts(input: &Path, m: &Media, part: &Path, log: &Path, j: &Job, pr: &Progress) -> Result<()> {
    let sec = secs(m.duration).max(0.1);
    let Some(limit) = j.limit else { return once(input, m, part, log, j, None, pr) };
    if matches!(j.format, Format::Wav | Format::Flac | Format::Gif) {
        bail!("Batas ukuran hanya untuk format yang dimampatkan, misalnya MP4 atau MP3");
    }
    let mut goal = limit as f64 * 0.965;
    for _ in 0..4 {
        let total = goal * 8.0 / sec / 1000.0;
        if total < if j.format.picture() { 48.0 } else { 16.0 } {
            bail!("Batas {} terlalu kecil untuk {:.0} detik. Pilih ukuran lebih besar.", human(limit), sec);
        }
        once(input, m, part, log, j, Some(total), pr)?;
        let got = std::fs::metadata(part)?.len();
        if got <= limit {
            return Ok(());
        }
        // Masih lewat sedikit: turunkan sesuai kelebihannya.
        goal *= limit as f64 / got as f64 * 0.97;
    }
    bail!("File ini tidak bisa dibuat sekecil {}", human(limit))
}

/// Satu kali pengodean; `total` = laju data semuanya (kbps).
fn once(input: &Path, m: &Media, part: &Path, log: &Path, j: &Job, total: Option<f64>, pr: &Progress) -> Result<()> {
    let f = j.format;
    let source = || -> Result<Command> {
        let mut c = tool("ffmpeg")?;
        crate::media::background(&mut c).args(["-v", "error", "-y", "-nostats", "-progress", "pipe:1", "-i"]).arg(input);
        Ok(c)
    };
    if !f.picture() {
        let mut c = source()?;
        c.args(["-map", "0:a:0", "-vn", "-ar", "48000", "-ac", "2"]);
        f.sound(&mut c, total.map_or(256, |t| (t * 0.97).clamp(16.0, 320.0) as u32));
        c.arg(part);
        return watch(c, m, pr, 0.0, 1.0);
    }
    let sound = if !m.has_audio { 0.0 } else { total.map_or(192.0, |t| (t * 0.12).clamp(24.0, 160.0)) };
    let video = total.map(|t| (t - sound).max(24.0));
    let short = m.width.min(m.height);
    let mut s = j.short.unwrap_or(short).min(short);
    if let Some(v) = video {
        s = s.min(fit_short(m, v));
    }
    if f == Format::Gif {
        s = s.min(480);
    }
    let e = |v: u32| (((v as f64 * s as f64 / short.max(1) as f64 / 2.0).round() as u32) * 2).max(2);
    let (w, h) = (e(m.width), e(m.height));
    let fps = if f == Format::Gif { m.fps.clamp(1.0, 15.0) } else if s <= 360 && video.is_some() { m.fps.clamp(1.0, 30.0) } else { m.fps.clamp(1.0, 120.0) };
    if f == Format::Gif {
        let mut c = source()?;
        c.args(["-an", "-filter_complex"]).arg(video_filter(m, fps, w, h, "bt709", "tv") + ",format=rgb24,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4");
        c.args(["-loop", "0", "-f", "gif"]).arg(part);
        return watch(c, m, pr, 0.0, 1.0);
    }
    let build = |pass: Option<u32>| -> Result<Command> {
        let mut c = source()?;
        c.args(["-map", "0:v:0"]);
        if m.has_audio && pass != Some(1) {
            c.args(["-map", "0:a:0"]);
        }
        c.arg("-vf").arg(video_filter(m, fps, w, h, "bt709", "tv") + ",format=yuv420p");
        c.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]);
        let rate = video.map(|v| format!("{v:.0}k"));
        match f {
            Format::Webm => {
                c.args(["-c:v", "libvpx-vp9", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4"]);
                match &rate {
                    Some(r) => c.args(["-b:v", r]),
                    None => c.args(["-crf", "31", "-b:v", "0"]),
                };
            }
            Format::Mp4Hevc => {
                c.args(["-c:v", "libx265", "-preset", "fast", "-tag:v", "hvc1"]);
                match &rate {
                    Some(r) => c.args(["-b:v", r]).arg("-x265-params").arg("log-level=error"),
                    None => c.args(["-crf", "23", "-x265-params", "log-level=error"]),
                };
            }
            _ => {
                c.args(["-c:v", "libx264", "-preset", "fast", "-profile:v", "high"]);
                match &rate {
                    Some(r) => c.args(["-b:v", r]),
                    None => c.args(["-crf", "19"]),
                };
            }
        }
        if let Some(p) = pass {
            c.args(["-pass", &p.to_string(), "-passlogfile"]).arg(log);
        }
        if pass == Some(1) {
            c.args(["-an", "-f", "null", "-"]);
            return Ok(c);
        }
        let k = format!("{sound:.0}k");
        // Penyandi AAC bawaan FFmpeg 9.x bisa macet; cara cepatnya tidak.
        if cfg!(any(target_os = "android", target_os = "macos")) && f != Format::Webm {
            c.args(["-aac_coder", "fast"]);
        }
        match f {
            Format::Webm => c.args(["-c:a", "libopus", "-b:a", &k, "-f", "webm"]),
            Format::Mkv => c.args(["-c:a", "aac", "-b:a", &k, "-f", "matroska"]),
            Format::Mov => c.args(["-c:a", "aac", "-b:a", &k, "-movflags", "+faststart", "-f", "mov"]),
            _ => c.args(["-c:a", "aac", "-b:a", &k, "-movflags", "+faststart", "-f", "mp4"]),
        };
        c.arg(part);
        Ok(c)
    };
    // Dua putaran membuat ukuran akhirnya tepat.
    if video.is_some() && !matches!(f, Format::Webm | Format::Mp4Hevc) {
        watch(build(Some(1))?, m, pr, 0.0, 0.4)?;
        watch(build(Some(2))?, m, pr, 0.4, 0.6)
    } else {
        watch(build(None)?, m, pr, 0.0, 1.0)
    }
}

/// Jalankan sambil membaca kemajuannya; bisa dibatalkan.
fn watch(c: Command, m: &Media, pr: &Progress, from: f64, part: f64) -> Result<()> {
    pr.total.store(1000, Relaxed);
    let mut r = spawn(c, false, true)?;
    let o = r.output.take().context("FFmpeg tidak bisa dipantau")?;
    let total = secs(m.duration).max(0.1) * 1e6;
    for l in BufReader::new(o).lines().map_while(|l| l.ok()) {
        if pr.cancel.load(Relaxed) {
            let _ = r.child.kill();
            let _ = r.child.wait();
            bail!("Dibatalkan");
        }
        if let Some(t) = l.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) {
            pr.done.store(((from + part * (t / total).clamp(0.0, 1.0)) * 1000.0) as u64, Relaxed);
        }
    }
    let (ok, msg) = r.wait()?;
    if !ok {
        bail!("File ini tidak bisa diubah: {}", tail(&msg));
    }
    Ok(())
}
