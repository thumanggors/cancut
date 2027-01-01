//! Media: FFmpeg, pembacaan info file, proxy, audio, dan cache frame.
//! File asli hanya pernah dibuka untuk dibaca.
use crate::model::*;
use crate::sistem::{self, adopt, pipe, program_file};
use anyhow::{Context, Result, anyhow, bail};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};

// ---------- FFmpeg ----------

pub fn ffmpeg_dir() -> Option<PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let mut c = vec![];
        if let Ok(p) = std::env::var("CANCUT_FFMPEG") {
            c.push(PathBuf::from(p));
        }
        if let Some(d) = sistem::home() {
            c.push(d.join("ffmpeg"));
            c.push(d);
        }
        c.extend(crate::tools::dev_vendor().map(|d| d.join("ffmpeg")));
        c.into_iter().find(|d| d.join(program_file("ffmpeg")).exists() && d.join(program_file("ffprobe")).exists())
    })
    .clone()
}

/// Perintah FFmpeg/FFprobe tanpa jendela konsol.
pub fn tool(name: &str) -> Result<Command> {
    let dir = ffmpeg_dir().ok_or_else(|| anyhow!("FFmpeg tidak ditemukan. Pasang ulang CanCut."))?;
    let mut c = Command::new(dir.join(program_file(name)));
    sistem::quiet(&mut c);
    c.stdin(Stdio::null());
    Ok(c)
}
pub fn background(c: &mut Command) -> &mut Command {
    sistem::background(c);
    c
}

pub struct Running {
    pub child: Child,
    pub input: Option<File>,
    pub output: Option<File>,
    err: Option<std::thread::JoinHandle<String>>,
}
impl Running {
    /// Tunggu selesai; mengembalikan (berhasil, pesan galat).
    pub fn wait(&mut self) -> Result<(bool, String)> {
        self.input = None;
        let st = self.child.wait()?;
        let msg = self.err.take().and_then(|e| e.join().ok()).unwrap_or_default();
        // Program yang dihentikan Windows biasanya tidak sempat menulis pesan apa pun.
        Ok((st.success(), crate::catatan::mati(st.code()).unwrap_or(msg)))
    }
}
pub fn spawn(mut c: Command, input: bool, output: bool) -> Result<Running> {
    let (er, ew) = pipe()?;
    c.stderr(ew).stdout(Stdio::null());
    let mut run = (None, None);
    if input {
        let (r, w) = pipe()?;
        c.stdin(r);
        run.0 = Some(w);
    }
    if output {
        let (r, w) = pipe()?;
        c.stdout(w);
        run.1 = Some(r);
    }
    let child = c.spawn().context("Gagal menjalankan FFmpeg")?;
    // Ujung milik anak harus dilepas di sini supaya akhir data terdeteksi.
    drop(c);
    adopt(&child);
    let err = std::thread::spawn(move || {
        let (mut er, mut s) = (er, vec![]);
        let _ = er.read_to_end(&mut s);
        String::from_utf8_lossy(&s).into_owned()
    });
    Ok(Running { child, input: run.0, output: run.1, err: Some(err) })
}

/// Jalankan dan alirkan stdout ke `sink`; galat berisi pesan dari program.
pub fn run_stream(c: Command, cancel: &AtomicBool, mut sink: impl FnMut(&[u8]) -> Result<()>) -> Result<()> {
    let mut r = spawn(c, false, true)?;
    let mut out = r.output.take().unwrap();
    let mut buf = vec![0u8; 1 << 20];
    let res = (|| {
        loop {
            if cancel.load(Relaxed) {
                bail!("Dibatalkan");
            }
            let n = out.read(&mut buf)?;
            if n == 0 {
                return Ok(());
            }
            sink(&buf[..n])?;
        }
    })();
    if res.is_err() {
        let _ = r.child.kill();
    }
    drop(out);
    let (ok, msg) = r.wait()?;
    res?;
    if !ok {
        bail!("{}", tail(&msg));
    }
    Ok(())
}
pub fn tail(msg: &str) -> String {
    let v: Vec<&str> = msg.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if v.is_empty() { "FFmpeg berhenti tanpa pesan".into() } else { v[v.len().saturating_sub(3)..].join(" | ") }
}

fn ratio(s: &str) -> f64 {
    let mut i = s.split('/').map(|x| x.parse::<f64>().unwrap_or(0.0));
    let (a, b) = (i.next().unwrap_or(0.0), i.next().unwrap_or(1.0));
    if b > 0.0 { a / b } else { 0.0 }
}

/// Pesan FFmpeg untuk MP4/MOV yang indeksnya belum ada.
const CUT: &str = "moov atom not found";

/// Nama kodek gambar sebuah file, untuk ditampilkan. Kosong bila tidak terbaca.
pub fn kodek(path: &Path) -> String {
    let Ok(mut c) = tool("ffprobe") else { return String::new() };
    let o = c.args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name", "-of", "csv=p=0"]).arg(path).output();
    let n = o.map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_end_matches(',').to_lowercase()).unwrap_or_default();
    match n.as_str() {
        "h264" => "H.264".into(),
        "hevc" => "H.265".into(),
        "mjpeg" => "JPEG".into(),
        "mpeg4" => "MPEG-4".into(),
        "prores" => "ProRes".into(),
        n => n.to_uppercase(),
    }
}
pub fn probe(path: &Path) -> Result<Media> {
    let meta = std::fs::metadata(path).with_context(|| format!("File tidak bisa dibuka: {}", path.display()))?;
    if !meta.is_file() {
        bail!("Bukan file: {}", path.display());
    }
    // Kamera menulis indeks video paling akhir. Selama file baru saja ditulis, tunggu sampai lengkap.
    let start = std::time::Instant::now();
    let mut head = [0; 8];
    let mp4 = File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && &head[4..] == b"ftyp";
    let (out, msg) = loop {
        let out = tool("ffprobe")?.args(["-v", "error", "-show_format", "-show_streams", "-of", "json"]).arg(path).output()?;
        let msg = String::from_utf8_lossy(&out.stderr).into_owned();
        let fresh = || std::fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(true, |d| d.as_secs() < 60));
        if out.status.success() || !mp4 || !msg.contains(CUT) || start.elapsed().as_secs() >= 20 || !fresh() {
            break (out, msg);
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    };
    let meta = std::fs::metadata(path).unwrap_or(meta);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(e) = crate::catatan::mati(out.status.code()) {
        bail!("{e}");
    }
    if !out.status.success() {
        if mp4 && msg.contains(CUT) {
            bail!("{name} belum selesai disimpan atau terpotong. Tunggu sampai kamera selesai menyimpannya, lalu impor lagi.");
        }
        // Baris terakhir FFmpeg berbentuk "lokasi file: alasan"; lokasinya tidak perlu ditampilkan.
        let why = msg.lines().map(str::trim).rfind(|l| !l.is_empty()).map(|l| l.replace(&*path.to_string_lossy(), &name));
        match why {
            Some(w) => bail!("{name} tidak bisa dibaca sebagai video, audio, atau gambar ({})", w.trim_start_matches(&*name).trim_start_matches(": ")),
            None => bail!("{name} tidak bisa dibaca: pembaca video berhenti mendadak ({})", out.status),
        }
    }
    let j: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let streams = j["streams"].as_array().cloned().unwrap_or_default();
    let v = streams.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let has_audio = streams.iter().any(|s| s["codec_type"] == "audio");
    let f = |x: &serde_json::Value| x.as_str().and_then(|s| s.parse::<f64>().ok());
    let duration = f(&j["format"]["duration"]).or_else(|| v.and_then(|v| f(&v["duration"]))).unwrap_or(0.0);
    let fmt = j["format"]["format_name"].as_str().unwrap_or("");
    let still = ["_pipe", "image2"].iter().any(|k| fmt.contains(k)) || (v.is_some() && !has_audio && duration < 0.001);
    let kind = match (v.is_some(), still, has_audio) {
        (true, true, _) => MediaKind::Image,
        (true, false, _) => MediaKind::Video,
        (false, _, true) => MediaKind::Audio,
        _ => bail!("{name} tidak berisi video, audio, atau gambar"),
    };
    if kind != MediaKind::Image && duration < 0.02 {
        bail!("{name} terlalu pendek atau rusak");
    }
    let (mut width, mut height, mut fps, mut hdr) = (0, 0, 0.0, false);
    if let Some(v) = v {
        width = v["width"].as_u64().unwrap_or(0) as u32;
        height = v["height"].as_u64().unwrap_or(0) as u32;
        let sar = ratio(&v["sample_aspect_ratio"].as_str().unwrap_or("1:1").replace(':', "/"));
        if sar > 0.0 && (sar - 1.0).abs() > 0.01 {
            width = ((width as f64 * sar) as u32 + 1) & !1;
        }
        let rot = v["side_data_list"].as_array().and_then(|a| a.iter().find_map(|s| s["rotation"].as_f64())).unwrap_or(0.0);
        if (rot.abs() as i64) % 180 == 90 {
            std::mem::swap(&mut width, &mut height);
        }
        fps = ratio(v["avg_frame_rate"].as_str().unwrap_or("0/1"));
        if !(1.0..=240.0).contains(&fps) {
            fps = ratio(v["r_frame_rate"].as_str().unwrap_or("30/1")).clamp(1.0, 240.0);
        }
        hdr = matches!(v["color_transfer"].as_str(), Some("smpte2084" | "arib-std-b67"));
    }
    if kind == MediaKind::Image {
        let header_dims = image::ImageReader::open(path)
            .and_then(|r| r.with_guessed_format())
            .ok()
            .and_then(|r| r.into_decoder().ok())
            .and_then(|mut d| {
                use image::ImageDecoder;
                let (mut iw, mut ih) = d.dimensions();
                if let Ok(ori) = d.orientation()
                    && matches!(
                        ori,
                        image::metadata::Orientation::Rotate90
                            | image::metadata::Orientation::Rotate270
                            | image::metadata::Orientation::Rotate90FlipH
                            | image::metadata::Orientation::Rotate270FlipH
                    )
                {
                    std::mem::swap(&mut iw, &mut ih);
                }
                (iw > 0 && ih > 0).then_some((iw, ih))
            });
        if let Some((iw, ih)) = header_dims {
            (width, height) = (iw, ih);
        } else if let Ok(f) = load_image(path, 1 << 16) {
            (width, height) = (f.w, f.h);
        }
    }
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    Ok(Media {
        id: 0,
        path: path.to_string_lossy().into_owned(),
        name,
        kind,
        duration: if kind == MediaKind::Image { 5 * TPS } else { ticks(duration) },
        width,
        height,
        fps,
        has_audio: has_audio && kind != MediaKind::Image,
        hdr,
        size: meta.len(),
        mtime,
        credit: String::new(),
    })
}

/// Filter awal bersama untuk proxy dan ekspor: laju frame tetap, HDR ke SDR, ukuran.
pub fn video_filter(m: &Media, fps: f64, w: u32, h: u32, matrix: &str, range: &str) -> String {
    let mut f = format!("fps=fps={fps:.6}:start_time=0,");
    if m.hdr {
        f += "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p10le,";
    }
    f + &format!("scale={w}:{h}:flags=bicubic:out_color_matrix={matrix}:out_range={range}")
}

// ---------- Frame ----------

pub struct Frame {
    pub id: u64,
    pub w: u32,
    pub h: u32,
    /// RGBA, 4 byte per piksel; warnanya sudah dikalikan alpha.
    pub data: Vec<u8>,
}
static FRAME_ID: AtomicU64 = AtomicU64::new(1);
impl Frame {
    pub fn new(w: u32, h: u32, data: Vec<u8>) -> Self {
        Frame { id: FRAME_ID.fetch_add(1, Relaxed), w, h, data }
    }
}

pub fn load_image(path: &Path, max: u32) -> Result<Frame> {
    use image::{DynamicImage, ImageDecoder, ImageReader};
    let r = ImageReader::open(path)?.with_guessed_format()?;
    let mut img = match r.into_decoder() {
        Ok(mut d) => {
            let o = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
            let mut i = DynamicImage::from_decoder(d)?;
            i.apply_orientation(o);
            i
        }
        // Format lain (mis. AVIF) dibuka lewat FFmpeg.
        Err(_) => {
            let o = tool("ffmpeg")?.args(["-v", "error", "-i"]).arg(path).args(["-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"]).output()?;
            image::load_from_memory(&o.stdout)?
        }
    };
    // Mesin gambar memakai warna yang sudah dikalikan transparansinya.
    if img.color().has_alpha() {
        let mut i = img.into_rgba8();
        for p in i.pixels_mut().filter(|p| p.0[3] < 255) {
            let a = p.0[3] as u32;
            (0..3).for_each(|c| p.0[c] = ((p.0[c] as u32 * a + 127) / 255) as u8);
        }
        img = DynamicImage::ImageRgba8(i);
    }
    if img.width().max(img.height()) > max {
        img = img.resize(max, max, image::imageops::FilterType::Triangle);
    }
    let i = img.into_rgba8();
    Ok(Frame::new(i.width(), i.height(), i.into_raw()))
}

pub fn decode_jpeg(b: &[u8]) -> Result<Frame> {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let o = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), o);
    let px = d.decode().map_err(|e| anyhow!("{e:?}"))?;
    let (w, h) = d.dimensions().ok_or_else(|| anyhow!("jpeg"))?;
    Ok(Frame::new(w as u32, h as u32, px))
}

// ---------- Deretan JPEG dengan indeks ----------

/// Banyak JPEG berurutan dalam satu file; bisa dibaca selagi masih ditulis.
pub struct Reel {
    pub id: u64,
    pub path: PathBuf,
    pub fps: f64,
    offsets: RwLock<Vec<u64>>,
    pub done: AtomicBool,
    file: OnceLock<File>,
}
impl Reel {
    fn new(path: PathBuf, fps: f64) -> Self {
        Reel { id: FRAME_ID.fetch_add(1, Relaxed), path, fps, offsets: RwLock::new(vec![0]), done: AtomicBool::new(false), file: OnceLock::new() }
    }
    fn idx(&self) -> PathBuf {
        let mut p = self.path.clone().into_os_string();
        p.push(".idx");
        p.into()
    }
    /// Buka hasil lengkap dari sesi sebelumnya.
    fn open_done(&self) -> bool {
        // Nama indeks lama dipakai bersama oleh proxy dan siluet; ukurannya diperiksa di bawah.
        let Ok(b) = std::fs::read(self.idx()).or_else(|_| std::fs::read(self.path.with_extension("idx"))) else { return false };
        let v: Vec<u64> = b.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
        let len = std::fs::metadata(&self.path).map_or(0, |m| m.len());
        if v.len() < 2 || v.last() != Some(&len) {
            return false;
        }
        *self.offsets.write().unwrap() = v;
        self.done.store(true, Release);
        true
    }
    pub fn len(&self) -> usize {
        self.offsets.read().unwrap().len() - 1
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn index(&self, src: Ticks) -> usize {
        ((src.max(0) as f64 / TPS as f64) * self.fps + 1e-3).floor() as usize
    }
    /// Gambar yang mewakili saat `src` di deretan gambar kecil, dibulatkan ke seperempat detik supaya sedikit yang dibuat.
    /// None = bagian itu belum jadi.
    pub fn wakil(&self, src: Ticks) -> Option<usize> {
        let q = (self.fps / 4.0).max(1.0) as usize;
        let (k, n) = (self.index(src) / q * q, self.len());
        if k < n { Some(k) } else if self.done.load(Acquire) { n.checked_sub(1) } else { None }
    }
    pub fn time(&self, i: usize) -> Ticks {
        ticks(i as f64 / self.fps)
    }
    pub fn bytes(&self, i: usize) -> Result<Vec<u8>> {
        let (a, b) = {
            let o = self.offsets.read().unwrap();
            if i + 1 >= o.len() {
                bail!("frame {i} belum ada");
            }
            (o[i], o[i + 1])
        };
        if self.file.get().is_none() {
            let _ = self.file.set(File::open(&self.path)?);
        }
        let f = self.file.get().unwrap();
        let mut v = vec![0u8; (b - a) as usize];
        let mut n = 0;
        while n < v.len() {
            let r = sistem::read_at(&f, &mut v[n..], a + n as u64)?;
            if r == 0 {
                bail!("file cache terpotong");
            }
            n += r;
        }
        Ok(v)
    }
    pub fn decode(&self, i: usize) -> Result<Frame> {
        decode_jpeg(&self.bytes(i)?)
    }
}
pub struct ReelWriter {
    reel: Arc<Reel>,
    out: std::io::BufWriter<File>,
    end: u64,
    pending: Vec<u8>,
}
impl ReelWriter {
    pub fn new(reel: Arc<Reel>) -> Result<Self> {
        let _ = std::fs::remove_file(reel.idx());
        let out = std::io::BufWriter::with_capacity(1 << 20, File::create(&reel.path)?);
        Ok(ReelWriter { reel, out, end: 0, pending: vec![] })
    }
    pub fn push(&mut self, jpeg: &[u8]) -> Result<()> {
        self.out.write_all(jpeg)?;
        self.out.flush()?;
        self.end += jpeg.len() as u64;
        self.reel.offsets.write().unwrap().push(self.end);
        Ok(())
    }
    /// Terima aliran MJPEG mentah dan pecah per gambar (FFD9 = akhir gambar).
    pub fn feed(&mut self, b: &[u8]) -> Result<()> {
        let mut from = self.pending.len().saturating_sub(1);
        self.pending.extend_from_slice(b);
        let mut cut = 0;
        while let Some(i) = self.pending[from..].windows(2).position(|w| w == [0xFF, 0xD9]) {
            let end = from + i + 2;
            let img = self.pending[cut..end].to_vec();
            self.push(&img)?;
            cut = end;
            from = end;
        }
        self.pending.drain(..cut);
        Ok(())
    }
    pub fn finish(mut self) -> Result<()> {
        self.out.flush()?;
        if self.reel.is_empty() {
            bail!("Tidak ada gambar yang bisa dibaca");
        }
        let v: Vec<u8> = self.reel.offsets.read().unwrap().iter().flat_map(|o| o.to_le_bytes()).collect();
        std::fs::write(self.reel.idx(), v)?;
        self.reel.done.store(true, Release);
        Ok(())
    }
}

// ---------- Audio ----------

/// PCM 48 kHz stereo 16-bit yang dipetakan dari file cache.
pub struct Pcm {
    map: memmap2::Mmap,
    /// Puncak per 10 ms untuk gambar gelombang.
    pub peaks: Vec<u8>,
}
pub const PEAK: usize = 480;
impl Pcm {
    pub fn open(p: &Path) -> Result<Pcm> {
        let f = File::open(p)?;
        if f.metadata()?.len() < 4 {
            bail!("Audio kosong");
        }
        let map = unsafe { memmap2::Mmap::map(&f)? };
        let s: &[i16] = bytemuck::cast_slice(&map[..map.len() / 4 * 4]);
        use rayon::prelude::*;
        let peaks = s.par_chunks(PEAK * 2).map(|c| (c.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) >> 7).min(255) as u8).collect();
        Ok(Pcm { map, peaks })
    }
    pub fn samples(&self) -> &[i16] {
        bytemuck::cast_slice(&self.map[..self.map.len() / 4 * 4])
    }
    pub fn len(&self) -> usize {
        self.map.len() / 4
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    #[inline]
    pub fn get(&self, i: i64) -> [f32; 2] {
        if i < 0 || i as usize >= self.len() {
            return [0.0; 2];
        }
        let s = self.samples();
        let i = i as usize * 2;
        [s[i] as f32 / 32768.0, s[i + 1] as f32 / 32768.0]
    }
}

// ---------- Pekerjaan latar ----------

pub struct Job {
    pub id: u64,
    pub label: String,
    progress: AtomicU32,
    pub cancel: AtomicBool,
    pub finished: AtomicBool,
    pub error: Mutex<Option<String>>,
}
impl Job {
    pub fn set(&self, p: f32) {
        self.progress.store(p.clamp(0.0, 1.0).to_bits(), Relaxed);
    }
    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Relaxed))
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
}

struct Gate {
    n: Mutex<usize>,
    cv: Condvar,
}
impl Gate {
    fn enter(&self) -> GateGuard<'_> {
        let mut n = self.n.lock().unwrap();
        while *n == 0 {
            n = self.cv.wait(n).unwrap();
        }
        *n -= 1;
        GateGuard(self)
    }
}
struct GateGuard<'a>(&'a Gate);
impl Drop for GateGuard<'_> {
    fn drop(&mut self) {
        *self.0.n.lock().unwrap() += 1;
        self.0.cv.notify_one();
    }
}

// ---------- Aset per media ----------

pub struct Asset {
    pub key: String,
    pub media: Media,
    pub proxy: Option<Arc<Reel>>,
    pub pcm: RwLock<Option<Arc<Pcm>>>,
    pub clean: RwLock<Option<Arc<Pcm>>>,
    pub image: RwLock<Option<Arc<Frame>>>,
    pub motion: RwLock<Option<Arc<crate::analysis::Motion>>>,
    pub matte: RwLock<Option<Arc<Reel>>>,
    pub transcript: RwLock<Option<Arc<Vec<(Ticks, Ticks, String)>>>>,
    /// Ucapan kata demi kata, untuk mencari kata pengisi.
    pub words: RwLock<Option<Arc<Vec<(Ticks, Ticks, String)>>>>,
    /// Awal tiap adegan baru.
    pub scenes: RwLock<Option<Arc<Vec<Ticks>>>>,
    pub faces: RwLock<Option<Arc<crate::wajah::Faces>>>,
    pub error: Mutex<Option<String>>,
    started: Mutex<std::collections::HashSet<&'static str>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FrameKey(u64, usize);

struct FrameCache {
    map: HashMap<FrameKey, (Arc<Frame>, u64)>,
    bytes: usize,
    clock: u64,
    /// Tumpukan permintaan: yang terbaru dikerjakan lebih dulu.
    queue: Vec<(Arc<Reel>, usize)>,
    busy: std::collections::HashSet<FrameKey>,
}
const CACHE_BYTES: usize = 480 << 20;

pub struct Library {
    pub dir: PathBuf,
    assets: RwLock<HashMap<String, Arc<Asset>>>,
    pub jobs: Mutex<Vec<Arc<Job>>>,
    gate: Gate,
    frames: Mutex<FrameCache>,
    wake: Condvar,
    /// Dipanggil saat ada hasil baru supaya layar digambar ulang.
    pub notify: RwLock<Option<Box<dyn Fn() + Send + Sync>>>,
    /// Naik saat aset baru siap.
    pub generation: AtomicU64,
}

/// Sisi panjang salinan pratinjau: 960 (mode proxy) atau 1920 (mode proxy dimatikan).
static PROXY: AtomicU32 = AtomicU32::new(960);
pub fn set_proxy(light: bool) {
    PROXY.store(if light { 960 } else { 1920 }, Relaxed);
}
fn proxy_ext() -> String {
    match PROXY.load(Relaxed) {
        960 => "proxy".into(),
        n => format!("proxy{n}"),
    }
}
pub fn proxy_size(w: u32, h: u32) -> (u32, u32) {
    let k = (PROXY.load(Relaxed) as f64 / w.max(h).max(1) as f64).min(1.0);
    let e = |v: u32| (((v as f64 * k / 2.0).round() as u32) * 2).max(2);
    (e(w), e(h))
}

impl Library {
    pub fn new(dir: PathBuf) -> Result<Arc<Library>> {
        std::fs::create_dir_all(&dir)?;
        let l = Arc::new(Library {
            dir,
            assets: Default::default(),
            jobs: Default::default(),
            gate: Gate { n: Mutex::new(2), cv: Condvar::new() },
            frames: Mutex::new(FrameCache { map: HashMap::new(), bytes: 0, clock: 0, queue: vec![], busy: Default::default() }),
            wake: Condvar::new(),
            notify: RwLock::new(None),
            generation: AtomicU64::new(1),
        });
        for _ in 0..4 {
            let w = Arc::downgrade(&l);
            std::thread::spawn(move || {
                while let Some(l) = w.upgrade() {
                    l.decode_one();
                }
            });
        }
        Ok(l)
    }
    pub fn ping(&self) {
        self.generation.fetch_add(1, Relaxed);
        if let Some(f) = &*self.notify.read().unwrap() {
            f();
        }
    }
    pub fn key(m: &Media) -> String {
        let h = Sha256::digest(format!("v1|{}|{}|{}", m.path, m.size, m.mtime));
        h[..10].iter().map(|b| format!("{b:02x}")).collect()
    }
    pub fn file(&self, key: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{key}.{ext}"))
    }
    /// Aset untuk media; memulai pembuatan proxy dan audio bila belum ada.
    pub fn asset(self: &Arc<Self>, m: &Media) -> Arc<Asset> {
        let key = Self::key(m);
        if let Some(a) = self.assets.read().unwrap().get(&key) {
            return a.clone();
        }
        let mut w = self.assets.write().unwrap();
        if let Some(a) = w.get(&key) {
            return a.clone();
        }
        let proxy = (m.kind == MediaKind::Video).then(|| Arc::new(Reel::new(self.file(&key, &proxy_ext()), m.fps.clamp(1.0, 60.0))));
        let a = Arc::new(Asset {
            key: key.clone(),
            media: m.clone(),
            proxy,
            pcm: Default::default(),
            clean: Default::default(),
            image: Default::default(),
            motion: Default::default(),
            matte: Default::default(),
            transcript: Default::default(),
            words: Default::default(),
            scenes: Default::default(),
            faces: Default::default(),
            error: Default::default(),
            started: Default::default(),
        });
        w.insert(key.clone(), a.clone());
        drop(w);
        self.load_cached(&a);
        self.prepare(&a);
        a
    }
    /// Buka ulang semua media, misalnya sesudah mode proxy diganti.
    pub fn reload(&self) {
        self.assets.write().unwrap().clear();
        let mut c = self.frames.lock().unwrap();
        c.map.clear();
        c.queue.clear();
        c.bytes = 0;
        drop(c);
        self.ping();
    }
    fn load_cached(&self, a: &Asset) {
        if let Ok(b) = std::fs::read(self.file(&a.key, "transcript.json")) {
            *a.transcript.write().unwrap() = serde_json::from_slice(&b).ok().map(Arc::new);
        }
        if let Ok(b) = std::fs::read(self.file(&a.key, "words.json")) {
            *a.words.write().unwrap() = serde_json::from_slice(&b).ok().map(Arc::new);
        }
        if let Ok(b) = std::fs::read(self.file(&a.key, "scenes.json")) {
            *a.scenes.write().unwrap() = serde_json::from_slice(&b).ok().map(Arc::new);
        }
        if let Ok(b) = std::fs::read(self.file(&a.key, "motion.json")) {
            *a.motion.write().unwrap() = serde_json::from_slice(&b).ok().map(Arc::new);
        }
        if let Some(f) = crate::wajah::Faces::load(&self.file(&a.key, "faces")) {
            *a.faces.write().unwrap() = Some(Arc::new(f));
        }
        if a.media.kind != MediaKind::Audio {
            let r = Reel::new(self.file(&a.key, "matte"), a.proxy.as_ref().map_or(1.0, |p| p.fps));
            if r.open_done() {
                *a.matte.write().unwrap() = Some(Arc::new(r));
            }
        }
        if let Ok(p) = Pcm::open(&self.file(&a.key, "clean.pcm")) {
            *a.clean.write().unwrap() = Some(Arc::new(p));
        }
    }
    /// Jalankan pekerjaan latar sekali per nama; batal/gagal bisa dicoba lagi.
    pub fn job(self: &Arc<Self>, a: &Arc<Asset>, name: &'static str, label: String, f: impl FnOnce(&Arc<Library>, &Arc<Asset>, &Job) -> Result<()> + Send + 'static) {
        if !a.started.lock().unwrap().insert(name) {
            return;
        }
        let job = self.track_job(label);
        let (l, a) = (self.clone(), a.clone());
        std::thread::spawn(move || {
            let r = {
                let _g = l.gate.enter();
                if job.cancelled() { Err(anyhow!("Dibatalkan")) } else { std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&l, &a, &job))).unwrap_or_else(|_| Err(anyhow!("Terjadi galat di dalam program"))) }
            };
            if let Err(e) = r {
                a.started.lock().unwrap().remove(name);
                if !job.cancelled() {
                    *job.error.lock().unwrap() = Some(format!("{e:#}"));
                }
            }
            job.finished.store(true, Release);
            l.ping();
        });
    }
    pub fn track_job(&self, label: String) -> Arc<Job> {
        let j = Arc::new(Job { id: FRAME_ID.fetch_add(1, Relaxed), label, progress: AtomicU32::new(0), cancel: AtomicBool::new(false), finished: AtomicBool::new(false), error: Mutex::new(None) });
        let mut v = self.jobs.lock().unwrap();
        v.retain(|j| !j.finished.load(Acquire) || j.error.lock().unwrap().is_some());
        v.push(j.clone());
        j
    }
    /// Tandai pekerjaan boleh dijalankan lagi nanti.
    pub fn finish(&self, a: &Asset, name: &str) {
        a.started.lock().unwrap().remove(name);
    }
    pub fn is_running(&self, a: &Asset, name: &str) -> bool {
        a.started.lock().unwrap().contains(name)
    }

    fn prepare(self: &Arc<Self>, a: &Arc<Asset>) {
        let m = &a.media;
        if m.kind == MediaKind::Image {
            self.job(a, "image", format!("Membuka {}", m.name), |_, a, _| {
                let f = load_image(Path::new(&a.media.path), 4096)?;
                *a.image.write().unwrap() = Some(Arc::new(f));
                Ok(())
            });
        }
        if m.has_audio {
            match Pcm::open(&self.file(&a.key, "pcm")) {
                Ok(p) => *a.pcm.write().unwrap() = Some(Arc::new(p)),
                Err(_) => self.job(a, "pcm", format!("Audio {}", m.name), |l, a, j| l.make_pcm(a, j)),
            }
        }
        if let Some(p) = &a.proxy
            && !p.open_done()
        {
            self.job(a, "proxy", format!("Proxy {}", m.name), |l, a, j| l.make_proxy(a, j));
        }
    }
    fn make_pcm(&self, a: &Asset, j: &Job) -> Result<()> {
        let (tmp, out) = (self.file(&a.key, "pcm.part"), self.file(&a.key, "pcm"));
        let mut c = tool("ffmpeg")?;
        background(&mut c).args(["-v", "error", "-i"]).arg(&a.media.path);
        c.args(["-map", "0:a:0", "-vn", "-af", "aresample=48000:async=1:first_pts=0", "-ac", "2", "-f", "s16le", "-"]);
        let mut f = std::io::BufWriter::new(File::create(&tmp)?);
        let total = (secs(a.media.duration) * 192_000.0).max(1.0);
        let mut n = 0u64;
        run_stream(c, &j.cancel, |b| {
            n += b.len() as u64;
            j.set((n as f64 / total) as f32);
            Ok(f.write_all(b)?)
        })?;
        f.flush()?;
        drop(f);
        std::fs::rename(&tmp, &out)?;
        *a.pcm.write().unwrap() = Some(Arc::new(Pcm::open(&out)?));
        Ok(())
    }
    fn make_proxy(&self, a: &Arc<Asset>, j: &Job) -> Result<()> {
        let reel = a.proxy.clone().unwrap();
        let (w, h) = proxy_size(a.media.width, a.media.height);
        let total = (secs(a.media.duration) * reel.fps).max(1.0);
        let mut err = None;
        // Coba dekoder GPU dulu; kalau gagal, ulang dengan CPU.
        for hw in [true, false] {
            let mut c = tool("ffmpeg")?;
            background(&mut c).args(["-v", "error"]);
            if hw {
                c.args(["-hwaccel", "auto"]);
            }
            c.arg("-i").arg(&a.media.path).args(["-map", "0:v:0", "-an", "-vf"]);
            c.arg(video_filter(&a.media, reel.fps, w, h, "bt601", "pc") + ",format=yuvj420p");
            c.args(["-c:v", "mjpeg", "-q:v", "4", "-f", "mjpeg", "-"]);
            *reel.offsets.write().unwrap() = vec![0];
            let mut wr = ReelWriter::new(reel.clone())?;
            let mut last = 0;
            let r = run_stream(c, &j.cancel, |b| {
                wr.feed(b)?;
                let n = reel.len();
                j.set(n as f32 / total as f32);
                if n > last + 30 || last == 0 {
                    last = n;
                    self.ping();
                }
                Ok(())
            });
            match r.and_then(|_| wr.finish()) {
                Ok(()) => return Ok(()),
                Err(e) if j.cancelled() => return Err(e),
                Err(e) => err = Some(e),
            }
        }
        let e = err.unwrap();
        *a.error.lock().unwrap() = Some(format!("{e:#}"));
        Err(e)
    }

    // ---------- Cache frame ----------

    fn decode_one(&self) {
        let (reel, i) = {
            let c = self.frames.lock().unwrap();
            let (mut c, _) = self.wake.wait_timeout_while(c, std::time::Duration::from_millis(500), |c| c.queue.is_empty()).unwrap();
            let Some((r, i)) = c.queue.pop() else { return };
            let k = FrameKey(r.id, i);
            if c.map.contains_key(&k) || !c.busy.insert(k) {
                return;
            }
            (r, i)
        };
        let k = FrameKey(reel.id, i);
        let f = reel.decode(i);
        let mut c = self.frames.lock().unwrap();
        c.busy.remove(&k);
        let mut decoded = false;
        if let Ok(f) = f {
            decoded = true;
            c.bytes += f.data.len();
            c.clock += 1;
            let t = c.clock;
            c.map.insert(k, (Arc::new(f), t));
            if c.bytes > CACHE_BYTES {
                let mut v: Vec<_> = c.map.iter().map(|(k, (_, t))| (*t, *k)).collect();
                v.sort_by_key(|x| x.0);
                for (_, k) in v {
                    if c.bytes < CACHE_BYTES * 3 / 4 {
                        break;
                    }
                    if let Some((f, _)) = c.map.remove(&k) {
                        c.bytes -= f.data.len();
                    }
                }
            }
        }
        drop(c);
        if decoded {
            self.generation.fetch_add(1, Release);
        }
        if let Some(f) = &*self.notify.read().unwrap() {
            f();
        }
    }
    /// Frame dari cache; bila belum ada, diminta di latar dan frame terdekat dikembalikan.
    /// Nilai kedua = benar jika frame-nya tepat.
    pub fn frame(&self, reel: &Arc<Reel>, i: usize) -> (Option<Arc<Frame>>, bool) {
        let n = reel.len();
        if n == 0 {
            return (None, false);
        }
        let exact = i < n || reel.done.load(Acquire);
        let i = i.min(n - 1);
        let mut c = self.frames.lock().unwrap();
        c.clock += 1;
        let t = c.clock;
        let k = FrameKey(reel.id, i);
        if let Some(e) = c.map.get_mut(&k) {
            e.1 = t;
            return (Some(e.0.clone()), exact);
        }
        if !c.busy.contains(&k) {
            if let Some(pos) = c.queue.iter().position(|q| q.0.id == reel.id && q.1 == i) {
                c.queue.remove(pos);
            }
            if c.queue.len() > 64 {
                c.queue.drain(..32);
            }
            c.queue.push((reel.clone(), i));
            self.wake.notify_one();
        }
        let near = (1..=45).find_map(|d| i.checked_sub(d).and_then(|j| c.map.get(&FrameKey(reel.id, j))).or_else(|| c.map.get(&FrameKey(reel.id, i + d))));
        (near.map(|e| e.0.clone()), false)
    }
    /// Siapkan frame berikutnya sebelum diputar.
    pub fn prefetch(&self, reel: &Arc<Reel>, range: std::ops::Range<usize>) {
        let n = reel.len();
        let mut c = self.frames.lock().unwrap();
        for i in range.rev() {
            let k = FrameKey(reel.id, i);
            if i < n && !c.map.contains_key(&k) && !c.busy.contains(&k) && !c.queue.iter().any(|q| q.0.id == reel.id && q.1 == i) {
                c.queue.push((reel.clone(), i));
            }
        }
        self.wake.notify_all();
    }

    /// Tunggu sampai semua pekerjaan selesai (untuk ekspor dan tes).
    pub fn wait_ready(&self, a: &Asset, cancel: &AtomicBool) -> Result<()> {
        loop {
            if cancel.load(Relaxed) {
                bail!("Dibatalkan");
            }
            let audio = !a.media.has_audio || a.pcm.read().unwrap().is_some();
            let image = a.media.kind != MediaKind::Image || a.image.read().unwrap().is_some();
            if audio && image {
                return Ok(());
            }
            let s = a.started.lock().unwrap();
            if (!audio && !s.contains("pcm")) || (!image && !s.contains("image")) {
                bail!("{} tidak bisa dibaca", a.media.name);
            }
            drop(s);
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    }
    pub fn wait_proxy(&self, a: &Asset, cancel: &AtomicBool) -> Result<Arc<Reel>> {
        let r = a.proxy.clone().ok_or_else(|| anyhow!("Hanya untuk klip video"))?;
        while !r.done.load(Acquire) {
            if cancel.load(Relaxed) {
                bail!("Dibatalkan");
            }
            if !a.started.lock().unwrap().contains("proxy") {
                bail!("Proxy {} gagal dibuat", a.media.name);
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        Ok(r)
    }
    pub fn new_reel(&self, a: &Asset, ext: &str, fps: f64) -> Arc<Reel> {
        Arc::new(Reel::new(self.file(&a.key, ext), fps))
    }
    pub fn cache_size(&self) -> u64 {
        std::fs::read_dir(&self.dir).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0)
    }
}

/// Layanan analisis untuk perintah editor.
pub struct LibServices(pub Arc<Library>);
impl LibServices {
    fn sound(&self, m: &Media) -> Result<Arc<Pcm>> {
        self.0.asset(m).pcm.read().unwrap().clone().ok_or_else(|| anyhow!("Audio {} masih disiapkan, coba lagi sebentar", m.name))
    }
    /// Satu gambar dari proxy atau file gambar.
    pub fn picture(&self, m: &Media, t: Ticks) -> Result<Arc<Frame>> {
        let a = self.0.asset(m);
        if let Some(r) = &a.proxy {
            if r.is_empty() {
                bail!("{} masih disiapkan, coba lagi sebentar", m.name);
            }
            return Ok(Arc::new(r.decode(r.index(t).min(r.len() - 1))?));
        }
        a.image.read().unwrap().clone().ok_or_else(|| anyhow!("{} masih disiapkan, coba lagi sebentar", m.name))
    }
}
impl crate::commands::Services for LibServices {
    fn silences(&self, m: &Media, thr: f32, min: Ticks) -> Result<Vec<(Ticks, Ticks)>> {
        let a = self.0.asset(m);
        let p = a.pcm.read().unwrap().clone().ok_or_else(|| anyhow!("Audio {} masih disiapkan, coba lagi sebentar", m.name))?;
        Ok(crate::analysis::silences(&p, thr, min))
    }
    fn beats(&self, m: &Media) -> Result<Vec<Ticks>> {
        Ok(crate::sound::beats(&*self.sound(m)?))
    }
    fn scenes(&self, m: &Media) -> Result<Vec<Ticks>> {
        let s = self.0.asset(m).scenes.read().unwrap().clone();
        Ok(s.ok_or_else(|| anyhow!("Adegan {} belum dianalisis", m.name))?.to_vec())
    }
    fn auto_color(&self, m: &Media, t: Ticks) -> Result<ColorAdj> {
        Ok(crate::look::auto_color(&*self.picture(m, t)?))
    }
    fn match_color(&self, a: (&Media, Ticks), b: (&Media, Ticks)) -> Result<[Vec<[f32; 2]>; 4]> {
        Ok(crate::look::match_color(&*self.picture(a.0, a.1)?, &*self.picture(b.0, b.1)?))
    }
    fn audio_offset(&self, a: &Media, b: &Media) -> Result<Ticks> {
        crate::sound::offset(&*self.sound(a)?, &*self.sound(b)?).ok_or_else(|| anyhow!("Suara kedua klip tidak cocok satu sama lain"))
    }
    fn transcript(&self, m: &Media) -> Result<Vec<(Ticks, Ticks, String)>> {
        let a = self.0.asset(m);
        let t = a.transcript.read().unwrap().clone().ok_or_else(|| anyhow!("Transkrip {} belum dibuat", m.name))?;
        Ok(t.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Issue #15: selama proxy dibuat, ujungnya dulu dibuat ulang untuk setiap gambar baru, di thread layar.
    #[test]
    fn gambar_kecil_tidak_dibuat_ulang_selama_proxy_bertambah() {
        let r = Reel::new(PathBuf::new(), 30.0);
        // Film di timeline: 20 gambar kecil sepanjang 60 detik.
        let film: Vec<Ticks> = (0..20).map(|i| ticks(i as f64 * 3.0 + 1.5)).collect();
        let mut dibuat = std::collections::HashSet::new();
        for i in 1..=1790u64 {
            r.offsets.write().unwrap().push(i);
            for t in &film {
                if let Some(k) = r.wakil(*t) {
                    assert!(k < r.len(), "gambar {k} belum ada");
                    dibuat.insert(k);
                }
            }
        }
        println!("  {} gambar kecil dibuat untuk {} tempat", dibuat.len(), film.len());
        assert_eq!(dibuat.len(), film.len());
        // Proxy sering berakhir sedikit lebih awal dari videonya: setelah selesai, ujungnya memakai gambar terakhir.
        let ujung = ticks(59.99);
        assert_eq!(r.wakil(ujung), None);
        r.done.store(true, Release);
        assert_eq!(r.wakil(ujung), Some(1789));
        assert_eq!(Reel::new(PathBuf::new(), 30.0).wakil(0), None);
    }
}
