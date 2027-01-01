//! Ekspor: dekode sumber asli, gabung di GPU, kodekan dengan NVENC/AMF/VideoToolbox/MediaCodec/CPU.
use crate::audio::Mixer;
use crate::compositor::{Compositor, Group, Item, Nv12, Tex, align, new_texture};
use crate::media::{Frame, Library, Running, spawn, tail, tool, video_filter};
use crate::model::*;
use crate::scene::{Layer, Source, evaluate, fitted};
use crate::text::TextRenderer;
use anyhow::{Context, Result, anyhow, bail};
use eframe::wgpu;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Codec {
    H264,
    Hevc,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Engine {
    Nvenc,
    Amf,
    VideoToolbox,
    MediaCodec,
    Cpu,
}
impl Engine {
    /// Yang mungkin ada di sistem ini.
    pub const ALL: &[Engine] = if cfg!(target_os = "android") {
        &[Engine::MediaCodec, Engine::Cpu]
    } else if cfg!(target_os = "macos") {
        &[Engine::VideoToolbox, Engine::Cpu]
    } else {
        &[Engine::Nvenc, Engine::Amf, Engine::Cpu]
    };
    pub fn label(self) -> &'static str {
        match self {
            Engine::Nvenc => "NVIDIA (NVENC)",
            Engine::Amf => "AMD (AMF)",
            Engine::VideoToolbox => "Apple (VideoToolbox)",
            Engine::MediaCodec => "Chip video HP",
            Engine::Cpu => "Prosesor (CPU)",
        }
    }
    fn encoder(self, c: Codec) -> &'static str {
        match (self, c) {
            (Engine::Nvenc, Codec::H264) => "h264_nvenc",
            (Engine::Nvenc, Codec::Hevc) => "hevc_nvenc",
            (Engine::Amf, Codec::H264) => "h264_amf",
            (Engine::Amf, Codec::Hevc) => "hevc_amf",
            (Engine::VideoToolbox, Codec::H264) => "h264_videotoolbox",
            (Engine::VideoToolbox, Codec::Hevc) => "hevc_videotoolbox",
            (Engine::MediaCodec, Codec::H264) => "h264_mediacodec",
            (Engine::MediaCodec, Codec::Hevc) => "hevc_mediacodec",
            (Engine::Cpu, Codec::H264) => "libx264",
            (Engine::Cpu, Codec::Hevc) => "libx265",
        }
    }
}

/// Sisi pendek: 480p sampai 8K.
pub const SIZES: [(u32, &str); 6] = [(480, "480p"), (720, "720p"), (1080, "1080p"), (1440, "2K"), (2160, "4K"), (4320, "8K")];
/// Ukuran gambar hasil ekspor.
pub fn canvas(p: &Project, short: u32) -> (u32, u32) {
    let (w, h) = p.ratio.size(short);
    // Batas GPU dan encoder: 8192 piksel.
    let k = (8192.0 / w.max(h) as f64).min(1.0);
    let e = |v: u32| ((v as f64 * k / 2.0) as u32 * 2).max(2);
    if k < 1.0 { (e(w), e(h)) } else { (w, h) }
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub path: PathBuf,
    pub short: u32,
    pub fps: u32,
    pub codec: Codec,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    /// None = pilih otomatis, GPU dulu lalu CPU.
    pub engine: Option<Engine>,
}

pub fn recommended_kbps(short: u32, fps: u32, codec: Codec) -> u32 {
    let base = match short {
        ..=480 => 3000,
        481..=720 => 6000,
        721..=1080 => 12000,
        1081..=1440 => 22000,
        1441..=2160 => 45000,
        _ => 120000,
    };
    let f = if fps > 30 { 1.5 } else { 1.0 };
    let c = if codec == Codec::Hevc { 0.65 } else { 1.0 };
    ((base as f64 * f * c / 500.0).round() * 500.0) as u32
}
pub fn estimate_bytes(s: &Settings, seconds: f64) -> u64 {
    ((s.video_kbps + s.audio_kbps) as f64 * 125.0 * seconds) as u64 + 100_000
}
pub fn free_bytes(p: &Path) -> Option<u64> {
    let dir = p.ancestors().find(|a| a.is_dir())?;
    crate::sistem::free_bytes(dir)
}

/// Mesin yang benar-benar bisa mengodekan di komputer ini (dicoba sungguhan, sekali).
pub fn engines(codec: Codec) -> Vec<Engine> {
    static C: OnceLock<[Vec<Engine>; 2]> = OnceLock::new();
    let all = C.get_or_init(|| {
        [Codec::H264, Codec::Hevc].map(|c| {
            let run = |e: Engine| {
                let Ok(mut t) = tool("ffmpeg") else { return false };
                t.args(["-v", "error", "-f", "lavfi", "-i", "color=black:s=640x360:r=30", "-frames:v", "3", "-pix_fmt", "nv12", "-c:v", e.encoder(c), "-f", "null", "-"]);
                t.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                t.spawn().is_ok_and(|mut c| ended(&mut c, Duration::from_secs(20)))
            };
            std::thread::scope(|s| {
                let h: Vec<_> = Engine::ALL.iter().map(|&e| (e, s.spawn(move || run(e)))).collect();
                h.into_iter().filter_map(|(e, h)| h.join().unwrap_or(false).then_some(e)).collect()
            })
        })
    });
    all[(codec == Codec::Hevc) as usize].clone()
}

/// Tunggu program selesai dengan baik; yang macet dihentikan.
fn ended(c: &mut std::process::Child, limit: Duration) -> bool {
    let t = Instant::now();
    loop {
        match c.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if t.elapsed() < limit => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = c.kill();
                let _ = c.wait();
                return false;
            }
        }
    }
}

#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
    pub stage: Mutex<String>,
}
impl Progress {
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Relaxed);
        if t == 0 { 0.0 } else { self.done.load(Relaxed) as f32 / t as f32 }
    }
    fn stage(&self, s: impl Into<String>) {
        *self.stage.lock().unwrap() = s.into();
    }
    fn check(&self) -> Result<()> {
        if self.cancel.load(Relaxed) {
            bail!("Ekspor dibatalkan");
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub path: PathBuf,
    pub engine: Engine,
    pub frames: u64,
    pub size: (u32, u32),
    pub bytes: u64,
    pub seconds: f64,
    pub notes: Vec<String>,
}

// ---------- Dekoder ----------

struct Decoder {
    run: Running,
    rx: Receiver<Vec<u8>>,
    fps: f64,
    w: u32,
    h: u32,
    next: usize,
    back: std::sync::mpsc::Sender<Vec<u8>>,
    cur: Option<Arc<Nv12>>,
    ended: bool,
}
static NV_ID: AtomicU64 = AtomicU64::new(1);

impl Decoder {
    fn start(m: &Media, from: Ticks, w: u32, h: u32) -> Result<Decoder> {
        let fps = m.fps.clamp(1.0, 240.0);
        let first = ((secs(from) * fps + 1e-3).floor() as usize).min(((secs(m.duration) * fps) as usize).saturating_sub(1));
        let mut c = tool("ffmpeg")?;
        c.args(["-v", "error"]);
        if first > 0 {
            // Sedikit sebelum frame yang dituju, agar pembulatan tidak melewatinya.
            c.args(["-ss", &format!("{:.6}", first as f64 / fps - 0.0005)]);
        }
        c.arg("-i").arg(&m.path).args(["-map", "0:v:0", "-an", "-sn", "-vf"]);
        c.arg(video_filter(m, fps, w, h, "bt709", "tv") + ",format=nv12").args(["-f", "rawvideo", "-"]);
        let mut run = spawn(c, false, true)?;
        let (tx, rx) = sync_channel(3);
        let mut out = run.output.take().unwrap();
        let size = (w * h * 3 / 2) as usize;
        let (back, pool) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            loop {
                // Memori dipakai ulang: alokasi 12 MB per frame memperlambat pembacaan 4K.
                let mut b = pool.try_recv().unwrap_or_else(|_| vec![0u8; size]);
                if out.read_exact(&mut b).is_err() || tx.send(b).is_err() {
                    return;
                }
            }
        });
        Ok(Decoder { run, rx, back, fps, w, h, next: first, cur: None, ended: false })
    }
    fn frame(&mut self, t: Ticks, name: &str) -> Result<Arc<Nv12>> {
        let want = (secs(t.max(0)) * self.fps + 1e-3).floor() as usize;
        while !self.ended && (self.cur.is_none() || self.next <= want) {
            match self.rx.recv() {
                Ok(data) => {
                    if let Some(old) = self.cur.take().and_then(Arc::into_inner) {
                        let _ = self.back.send(old.data);
                    }
                    self.cur = Some(Arc::new(Nv12 { id: NV_ID.fetch_add(1, Relaxed), w: self.w, h: self.h, data }));
                    self.next += 1;
                }
                // Habis: tahan frame terakhir.
                Err(_) => {
                    self.ended = true;
                    if self.cur.is_none() {
                        bail!("{name} tidak bisa dibaca: {}", tail(&self.run.wait()?.1));
                    }
                }
            }
        }
        self.cur.clone().ok_or_else(|| anyhow!("{name} tidak bisa dibaca"))
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        let _ = self.run.child.kill();
        let _ = self.run.child.wait();
    }
}

/// Ukuran dekode: cukup besar untuk kanvas, tidak pernah lebih besar dari sumber.
fn decode_size(p: &Project, l: &Layer, m: &Media, cw: u32) -> (u32, u32) {
    let (w, _) = fitted(p.ratio.aspect() as f32, m.width as f32 / m.height.max(1) as f32, l.crop);
    let need = w * cw as f32 * l.reach / (1.0 - l.crop.left - l.crop.right).max(0.01);
    let k = (need / m.width.max(1) as f32).clamp(0.02, 1.0).min(8192.0 / m.width.max(m.height).max(1) as f32);
    let e = |v: u32| ((v as f32 * k / 2.0).round() as u32 * 2).max(2);
    (e(m.width), e(m.height))
}

/// Menggambar satu waktu timeline memakai media asli. Dipakai ekspor dan tes.
pub struct Renderer<'a> {
    p: &'a Project,
    lib: &'a Arc<Library>,
    pub comp: Compositor,
    text: TextRenderer,
    looks: crate::look::Looks,
    decoders: HashMap<u64, Decoder>,
    mattes: HashMap<u64, (usize, Arc<Frame>)>,
    rupa: crate::rupa::Rupa,
    pub w: u32,
    pub h: u32,
}
impl<'a> Renderer<'a> {
    pub fn new(p: &'a Project, lib: &'a Arc<Library>, w: u32, h: u32) -> Result<Self> {
        Ok(Self::with(p, lib, w, h, Compositor::headless()?))
    }
    /// Seperti `new`, memakai GPU yang sudah siap.
    pub fn with(p: &'a Project, lib: &'a Arc<Library>, w: u32, h: u32, comp: Compositor) -> Self {
        Renderer { p, lib, comp, text: TextRenderer::new(), looks: Default::default(), decoders: HashMap::new(), mattes: HashMap::new(), rupa: Default::default(), w, h }
    }
    fn open(&mut self, l: &Layer, m: &Media, t: Ticks) -> Result<()> {
        if !self.decoders.contains_key(&l.clip) {
            let (w, h) = decode_size(self.p, l, m, self.w);
            self.decoders.insert(l.clip, Decoder::start(m, t, w, h)?);
        }
        Ok(())
    }
    /// Siapkan gambar untuk satu lapisan, termasuk isi klip gabungan.
    fn item(&mut self, l: Layer) -> Result<Item> {
        let (mut maps, mut matte) = (None, None);
        let tex = match &l.source {
            Source::Text(s) => Tex::Rgba(self.text.render(s, self.w, self.h, l.scale, l.reveal, l.progress)),
            Source::Adjust => Tex::Backdrop,
            Source::Group(v) => {
                let passes = v.iter().map(|v| v.iter().map(|l| self.item(l.clone())).collect()).collect::<Result<_>>()?;
                Tex::Group(Arc::new(Group { passes, w: self.w, h: self.h }))
            }
            Source::Media { media, time } => {
                let a = self.lib.asset(media);
                let tex = if media.kind == MediaKind::Image {
                    if l.needs_matte() {
                        if !self.mattes.contains_key(&l.clip) {
                            let r = a.matte.read().unwrap().clone().ok_or_else(|| anyhow!("Hapus latar untuk {} belum siap", media.name))?;
                            self.mattes.insert(l.clip, (0, Arc::new(r.decode(0)?)));
                        }
                        matte = Some(self.mattes[&l.clip].1.clone());
                    }
                    Tex::Rgba(a.image.read().unwrap().clone().ok_or_else(|| anyhow!("{} belum siap", media.name))?)
                } else {
                    self.open(&l, media, *time)?;
                    let f = self.decoders.get_mut(&l.clip).unwrap().frame(*time, &media.name)?;
                    if l.needs_matte() {
                        let r = a.matte.read().unwrap().clone().ok_or_else(|| anyhow!("Hapus latar untuk {} belum siap", media.name))?;
                        let i = r.index(*time).min(r.len().saturating_sub(1));
                        if self.mattes.get(&l.clip).is_none_or(|m| m.0 != i) {
                            self.mattes.insert(l.clip, (i, Arc::new(r.decode(i)?)));
                        }
                        matte = Some(self.mattes[&l.clip].1.clone());
                    }
                    Tex::Nv12(f)
                };
                let faces = a.faces.read().unwrap().clone();
                maps = self.rupa.get(l.clip, &l.figure, media, *time, faces.as_ref(), matte.as_deref());
                tex
            }
        };
        let lut = self.looks.get(&l)?;
        Ok(Item { layer: l, tex, matte, lut, maps })
    }
    pub fn draw(&mut self, at: Ticks, target: &wgpu::Texture) -> Result<()> {
        let layers = evaluate(self.p, at, Some(self.lib));
        let ahead = evaluate(self.p, at + TPS / 2, Some(self.lib));
        let used: std::collections::HashSet<u64> = layers.iter().chain(&ahead).flat_map(|l| l.leaves()).map(|l| l.clip).collect();
        self.decoders.retain(|id, _| used.contains(id));
        self.mattes.retain(|id, _| used.contains(id));
        let items = layers.into_iter().map(|l| self.item(l)).collect::<Result<Vec<_>>>()?;
        self.comp.render(&items, self.p.background, target);
        // Buka dekoder klip berikutnya lebih awal supaya tidak tersendat.
        for l in ahead.iter().flat_map(|l| l.leaves()) {
            if let Source::Media { media, .. } = &l.source
                && media.kind == MediaKind::Video
                && !self.decoders.contains_key(&l.clip)
            {
                // Cari saat klip pertama kali terlihat, dan waktu sumbernya saat itu.
                let seen = |t: Ticks| {
                    let v = evaluate(self.p, t, None);
                    v.iter().flat_map(|l| l.leaves()).find(|x| x.clip == l.clip).and_then(|x| if let Source::Media { time, .. } = &x.source { Some(*time) } else { None })
                };
                let (mut a, mut b) = (at, at + TPS / 2);
                while b - a > 1 {
                    let mid = (a + b) / 2;
                    if seen(mid).is_some() { b = mid } else { a = mid }
                }
                let t = seen(b).unwrap_or(0);
                self.open(l, media, t)?;
            }
        }
        Ok(())
    }
    /// Satu gambar RGBA (untuk tes).
    pub fn still(&mut self, at: Ticks) -> Result<Vec<u8>> {
        self.decoders.clear();
        let t = self.comp.target(self.w, self.h);
        self.draw(at, &t)?;
        self.comp.read(&t)
    }
}

// ---------- Ekspor ----------

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Mulai pekerjaan latar yang dibutuhkan efek, lalu tunggu selesai.
pub fn ensure_effects(p: &Project, lib: &Arc<Library>, cancel: &AtomicBool) -> Result<()> {
    for c in p.all_clips() {
        let Some(m) = c.media_id().and_then(|m| p.media(m)) else { continue };
        if !Path::new(&m.path).exists() {
            bail!("File media hilang: {}", m.path);
        }
        let a = lib.asset(m);
        lib.wait_ready(&a, cancel)?;
        if c.denoise_audio && !c.muted {
            crate::audio::denoise(lib, &a);
        }
        if m.kind == MediaKind::Video && c.stabilize > 0.0 {
            crate::analysis::stabilize(lib, &a);
        }
        if m.kind != MediaKind::Audio && c.needs_matte() {
            crate::matte::start(lib, &a);
        }
        if m.kind != MediaKind::Audio && c.figure.needs_faces() {
            crate::wajah::start(lib, &a);
        }
    }
    for c in p.all_clips() {
        let Some(m) = c.media_id().and_then(|m| p.media(m)) else { continue };
        let a = lib.asset(m);
        loop {
            if cancel.load(Relaxed) {
                bail!("Ekspor dibatalkan");
            }
            let video = m.kind == MediaKind::Video;
            let wait = [
                (c.denoise_audio && !c.muted && m.has_audio && a.clean.read().unwrap().is_none(), "clean"),
                (video && c.stabilize > 0.0 && a.motion.read().unwrap().is_none(), "motion"),
                (m.kind != MediaKind::Audio && c.needs_matte() && a.matte.read().unwrap().is_none(), "matte"),
                (m.kind != MediaKind::Audio && c.figure.needs_faces() && a.faces.read().unwrap().is_none(), "faces"),
            ];
            let Some((_, name)) = wait.into_iter().find(|w| w.0) else { break };
            if !lib.is_running(&a, name) {
                let e = lib.jobs.lock().unwrap().iter().rev().find_map(|j| j.error.lock().unwrap().clone());
                bail!("Efek pada {} gagal disiapkan: {}", m.name, e.unwrap_or_default());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    Ok(())
}

pub fn run(p: &Project, lib: &Arc<Library>, s: &Settings, pr: &Progress) -> Result<Report> {
    let started = Instant::now();
    let dur = p.duration();
    if dur == 0 {
        bail!("Timeline masih kosong");
    }
    for m in &p.media {
        if same_file(&s.path, Path::new(&m.path)) {
            bail!("Nama file ini milik media asli. Pilih nama lain supaya file asli tidak tertimpa.");
        }
    }
    let dir = s.path.parent().filter(|d| !d.as_os_str().is_empty()).ok_or_else(|| anyhow!("Pilih folder tujuan"))?;
    std::fs::create_dir_all(dir).context("Folder tujuan tidak bisa dipakai")?;
    // Hasil disusun di file sementara, jadi butuh ruang untuk hasil plus indeksnya.
    // Di HP hasilnya lalu disalin ke galeri.
    let need = estimate_bytes(s, secs(dur)) * if crate::sistem::PONSEL { 215 } else { 115 } / 100 + 50_000_000;
    if let Some(free) = free_bytes(&s.path)
        && free < need
    {
        bail!("Ruang disk kurang: butuh sekitar {}, tersisa {}", human(need), human(free));
    }
    let wav = lib.dir.join(format!("mix-{}.f32", crate::store::new_id()));
    let audio_need = (secs(dur) * 384_000.0) as u64 + 50_000_000;
    if free_bytes(&wav).is_some_and(|f| f < audio_need) {
        bail!("Ruang disk untuk file sementara kurang: butuh sekitar {}", human(audio_need));
    }

    pr.stage("Menyiapkan media dan efek");
    ensure_effects(p, lib, &pr.cancel)?;
    let frames = (dur as u64 * s.fps as u64).div_ceil(TPS as u64).max(1);
    pr.stage("Mencampur audio");
    let part = s.path.with_extension(if mov(&s.path) { "part.mov" } else { "part.mp4" });
    let _clean = Cleanup(vec![wav.clone(), part.clone(), part.with_extension("ts")]);
    write_mix(p, lib, &wav, (frames as i128 * SAMPLE_RATE as i128 / s.fps as i128) as i64, pr)?;

    let avail = engines(s.codec);
    let mut order: Vec<Engine> = s.engine.into_iter().collect();
    order.extend(avail.iter().filter(|e| s.engine != Some(**e)));
    if !order.contains(&Engine::Cpu) {
        order.push(Engine::Cpu);
    }
    let (w, h) = canvas(p, s.short);
    // Chip H.264 di kartu grafis berhenti di 4096 piksel.
    if s.codec == Codec::H264 && w.max(h) > 4096 {
        order.retain(|e| *e == Engine::Cpu);
    }
    let mut notes = vec![];
    for e in order {
        pr.done.store(0, Relaxed);
        pr.total.store(frames, Relaxed);
        pr.stage(format!("Mengekspor dengan {}", e.label()));
        match encode(p, lib, s, e, &wav, &part, frames, pr) {
            Ok(size) => {
                std::fs::rename(&part, &s.path).context("Hasil ekspor tidak bisa disimpan. Mungkin file lama sedang dibuka.")?;
                let bytes = s.path.metadata().map_or(0, |m| m.len());
                return Ok(Report { path: s.path.clone(), engine: e, frames, size, bytes, seconds: started.elapsed().as_secs_f64(), notes });
            }
            Err(Fail::Encoder(m)) => {
                pr.check()?;
                notes.push(format!("{} gagal: {m}", e.label()));
            }
            Err(Fail::Fatal(e)) => return Err(e),
        }
    }
    bail!("Semua encoder gagal. {}", notes.join("; "))
}

pub fn human(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{:.0} MB", (b as f64 / 1e6).max(1.0)) }
}

/// Akhiran .mov berarti kemasan QuickTime.
fn mov(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov"))
}

/// Ekspor suaranya saja, tanpa gambar.
pub fn run_audio(p: &Project, lib: &Arc<Library>, path: &Path, format: crate::ubah::Format, kbps: u32, pr: &Progress) -> Result<Report> {
    let started = Instant::now();
    let dur = p.duration();
    if dur == 0 {
        bail!("Timeline masih kosong");
    }
    if p.media.iter().any(|m| same_file(path, Path::new(&m.path))) {
        bail!("Nama file ini milik media asli. Pilih nama lain supaya file asli tidak tertimpa.");
    }
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).ok_or_else(|| anyhow!("Pilih folder tujuan"))?;
    std::fs::create_dir_all(dir).context("Folder tujuan tidak bisa dipakai")?;
    let need = (secs(dur) * 384_000.0) as u64 + 50_000_000;
    let wav = lib.dir.join(format!("mix-{}.f32", crate::store::new_id()));
    if free_bytes(&wav).is_some_and(|f| f < need) || free_bytes(path).is_some_and(|f| f < need / 2) {
        bail!("Ruang disk kurang: butuh sekitar {}", human(need));
    }
    pr.stage("Menyiapkan suara");
    for c in p.all_clips().into_iter().filter(|c| !c.muted) {
        let Some(m) = c.media_id().and_then(|m| p.media(m)).filter(|m| m.has_audio) else { continue };
        if !Path::new(&m.path).exists() {
            bail!("File media hilang: {}", m.path);
        }
        let a = lib.asset(m);
        lib.wait_ready(&a, &pr.cancel)?;
        if c.denoise_audio {
            crate::audio::denoise(lib, &a);
            while a.clean.read().unwrap().is_none() {
                pr.check()?;
                if !lib.is_running(&a, "clean") && a.clean.read().unwrap().is_none() {
                    bail!("Suara {} gagal dibersihkan", m.name);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    let part = path.with_extension(format!("part.{}", format.ext()));
    let _clean = Cleanup(vec![wav.clone(), part.clone()]);
    pr.stage("Mencampur audio");
    write_mix(p, lib, &wav, dur / TICKS_PER_SAMPLE, pr)?;
    pr.stage(format!("Menyimpan {}", format.label()));
    let mut c = tool("ffmpeg")?;
    c.args(["-v", "error", "-y", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i"]).arg(&wav);
    format.sound(&mut c, kbps);
    c.arg(&part);
    crate::media::run_stream(c, &pr.cancel, |_| Ok(()))?;
    std::fs::rename(&part, path).context("Hasil ekspor tidak bisa disimpan. Mungkin file lama sedang dibuka.")?;
    Ok(Report { path: path.into(), engine: Engine::Cpu, frames: 0, size: (0, 0), bytes: path.metadata().map_or(0, |m| m.len()), seconds: started.elapsed().as_secs_f64(), notes: vec![] })
}

struct Cleanup(Vec<PathBuf>);
impl Drop for Cleanup {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn write_mix(p: &Project, lib: &Arc<Library>, out: &Path, samples: i64, pr: &Progress) -> Result<()> {
    let mix = Arc::new(Mixer::default()).build(p, lib, true)?;
    let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(out)?);
    let mut buf = vec![[0f32; 2]; 48_000];
    let mut at = 0;
    while at < samples {
        pr.check()?;
        let n = (samples - at).min(48_000) as usize;
        mix.fill(at, &mut buf[..n]);
        f.write_all(bytemuck::cast_slice(&buf[..n]))?;
        at += n as i64;
    }
    f.flush()?;
    Ok(())
}

enum Fail {
    /// Encoder ini tidak jalan: coba yang berikutnya.
    Encoder(String),
    Fatal(anyhow::Error),
}
impl From<anyhow::Error> for Fail {
    fn from(e: anyhow::Error) -> Self {
        Fail::Fatal(e)
    }
}

fn encoder_args(e: Engine, s: &Settings) -> Vec<String> {
    let k = |v: u32| format!("{v}k");
    let b = s.video_kbps;
    let mut a: Vec<String> = ["-c:v", e.encoder(s.codec), "-b:v", &k(b), "-maxrate", &k(b * 3 / 2), "-bufsize", &k(b * 2), "-g", &(s.fps * 2).to_string()].map(String::from).to_vec();
    let extra: &[&str] = match e {
        Engine::Nvenc => &["-preset", "p4", "-rc", "vbr", "-spatial-aq", "1", "-bf", "2"],
        Engine::Amf => &["-usage", "transcoding", "-quality", "balanced", "-rc", "vbr_peak"],
        Engine::VideoToolbox => &["-allow_sw", "1"],
        Engine::MediaCodec => &["-bitrate_mode", "vbr"],
        Engine::Cpu if s.codec == Codec::H264 => &["-preset", if s.short > 1080 { "veryfast" } else { "fast" }],
        Engine::Cpu => &["-preset", if s.short > 1080 { "ultrafast" } else { "veryfast" }, "-x265-params", "log-level=error"],
    };
    a.extend(extra.iter().map(|s| s.to_string()));
    if s.codec == Codec::Hevc {
        a.extend(["-tag:v".into(), "hvc1".into()]);
    } else if e != Engine::MediaCodec {
        // Banyak chip HP menolak profil yang diminta tanpa level; biarkan memilih sendiri.
        a.extend(["-profile:v".into(), "high".into()]);
    }
    a
}

fn encode(p: &Project, lib: &Arc<Library>, s: &Settings, e: Engine, wav: &Path, part: &Path, frames: u64, pr: &Progress) -> Result<(u32, u32), Fail> {
    let (w, h) = canvas(p, s.short);
    let mut c = tool("ffmpeg")?;
    c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "nv12", "-video_size", &format!("{w}x{h}"), "-framerate", &s.fps.to_string()]);
    c.args(["-color_range", "tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]);
    // FFmpeg baru (9.x di Android/macOS Homebrew) mengatur antreannya sendiri dan menolak opsi ini.
    let queue = |n: &'static str| if cfg!(any(target_os = "android", target_os = "macos")) { vec![] } else { vec!["-thread_queue_size", n] };
    c.args(queue("8")).args(["-i", "pipe:0"]);
    // Untuk MP4, FFmpeg memanasi chip HP dengan satu gambar lalu mengosongkannya, dan sebagian chip
    // macet sesudah itu. Aliran TS tidak butuh pemanasan; MP4-nya dirakit di `assemble`.
    let ts = (e == Engine::MediaCodec).then(|| part.with_extension("ts"));
    let audio = |c: &mut Command| {
        c.args(["-f", "f32le", "-ar", "48000", "-ac", "2"]).args(queue("64")).arg("-i").arg(wav);
    };
    if ts.is_none() {
        audio(&mut c);
        c.args(["-map", "0:v", "-map", "1:a"]);
    }
    c.args(encoder_args(e, s));
    if e == Engine::Cpu {
        c.args(["-pix_fmt", "yuv420p"]);
    }
    c.args(["-color_range", "tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]);
    let mp4 = |c: &mut Command| {
        if cfg!(any(target_os = "android", target_os = "macos")) {
            // Penyandi suara bawaan FFmpeg 9.1 berputar tanpa henti pada bunyi yang muncul dari hening.
            c.args(["-aac_coder", "fast"]);
        }
        c.args(["-c:a", "aac", "-b:a", &format!("{}k", s.audio_kbps), "-movflags", "+faststart", "-f", if mov(part) { "mov" } else { "mp4" }]).arg(part);
    };
    match &ts {
        Some(t) => {
            c.args(["-f", "mpegts"]).arg(t);
        }
        None => mp4(&mut c),
    }
    let mut run = spawn(c, true, false)?;
    let mut stdin = run.input.take().unwrap();
    // Penulis terpisah: GPU tidak menunggu encoder.
    let (tx, rx): (SyncSender<Vec<u8>>, Receiver<Vec<u8>>) = sync_channel(4);
    let (back, pool) = std::sync::mpsc::channel::<Vec<u8>>();
    let writer = std::thread::spawn(move || {
        for b in rx {
            if stdin.write_all(&b).is_err() {
                return false;
            }
            let _ = back.send(b);
        }
        true
    });
    let limit = ts.is_some().then(|| Duration::from_secs(20));
    let res = feed(p, lib, (w, h), s, frames, tx, &pool, pr, limit);
    // Batal, galat, atau encoder macet.
    let mut stuck = matches!(res, Ok(Fed::Stuck));
    if res.is_err() || stuck {
        let _ = run.child.kill();
    }
    let wrote = writer.join().unwrap_or(false);
    if let Some(l) = limit
        && res.is_ok()
        && !stuck
    {
        let t = Instant::now();
        ended(&mut run.child, l);
        stuck = t.elapsed() >= l;
    }
    let (ok, msg) = run.wait()?;
    res?;
    if !ok || !wrote {
        if msg.contains("No space left") {
            return Err(Fail::Fatal(anyhow!("Disk penuh saat mengekspor. Kosongkan ruang lalu coba lagi.")));
        }
        return Err(Fail::Encoder(if stuck { "berhenti merespons".into() } else { tail(&msg) }));
    }
    if let Some(t) = ts {
        pr.stage("Menyatukan gambar dan suara");
        let mut c = tool("ffmpeg")?;
        c.args(["-v", "error", "-y", "-i"]).arg(&t);
        audio(&mut c);
        let tag = if s.codec == Codec::Hevc { "hevc" } else { "h264" };
        c.args(["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-bsf:v", &format!("{tag}_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=1:video_full_range_flag=0")]);
        if s.codec == Codec::Hevc {
            c.args(["-tag:v", "hvc1"]);
        }
        mp4(&mut c);
        let mut run = spawn(c, false, false)?;
        while run.child.try_wait().context("FFmpeg tidak bisa dipantau")?.is_none() {
            if pr.cancel.load(Relaxed) {
                let _ = run.child.kill();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let (ok, msg) = run.wait()?;
        let _ = std::fs::remove_file(&t);
        pr.check()?;
        if !ok {
            return Err(Fail::Encoder(tail(&msg)));
        }
        // Chip yang diam-diam membuang gambar tidak boleh menghasilkan video terpotong.
        let mut c = tool("ffprobe")?;
        c.args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=nb_frames", "-of", "default=nk=1:nw=1"]).arg(part);
        let o = c.output().context("Hasil ekspor tidak bisa diperiksa")?;
        if String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok() != Some(frames) {
            return Err(Fail::Encoder("hasilnya tidak lengkap".into()));
        }
    }
    Ok((w, h))
}

enum Fed {
    All,
    /// Encoder menutup pipa lebih dulu.
    Closed,
    /// Encoder tidak menerima gambar lagi.
    Stuck,
}

/// Gambar semua frame. `limit`: paling lama menunggu encoder menerima satu gambar.
#[allow(clippy::too_many_arguments)]
fn feed(p: &Project, lib: &Arc<Library>, (w, h): (u32, u32), s: &Settings, frames: u64, tx: SyncSender<Vec<u8>>, pool: &Receiver<Vec<u8>>, pr: &Progress, limit: Option<Duration>) -> Result<Fed> {
    use wgpu::{BufferUsages as B, TextureFormat as F, TextureUsages as U};
    let mut r = Renderer::new(p, lib, w, h)?;
    let stride = align(w) as usize;
    let size = stride * h as usize * 3 / 2;
    let use_ = U::RENDER_ATTACHMENT | U::COPY_SRC;
    let rgba = r.comp.target(w, h);
    let (y, uv) = (new_texture(&r.comp.device, w, h, F::R8Unorm, use_), new_texture(&r.comp.device, w / 2, h / 2, F::Rg8Unorm, use_));
    let mut free: Vec<wgpu::Buffer> = (0..3).map(|_| r.comp.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size as u64, usage: B::COPY_DST | B::MAP_READ, mapped_at_creation: false })).collect();
    let mut busy: VecDeque<(wgpu::Buffer, Receiver<bool>)> = VecDeque::new();
    let n = (w * h * 3 / 2) as usize;
    let mut last_disk = Instant::now();
    let mut n_sent = 0u64;
    let mut take = |r: &Renderer, busy: &mut VecDeque<(wgpu::Buffer, Receiver<bool>)>| -> Result<Result<wgpu::Buffer, Fed>> {
        let (b, rx) = busy.pop_front().unwrap();
        loop {
            if let Ok(ok) = rx.try_recv() {
                if !ok {
                    bail!("GPU berhenti merespons");
                }
                break;
            }
            r.comp.device.poll(wgpu::PollType::wait_indefinitely())?;
        }
        let mut out = pool.try_recv().unwrap_or_default();
        out.clear();
        out.reserve(n);
        {
            let m = b.get_mapped_range(..).map_err(|e| anyhow!("{e}"))?;
            if stride == w as usize {
                out.extend_from_slice(&m[..n]);
            } else {
                for row in m.chunks(stride) {
                    out.extend_from_slice(&row[..w as usize]);
                }
            }
        }
        b.unmap();
        let t = Instant::now();
        while let Err(e) = tx.try_send(out) {
            match e {
                TrySendError::Disconnected(_) => return Ok(Err(Fed::Closed)),
                TrySendError::Full(_) if limit.is_some_and(|l| t.elapsed() > l) => return Ok(Err(Fed::Stuck)),
                TrySendError::Full(b) => out = b,
            }
            pr.check()?;
            std::thread::sleep(Duration::from_millis(1));
        }
        n_sent += 1;
        pr.done.store(n_sent, Relaxed);
        Ok(Ok(b))
    };
    for i in 0..frames {
        pr.check()?;
        if last_disk.elapsed().as_secs() >= 2 {
            last_disk = Instant::now();
            if free_bytes(&s.path).is_some_and(|f| f < 100_000_000) {
                bail!("Disk hampir penuh. Ekspor dihentikan supaya komputer tidak kehabisan ruang.");
            }
        }
        if free.is_empty() {
            match take(&r, &mut busy)? {
                Ok(b) => free.push(b),
                Err(e) => return Ok(e),
            }
        }
        let at = (i as i128 * TPS as i128 / s.fps as i128) as Ticks;
        r.draw(at, &rgba)?;
        let b = free.pop().unwrap();
        r.comp.to_nv12(&rgba, &y, &uv, &b);
        let (t, rx) = std::sync::mpsc::channel();
        b.map_async(wgpu::MapMode::Read, .., move |x| {
            let _ = t.send(x.is_ok());
        });
        busy.push_back((b, rx));
    }
    while !busy.is_empty() {
        if let Err(e) = take(&r, &mut busy)? {
            return Ok(e);
        }
    }
    Ok(Fed::All)
}
