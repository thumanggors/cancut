//! Campuran audio (dipakai pratinjau dan ekspor), ubah kecepatan, pengurang noise, dan pemutar.
use crate::media::{Library, Pcm};
use crate::model::*;
use crate::scene::transition_window;
use anyhow::{Result, anyhow, bail};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

type Stereo = [f32; 2];

/// Audio klip yang kecepatannya diubah, sudah jadi untuk rentang klip.
struct Warped {
    data: Vec<Stereo>,
}

#[derive(Default)]
pub struct Mixer {
    warped: RwLock<HashMap<String, Arc<Warped>>>,
    pending: Mutex<HashSet<String>>,
    /// Suara klip gabungan yang sudah dicampur.
    groups: RwLock<HashMap<String, Arc<Pcm>>>,
}

struct Part {
    clip: Clip,
    pcm: Arc<Pcm>,
    warped: Option<Arc<Warped>>,
    from: Ticks,
    to: Ticks,
    cross_in: Option<(Ticks, Ticks)>,
    cross_out: Option<(Ticks, Ticks)>,
}

/// Potret timeline yang siap dicampur.
pub struct Mix {
    parts: Vec<Part>,
}

fn warp_key(a: &str, c: &Clip, clean: bool) -> String {
    format!("{a}|{}|{}|{:?}|{}|{clean}|{:?}", c.src_in, c.src_out, c.speed, c.keep_pitch, c.sound)
}

impl Mixer {
    /// `wait`: hitung semua sekarang (ekspor). Tanpa itu, hasil menyusul di latar.
    pub fn build(self: &Arc<Self>, p: &Project, lib: &Arc<Library>, wait: bool) -> Result<Mix> {
        let mut parts = vec![];
        for t in p.tracks.iter().filter(|t| !t.muted && t.kind != TrackKind::Text) {
            for (i, c) in t.clips.iter().enumerate() {
                if c.muted {
                    continue;
                }
                let (pcm, akey, is_clean) = if let Content::Group(inner) = &c.content {
                    let Some((pcm, key)) = self.group(p, inner, lib, wait)? else { continue };
                    (pcm, key, false)
                } else {
                    let Some(m) = c.media_id().and_then(|m| p.media(m)).filter(|m| m.has_audio) else { continue };
                    let a = lib.asset(m);
                    let clean = if c.denoise_audio { a.clean.read().unwrap().clone() } else { None };
                    let is_clean = clean.is_some();
                    if wait && c.denoise_audio && !is_clean {
                        bail!("Audio bersih untuk {} belum siap", m.name);
                    }
                    let Some(pcm) = clean.or_else(|| a.pcm.read().unwrap().clone()) else {
                        if wait {
                            bail!("Audio {} belum siap", m.name);
                        }
                        continue;
                    };
                    (pcm, a.key.clone(), is_clean)
                };
                let mut warped = None;
                if !c.speed.is_normal() || !c.sound.is_empty() {
                    let key = warp_key(&akey, c, is_clean);
                    warped = self.warped.read().unwrap().get(&key).cloned();
                    if warped.is_none() {
                        if wait {
                            let w = Arc::new(warp(&pcm, c));
                            self.warped.write().unwrap().insert(key, w.clone());
                            warped = Some(w);
                        } else if self.pending.lock().unwrap().insert(key.clone()) {
                            let (me, pcm, c, lib) = (self.clone(), pcm.clone(), c.clone(), lib.clone());
                            std::thread::spawn(move || {
                                let w = Arc::new(warp(&pcm, &c));
                                let mut g = me.warped.write().unwrap();
                                if g.len() > 40 {
                                    g.clear();
                                }
                                g.insert(key.clone(), w);
                                drop(g);
                                me.pending.lock().unwrap().remove(&key);
                                lib.ping();
                            });
                        }
                    }
                }
                let cross_in = transition_window(t, i).filter(|w| w.2).map(|w| (w.0, w.0 + w.1));
                let cross_out = (i + 1 < t.clips.len()).then(|| transition_window(t, i + 1)).flatten().filter(|w| w.2).map(|w| (w.0, w.0 + w.1));
                parts.push(Part { from: cross_in.map_or(c.start, |x| x.0), to: cross_out.map_or(c.end(), |x| x.1), clip: c.clone(), pcm, warped, cross_in, cross_out });
            }
        }
        Ok(Mix { parts })
    }
    /// Campur isi klip gabungan menjadi satu rekaman di cache; `None` bila bisu atau belum siap.
    fn group(self: &Arc<Self>, p: &Project, inner: &[Track], lib: &Arc<Library>, wait: bool) -> Result<Option<(Arc<Pcm>, String)>> {
        use sha2::Digest;
        let sub = Project { tracks: inner.to_vec(), markers: vec![], ..p.clone() };
        let media: Vec<&Media> = sub.all_clips().into_iter().filter(|c| !c.muted).filter_map(|c| p.media(c.media_id()?)).filter(|m| m.has_audio).collect();
        if media.is_empty() {
            return Ok(None);
        }
        let mut h = sha2::Sha256::new();
        h.update(serde_json::to_vec(inner)?);
        media.iter().for_each(|m| h.update(Library::key(m)));
        let key: String = h.finalize()[..10].iter().map(|b| format!("{b:02x}")).collect();
        if let Some(g) = self.groups.read().unwrap().get(&key) {
            return Ok(Some((g.clone(), key)));
        }
        let file = lib.file(&key, "grup.pcm");
        let make = {
            let (me, lib, key, sub, file) = (self.clone(), lib.clone(), key.clone(), sub.clone(), file.clone());
            move || -> Result<Arc<Pcm>> {
                if !file.exists() {
                    let mix = me.build(&sub, &lib, true)?;
                    let tmp = lib.file(&key, &format!("grup-{}.part", crate::store::new_id()));
                    let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
                    let (n, mut at) = (sub.duration() / TICKS_PER_SAMPLE + 1, 0);
                    let mut buf = vec![[0f32; 2]; 48_000];
                    while at < n {
                        let k = (n - at).min(48_000) as usize;
                        mix.fill(at, &mut buf[..k]);
                        let b: Vec<i16> = buf[..k].iter().flatten().map(|v| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16).collect();
                        f.write_all(bytemuck::cast_slice(&b))?;
                        at += k as i64;
                    }
                    f.flush()?;
                    drop(f);
                    std::fs::rename(&tmp, &file)?;
                }
                let g = Arc::new(Pcm::open(&file)?);
                let mut w = me.groups.write().unwrap();
                if w.len() > 24 {
                    w.clear();
                }
                w.insert(key.clone(), g.clone());
                Ok(g)
            }
        };
        if wait {
            return Ok(Some((make()?, key)));
        }
        if self.pending.lock().unwrap().insert(key.clone()) {
            let (me, lib) = (self.clone(), lib.clone());
            std::thread::spawn(move || {
                // Isinya mungkin masih disiapkan: coba lagi beberapa kali.
                for _ in 0..120 {
                    if make().is_ok() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                me.pending.lock().unwrap().remove(&key);
                lib.ping();
            });
        }
        Ok(None)
    }
}

impl Mix {
    /// Isi `out` mulai dari sampel timeline `start` (48 kHz).
    pub fn fill(&self, start: i64, out: &mut [Stereo]) {
        out.fill([0.0; 2]);
        let end = start + out.len() as i64;
        for p in &self.parts {
            let c = &p.clip;
            let (a, b) = (p.from / TICKS_PER_SAMPLE, p.to / TICKS_PER_SAMPLE);
            let (s, e) = (a.max(start), b.min(end));
            if s >= e {
                continue;
            }
            let clip0 = c.start / TICKS_PER_SAMPLE;
            let normal = c.speed.is_normal() && (c.sound.is_empty() || p.warped.is_none());
            let src0 = c.src_in / TICKS_PER_SAMPLE;
            let mut gain = 0.0;
            for n in s..e {
                let t = n * TICKS_PER_SAMPLE;
                // Penguatan cukup dihitung tiap 16 sampel.
                if n == s || n % 16 == 0 {
                    gain = c.value(Prop::Volume, t);
                    if c.fade_in > 0 {
                        gain *= ((t - c.start) as f32 / c.fade_in as f32).clamp(0.0, 1.0);
                    }
                    if c.fade_out > 0 {
                        gain *= ((c.end() - t) as f32 / c.fade_out as f32).clamp(0.0, 1.0);
                    }
                    if let Some((x, y)) = p.cross_in
                        && y > x
                    {
                        gain *= (((t - x) as f32 / (y - x) as f32).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin();
                    }
                    if let Some((x, y)) = p.cross_out
                        && y > x
                    {
                        gain *= (((t - x) as f32 / (y - x) as f32).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).cos();
                    }
                }
                if gain == 0.0 {
                    continue;
                }
                let v = if normal {
                    p.pcm.get(src0 + n - clip0)
                } else if let Some(w) = &p.warped {
                    usize::try_from(n - clip0).ok().and_then(|i| w.data.get(i)).copied().unwrap_or_default()
                } else {
                    lerp(&p.pcm, c.source_time(t) as f64 / TICKS_PER_SAMPLE as f64)
                };
                let o = &mut out[(n - start) as usize];
                o[0] += v[0] * gain;
                o[1] += v[1] * gain;
            }
        }
        for o in out.iter_mut() {
            *o = o.map(limit);
        }
    }
}

/// Batas halus supaya campuran keras tidak pecah.
fn limit(v: f32) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    const K: f32 = 0.9;
    let a = v.abs();
    if a <= K { v } else { v.signum() * (K + (1.0 - K) * ((a - K) / (1.0 - K)).tanh()) }
}

fn lerp(p: &Pcm, x: f64) -> Stereo {
    let i = x.floor();
    let k = (x - i) as f32;
    let (a, b) = (p.get(i as i64), p.get(i as i64 + 1));
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
}

/// Render audio klip dengan kecepatan, nada, dan pengubah suara.
fn warp(p: &Pcm, c: &Clip) -> Warped {
    let n = (c.duration() / TICKS_PER_SAMPLE) as usize;
    let mut data = {
        let len = c.src_len();
        let src = |i: f64| (c.src_in as f64 + c.speed.src_at(i * TICKS_PER_SAMPLE as f64, len)) / TICKS_PER_SAMPLE as f64;
        // Geser nada: regangkan dulu sebesar r, lalu baca r kali lebih cepat.
        let mut r = 2f64.powf(crate::sound::pitch(&c.sound) as f64 / 12.0);
        if let (false, Speed::Constant(v)) = (c.keep_pitch, &c.speed) {
            r *= v;
        }
        if (r - 1.0).abs() < 1e-6 && c.speed.is_normal() {
            (0..n).map(|i| p.get(c.src_in / TICKS_PER_SAMPLE + i as i64)).collect()
        } else if !c.keep_pitch && c.sound.pitch == 0.0 && crate::sound::pitch(&c.sound) == 0.0 {
            (0..n).map(|i| lerp(p, src(i as f64))).collect()
        } else {
            let long = stretch(p, |i| src(i / r), (n as f64 * r).ceil() as usize + 2);
            if (r - 1.0).abs() < 1e-6 {
                let mut l = long;
                l.truncate(n);
                l
            } else {
                (0..n)
                    .map(|i| {
                        let x = i as f64 * r;
                        let (j, k) = (x as usize, (x - x.floor()) as f32);
                        let g = |j: usize| long.get(j).copied().unwrap_or_default();
                        let (a, b) = (g(j), g(j + 1));
                        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]
                    })
                    .collect()
            }
        }
    };
    if !c.sound.is_empty() {
        crate::sound::process(&mut data, &c.sound);
    }
    Warped { data }
}

/// WSOLA: ubah waktu menurut `src` tanpa mengubah nada.
fn stretch(p: &Pcm, src: impl Fn(f64) -> f64, n: usize) -> Vec<Stereo> {
    const HOP: usize = 720;
    const WIN: usize = HOP * 2;
    const SEEK: i64 = 480;
    let mono = |i: i64| {
        let v = p.get(i);
        v[0] + v[1]
    };
    let win: Vec<f32> = (0..WIN).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 0.5) / WIN as f32).cos()).collect();
    let mut out = vec![[0f32; 2]; n + WIN];
    let mut prev: Option<i64> = None;
    let mut k = 0usize;
    // Butir pertama dipusatkan di sampel 0 supaya awal klip langsung penuh.
    while k * HOP < n + HOP {
        let center = k as f64 * HOP as f64;
        let want = src(center).round() as i64 - HOP as i64;
        let at = match prev {
            None => want,
            Some(pv) => {
                // Cari potongan yang paling menyambung dengan butir sebelumnya.
                let next = pv + HOP as i64;
                let score = |d: i64, step: usize| {
                    let (mut xy, mut yy) = (0f32, 1e-6f32);
                    for j in (0..HOP).step_by(step) {
                        let (x, y) = (mono(next + j as i64), mono(want + d + j as i64));
                        xy += x * y;
                        yy += y * y;
                    }
                    xy / yy.sqrt()
                };
                let best = |it: &mut dyn Iterator<Item = i64>, step| it.map(|d| (d, score(d, step))).fold((0, f32::MIN), |b, x| if x.1 > b.1 { x } else { b }).0;
                let coarse = best(&mut (-SEEK..=SEEK).step_by(8), 8);
                want + best(&mut (coarse - 7..=coarse + 7), 3)
            }
        };
        for (j, w) in win.iter().enumerate() {
            if let Some(i) = (k * HOP + j).checked_sub(HOP)
                && let Some(o) = out.get_mut(i)
            {
                let v = p.get(at + j as i64);
                o[0] += v[0] * w;
                o[1] += v[1] * w;
            }
        }
        prev = Some(at);
        k += 1;
    }
    out.truncate(n);
    out
}

/// Kurangi noise satu media (RNNoise) dan simpan sebagai PCM baru di cache.
pub fn denoise(lib: &Arc<Library>, a: &Arc<crate::media::Asset>) {
    if a.clean.read().unwrap().is_some() || !a.media.has_audio {
        return;
    }
    lib.job(a, "clean", format!("Bersihkan suara {}", a.media.name), |l, a, j| {
        l.wait_ready(a, &j.cancel)?;
        let pcm = a.pcm.read().unwrap().clone().ok_or_else(|| anyhow!("Audio belum siap"))?;
        const N: usize = nnnoiseless::DenoiseState::FRAME_SIZE;
        let mut st = [nnnoiseless::DenoiseState::new(), nnnoiseless::DenoiseState::new()];
        let (tmp, out) = (l.file(&a.key, "clean.part"), l.file(&a.key, "clean.pcm"));
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        let frames = pcm.len().div_ceil(N);
        let (mut inp, mut res) = ([0f32; N], [[0f32; N]; 2]);
        // Keluaran RNNoise terlambat satu blok; blok pertama dibuang supaya tetap sinkron.
        for i in 0..=frames {
            if i % 200 == 0 {
                if j.cancelled() {
                    bail!("Dibatalkan");
                }
                j.set(i as f32 / frames as f32);
            }
            for ch in 0..2 {
                for (k, v) in inp.iter_mut().enumerate() {
                    *v = pcm.get((i * N + k) as i64)[ch] * 32768.0;
                }
                st[ch].process_frame(&mut res[ch], &inp);
            }
            if i > 0 {
                let mut b = Vec::with_capacity(N * 4);
                for k in 0..N {
                    for r in &res {
                        b.extend_from_slice(&(r[k].clamp(-32768.0, 32767.0) as i16).to_le_bytes());
                    }
                }
                f.write_all(&b)?;
            }
        }
        f.flush()?;
        drop(f);
        std::fs::rename(&tmp, &out)?;
        *a.clean.write().unwrap() = Some(Arc::new(Pcm::open(&out)?));
        Ok(())
    });
}

// ---------- Pemutar ----------

struct Shared {
    queue: Mutex<VecDeque<Stereo>>,
    mix: RwLock<Option<Arc<Mix>>>,
    playing: AtomicBool,
    stop: AtomicBool,
    clock: Mutex<Clock>,
    /// Sampel timeline berikutnya yang akan diisi.
    fill: Mutex<i64>,
    level: [AtomicU32; 2],
    /// Perangkat suara sedang terbuka.
    ada: AtomicBool,
    /// Perangkat yang terbuka berhenti sendiri: dicabut, dimatikan, atau perangkat bawaan berganti.
    putus: AtomicBool,
}
/// Jam pemutar. Patokannya jumlah sampel yang benar-benar sudah diambil perangkat, jadi tetap benar
/// walaupun perangkat meminta suara beberapa potong sekaligus, dan tidak pernah berjalan mundur.
struct Clock {
    /// Sampel timeline yang terdengar pada `at`.
    pos: f64,
    at: Instant,
    /// Kecepatan jam. Selisih kecil dikejar atau ditunggu sedikit demi sedikit lewat angka ini.
    laju: f64,
    /// Sampel pertama sejak diputar; sebelum itu belum ada yang terdengar.
    awal: f64,
    /// Sampel berikutnya yang akan diambil perangkat. Yang belum diambil tidak mungkin sudah terdengar.
    diambil: f64,
    /// Panjang potongan terakhir (detik).
    potong: f64,
    running: bool,
    /// Tanpa perangkat suara jam berjalan sendiri.
    sendiri: bool,
}
impl Clock {
    fn mulai(n: i64, sendiri: bool, kini: Instant) -> Clock {
        let n = n as f64;
        Clock { pos: n, at: kini, laju: 1.0, awal: n, diambil: n, potong: 0.0, running: sendiri, sendiri }
    }
    fn lewat(&self, kini: Instant) -> f64 {
        kini.saturating_duration_since(self.at).as_secs_f64()
    }
    fn jalan(&self, kini: Instant) -> f64 {
        let p = self.pos + if self.running { self.lewat(kini) * self.laju * SAMPLE_RATE as f64 } else { 0.0 };
        if self.sendiri { p } else { p.min(self.diambil) }
    }
    fn posisi(&self, kini: Instant) -> f64 {
        self.jalan(kini).max(self.awal)
    }
    /// Perangkat baru saja mengambil `used` sampel; yang pertama terdengar setelah `delay`.
    fn ambil(&mut self, used: usize, delay: Duration, kini: Instant) {
        let rate = SAMPLE_RATE as f64;
        let terdengar = self.diambil - delay.as_secs_f64() * rate;
        // Potongan yang menyusul seketika adalah satu rombongan: hanya yang pertama menunjukkan waktu.
        let patokan = self.lewat(kini) >= self.potong * 0.5;
        if self.running {
            self.pos = self.jalan(kini);
            let beda = (terdengar - self.pos) / rate;
            if patokan && beda > 0.25 {
                (self.pos, self.laju) = (terdengar, 1.0);
            } else if patokan {
                self.laju = (1.0 + 4.0 * beda).clamp(0.0, 2.0);
            }
        } else {
            (self.pos, self.running) = (terdengar, true);
        }
        (self.at, self.potong) = (kini, used as f64 / rate);
        self.diambil += used as f64;
    }
    fn henti(&mut self, kini: Instant) {
        (self.pos, self.running) = (self.posisi(kini), false);
    }
}
impl Shared {
    fn baru(sendiri: bool) -> Shared {
        Shared {
            queue: Mutex::new(VecDeque::new()),
            mix: RwLock::new(None),
            playing: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            clock: Mutex::new(Clock { running: false, ..Clock::mulai(0, sendiri, Instant::now()) }),
            fill: Mutex::new(0),
            level: Default::default(),
            ada: AtomicBool::new(false),
            putus: AtomicBool::new(false),
        }
    }
    fn putar(&self, n: i64, sendiri: bool, kini: Instant) {
        let mut f = self.fill.lock().unwrap();
        *f = n;
        // Antrean tetap dipegang supaya perangkat tidak menghitung sampel lama ke jam yang baru.
        let mut q = self.queue.lock().unwrap();
        q.clear();
        *self.clock.lock().unwrap() = Clock::mulai(n, sendiri, kini);
        self.playing.store(true, Relaxed);
    }
    fn jeda(&self, kini: Instant) {
        let mut q = self.queue.lock().unwrap();
        self.playing.store(false, Relaxed);
        q.clear();
        self.clock.lock().unwrap().henti(kini);
    }
    fn posisi(&self, kini: Instant) -> f64 {
        self.clock.lock().unwrap().posisi(kini)
    }
}

/// Perangkat suara yang sedang terbuka; ditutup saat dilepas.
type Aliran = Box<dyn std::any::Any>;
type Pembuka = Box<dyn Fn(&Arc<Shared>) -> Result<Aliran>>;

pub struct Player {
    s: Arc<Shared>,
    aliran: Option<Aliran>,
    /// None = suara memang dimatikan (tes dan pembuatan gambar).
    buka: Option<Pembuka>,
    galat: Option<String>,
    dicoba: Instant,
}

const AHEAD: usize = 9600;
/// Jeda sebelum perangkat suara yang gagal dicoba lagi selama video diputar.
const COBA_LAGI: Duration = Duration::from_secs(3);

impl Player {
    pub fn new(sound: bool) -> Player {
        Self::dengan(sound.then(|| Box::new(open) as Pembuka))
    }
    fn dengan(buka: Option<Pembuka>) -> Player {
        let s = Arc::new(Shared::baru(false));
        let w = s.clone();
        std::thread::spawn(move || {
            let mut buf = vec![[0f32; 2]; 960];
            while !w.stop.load(Relaxed) {
                if !w.playing.load(Relaxed) || !w.ada.load(Relaxed) || w.queue.lock().unwrap().len() >= AHEAD {
                    std::thread::sleep(Duration::from_millis(4));
                    continue;
                }
                let mut f = w.fill.lock().unwrap();
                let at = *f;
                let mix = w.mix.read().unwrap().clone();
                match mix {
                    Some(m) => m.fill(at, &mut buf),
                    None => buf.fill([0.0; 2]),
                }
                w.queue.lock().unwrap().extend(&buf);
                *f += buf.len() as i64;
            }
        });
        let mut p = Player { s, aliran: None, buka, galat: None, dicoba: Instant::now() };
        p.siapkan();
        p
    }
    /// Buka perangkat suara bila belum ada atau sudah terputus.
    fn siapkan(&mut self) {
        let Some(buka) = &self.buka else { return };
        if self.aliran.is_some() && !self.s.putus.load(Relaxed) {
            return;
        }
        // Yang lama ditutup dulu, supaya galatnya tidak menandai perangkat yang baru.
        self.aliran = None;
        self.s.putus.store(false, Relaxed);
        self.dicoba = Instant::now();
        let galat = match buka(&self.s) {
            Ok(a) => {
                self.aliran = Some(a);
                None
            }
            Err(e) => Some(format!("{e:#}")),
        };
        self.s.ada.store(self.aliran.is_some(), Relaxed);
        if galat != self.galat {
            if let Some(g) = &galat {
                crate::catatan::catat(&format!("suara pratinjau tidak bisa dibuka: {g}"));
            }
            self.galat = galat;
        }
    }
    /// Dipanggil tiap gambar selama diputar: perangkat yang dicabut atau berganti dibuka lagi dari posisi yang sama.
    pub fn jaga(&mut self) {
        let rusak = self.s.putus.load(Relaxed) || self.aliran.is_none();
        if !self.playing() || self.buka.is_none() || !rusak || (self.aliran.is_none() && self.dicoba.elapsed() < COBA_LAGI) {
            return;
        }
        self.siapkan();
        let kini = Instant::now();
        self.s.putar(self.s.posisi(kini) as i64, self.aliran.is_none(), kini);
    }
    pub fn has_device(&self) -> bool {
        self.aliran.is_some()
    }
    /// Sebab suara tidak terdengar, bila perangkatnya tidak bisa dibuka.
    pub fn galat(&self) -> Option<&str> {
        self.galat.as_deref()
    }
    pub fn set_mix(&self, m: Arc<Mix>) {
        *self.s.mix.write().unwrap() = Some(m);
    }
    pub fn play(&mut self, from: Ticks) {
        self.siapkan();
        self.s.putar(from / TICKS_PER_SAMPLE, self.aliran.is_none(), Instant::now());
    }
    pub fn pause(&self) {
        self.s.jeda(Instant::now());
        for l in &self.s.level {
            l.store(0, Relaxed);
        }
    }
    pub fn playing(&self) -> bool {
        self.s.playing.load(Relaxed)
    }
    /// Posisi yang sedang terdengar; jam audio adalah patokan gambar.
    pub fn position(&self) -> Ticks {
        (self.s.posisi(Instant::now()) * TICKS_PER_SAMPLE as f64) as Ticks
    }
    pub fn level(&self) -> [f32; 2] {
        [0, 1].map(|i| f32::from_bits(self.s.level[i].load(Relaxed)))
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.s.stop.store(true, Relaxed);
    }
}

fn open(s: &Arc<Shared>) -> Result<Aliran> {
    use cpal::SampleFormat::*;
    use cpal::traits::{DeviceTrait, HostTrait};
    let dev = cpal::default_host().default_output_device().ok_or_else(|| anyhow!("tidak ada perangkat suara"))?;
    let cfg = dev.default_output_config().map_err(|e| anyhow!("pengaturan perangkat tidak terbaca ({:?})", e.kind()))?;
    let f = cfg.sample_format();
    // Windows mengubah format sendiri, jadi di sana selalu dikirim F32.
    let r = match f {
        I16 if cfg!(not(windows)) => bangun::<i16>(&dev, cfg.config(), s),
        I32 if cfg!(not(windows)) => bangun::<i32>(&dev, cfg.config(), s),
        _ => bangun::<f32>(&dev, cfg.config(), s),
    };
    // Nama perangkat tidak ikut: sering memuat nama pemiliknya.
    r.map_err(|e| anyhow!("{:?}, format {f}, {} Hz, {} kanal", e.kind(), cfg.sample_rate(), cfg.channels()))
}
fn bangun<T: cpal::SizedSample + cpal::FromSample<f32>>(dev: &cpal::Device, cfg: cpal::StreamConfig, s: &Arc<Shared>) -> std::result::Result<Aliran, cpal::Error> {
    use cpal::traits::{DeviceTrait, StreamTrait};
    let (mut keluar, ch, mut buf) = (Keluar::baru(cfg.sample_rate as f64), cfg.channels as usize, vec![]);
    let (s, g) = (s.clone(), s.clone());
    let stream = dev.build_output_stream(
        cfg,
        move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
            let t = info.timestamp();
            let delay = t.playback.checked_duration_since(t.callback).unwrap_or_default().min(Duration::from_millis(400));
            buf.resize(out.len(), 0.0);
            keluar.isi(&s, &mut buf, ch, delay, Instant::now());
            for (o, v) in out.iter_mut().zip(&buf) {
                *o = T::from_sample(*v);
            }
        },
        move |e| {
            use cpal::ErrorKind::*;
            // Gangguan sesaat tidak menghentikan aliran; selain itu perangkatnya harus dibuka lagi.
            if !matches!(e.kind(), Xrun | RealtimeDenied | DeviceChanged) && !g.putus.swap(true, Relaxed) {
                crate::catatan::catat(&format!("suara pratinjau terputus: {:?}", e.kind()));
            }
        },
        None,
    )?;
    stream.play()?;
    Ok(Box::new(stream))
}

/// Pengisi suara ke perangkat, dengan perubahan laju sampel bila perlu.
struct Keluar {
    step: f64,
    frac: f64,
    cur: Stereo,
    next: Stereo,
}
impl Keluar {
    fn baru(rate: f64) -> Keluar {
        Keluar { step: SAMPLE_RATE as f64 / rate, frac: 1.0, cur: [0.0; 2], next: [0.0; 2] }
    }
    /// Penuhi satu permintaan perangkat; bunyi pertamanya terdengar setelah `delay`.
    fn isi(&mut self, s: &Shared, out: &mut [f32], ch: usize, delay: Duration, kini: Instant) {
        out.fill(0.0);
        if !s.playing.load(Relaxed) {
            return;
        }
        let Ok(mut q) = s.queue.lock() else { return };
        let mut used = 0usize;
        let mut peak = [0f32; 2];
        for o in out.chunks_mut(ch) {
            self.frac += self.step;
            while self.frac >= 1.0 {
                self.frac -= 1.0;
                self.cur = self.next;
                let Some(v) = q.pop_front() else { break };
                self.next = v;
                used += 1;
            }
            for i in 0..2 {
                let v = self.cur[i] + (self.next[i] - self.cur[i]) * self.frac as f32;
                peak[i] = peak[i].max(v.abs());
                if ch == 1 {
                    o[0] += v * 0.5;
                } else {
                    o[i] = v;
                }
            }
        }
        if used > 0
            && let Ok(mut c) = s.clock.lock()
        {
            c.ambil(used, delay, kini);
        }
        drop(q);
        for i in 0..2 {
            let old = f32::from_bits(s.level[i].load(Relaxed));
            s.level[i].store(peak[i].max(old * 0.85).to_bits(), Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MS: f64 = SAMPLE_RATE as f64 / 1000.0;

    /// Perangkat suara tiruan dengan waktu buatan. Meminta `n` potong 20 ms beruntun setiap `n` x 20 ms.
    struct Alat {
        s: Shared,
        k: Keluar,
        t0: Instant,
        n: usize,
        /// Milidetik sejak `t0`.
        t: f64,
        ke: usize,
        /// Jeda yang dilaporkan ikut bertambah selama rombongan, seperti perangkat yang mengukur isi penyangganya.
        teliti: bool,
        /// (mulai terdengar, sampel pertama, jumlah), menurut perangkatnya.
        bunyi: Vec<(f64, f64, f64)>,
        isi: i64,
        lihat: f64,
        mundur: usize,
        /// Selisih terbesar jam dari bunyi sebenarnya (ms), setelah `mulai_ukur`.
        beda: f64,
        mulai_ukur: f64,
    }
    const JEDA: f64 = 30.0;
    impl Alat {
        fn baru(n: usize, teliti: bool) -> Alat {
            Alat { s: Shared::baru(false), k: Keluar::baru(48000.0), t0: Instant::now(), n, t: 0.0, ke: 0, teliti, bunyi: vec![], isi: 0, lihat: f64::MIN, mundur: 0, beda: 0.0, mulai_ukur: 0.0 }
        }
        fn kini(&self) -> Instant {
            self.t0 + Duration::from_secs_f64(self.t / 1000.0)
        }
        fn putar(&mut self, ms: f64) {
            self.s.putar((ms * MS) as i64, false, self.kini());
            (self.isi, self.lihat, self.mulai_ukur, self.beda) = ((ms * MS) as i64, f64::MIN, self.t + 1000.0, 0.0);
            self.bunyi.clear();
        }
        fn terdengar(&self) -> Option<f64> {
            let b = self.bunyi.iter().rev().find(|b| b.0 <= self.t)?;
            Some((b.1 + (self.t - b.0) * MS).min(b.1 + b.2) / MS)
        }
        /// Jalankan sampai `ms`; `ada` = sampel yang tersedia untuk satu potong (960 = cukup).
        fn jalan(&mut self, ms: f64, ada: impl Fn(f64) -> usize) {
            let akhir = self.t + ms;
            while self.t < akhir {
                // Satu langkah 5 ms: rombongan bila waktunya, lalu gambar layar.
                if self.ke as f64 * self.n as f64 * 20.0 <= self.t {
                    let awal = self.ke as f64 * self.n as f64 * 20.0;
                    for i in 0..self.n {
                        let main = self.s.playing.load(Relaxed);
                        let a = if main { ada(self.t).min(960) } else { 0 };
                        self.s.queue.lock().unwrap().extend(std::iter::repeat_n([0.5f32; 2], a));
                        let mut out = [0f32; 1920];
                        let jeda = JEDA + if self.teliti { i as f64 * 20.0 } else { 0.0 };
                        let kini = self.kini() + Duration::from_micros(200 * i as u64);
                        self.k.isi(&self.s, &mut out, 2, Duration::from_secs_f64(jeda / 1000.0), kini);
                        if a > 0 {
                            self.bunyi.push((awal + JEDA + i as f64 * 20.0, self.isi as f64, a as f64));
                            self.isi += a as i64;
                        }
                    }
                    self.ke += 1;
                }
                self.t += 5.0;
                self.gambar();
            }
        }
        fn gambar(&mut self) {
            let p = self.s.posisi(self.kini()) / MS;
            self.mundur += (p < self.lihat - 1e-6) as usize;
            self.lihat = p;
            if self.t > self.mulai_ukur
                && let Some(b) = self.terdengar()
            {
                self.beda = self.beda.max((p - b).abs());
            }
        }
    }
    const CUKUP: fn(f64) -> usize = |_| 960;

    #[test]
    fn jam_mengikuti_suara_yang_diminta_beruntun() {
        for n in [1, 2, 4, 5] {
            for teliti in [false, true] {
                let mut a = Alat::baru(n, teliti);
                a.putar(0.0);
                a.jalan(10_000.0, CUKUP);
                println!("  {n} x 20 ms, jeda teliti {teliti}: {:.0} ms, mundur {}, beda {:.1} ms", a.lihat, a.mundur, a.beda);
                assert_eq!(a.mundur, 0, "{n} x 20 ms, teliti {teliti}");
                assert!((a.lihat - 9970.0).abs() < 25.0, "{n} x 20 ms, teliti {teliti}: jam di {:.0} ms", a.lihat);
                assert!(a.beda < 25.0, "{n} x 20 ms, teliti {teliti}: gambar meleset {:.1} ms dari suara", a.beda);
            }
        }
    }

    #[test]
    fn suara_yang_habis_di_tengah_menahan_jam() {
        for n in [1, 2, 4, 5] {
            let mut a = Alat::baru(n, true);
            a.putar(0.0);
            a.jalan(2000.0, CUKUP);
            // Setengah potong, lalu kosong 300 ms.
            a.jalan(n as f64 * 20.0, |_| 480);
            let habis = a.isi as f64 / MS;
            a.jalan(300.0, |_| 0);
            assert!(a.lihat <= habis + 1e-6, "{n} x 20 ms: jam di {:.0} ms, padahal suara habis di {habis:.0} ms", a.lihat);
            a.mulai_ukur = a.t + 1000.0;
            a.beda = 0.0;
            a.jalan(4000.0, CUKUP);
            println!("  {n} x 20 ms: mundur {}, beda sesudahnya {:.1} ms", a.mundur, a.beda);
            assert_eq!(a.mundur, 0, "{n} x 20 ms");
            assert!(a.beda < 25.0, "{n} x 20 ms: {:.1} ms", a.beda);
        }
    }

    #[test]
    fn jeda_lalu_putar_lagi_tidak_membuat_jam_mundur() {
        for n in [1, 2, 4, 5] {
            let mut a = Alat::baru(n, true);
            a.putar(0.0);
            // Berhenti di antara dua rombongan.
            a.jalan(2015.0, CUKUP);
            let tadi = a.lihat;
            a.s.jeda(a.kini());
            a.gambar();
            assert!((a.lihat - tadi).abs() < 1e-6, "{n} x 20 ms: jeda memindahkan jam dari {tadi:.1} ke {:.1}", a.lihat);
            a.jalan(500.0, CUKUP);
            assert!((a.lihat - tadi).abs() < 1e-6, "jam berjalan saat jeda");
            let dari = a.lihat;
            a.putar(dari);
            a.gambar();
            assert!((a.lihat - dari).abs() < 0.1, "{n} x 20 ms: mulai lagi di {:.1}, bukan {dari:.1}", a.lihat);
            a.jalan(3000.0, CUKUP);
            assert_eq!(a.mundur, 0, "{n} x 20 ms");
            assert!(a.beda < 25.0, "{n} x 20 ms: {:.1} ms", a.beda);
        }
    }

    #[test]
    fn lompat_posisi_langsung_dan_tepat() {
        for n in [1, 2, 4, 5] {
            let mut a = Alat::baru(n, true);
            a.putar(0.0);
            a.jalan(1500.0, CUKUP);
            for ke in [60_000.0, 5000.0] {
                a.putar(ke);
                a.gambar();
                assert!((a.lihat - ke).abs() < 0.1, "{n} x 20 ms: lompat ke {ke}, jam di {:.1}", a.lihat);
                a.jalan(2000.0, CUKUP);
                assert_eq!(a.mundur, 0, "{n} x 20 ms, lompat ke {ke}");
                assert!(a.beda < 25.0 && (a.lihat - ke - 1970.0).abs() < 105.0, "{n} x 20 ms, lompat ke {ke}: beda {:.1}, jam {:.0}", a.beda, a.lihat);
            }
        }
    }

    #[test]
    fn jeda_perangkat_yang_berubah_tidak_memundurkan_jam() {
        let (mut c, t) = (Clock::mulai(0, false, Instant::now()), Instant::now());
        let (mut lihat, mut mundur) = (0.0, 0);
        for i in 0..500u64 {
            let kini = t + Duration::from_millis(i * 20);
            // Penunjuk waktu perangkat kadang gagal dibaca, lalu jedanya berubah besar (mis. pindah ke Bluetooth).
            let delay = match i {
                0..100 => 40,
                100..110 => 0,
                110..300 => 40,
                _ => 380,
            };
            c.ambil(960, Duration::from_millis(delay), kini);
            for j in 0..4 {
                let p = c.posisi(kini + Duration::from_millis(j * 5));
                mundur += (p < lihat) as usize;
                lihat = p;
            }
        }
        assert_eq!(mundur, 0);
        let benar = 499.0 * 20.0 + 15.0 - 380.0;
        assert!((lihat / MS - benar).abs() < 25.0, "jam di {:.0} ms, seharusnya {benar:.0} ms", lihat / MS);
    }

    /// Perangkat tiruan untuk `Player`: terbuka sesuai `ada`, dan memutar dengan waktu sungguhan sampai dilepas.
    fn pembuka(ada: Arc<AtomicBool>, dibuka: Arc<AtomicU32>) -> Pembuka {
        struct Lepas(Arc<AtomicBool>);
        impl Drop for Lepas {
            fn drop(&mut self) {
                self.0.store(true, Relaxed);
            }
        }
        Box::new(move |s| {
            if !ada.load(Relaxed) {
                bail!("DeviceBusy");
            }
            dibuka.fetch_add(1, Relaxed);
            let (s, henti) = (s.clone(), Arc::new(AtomicBool::new(false)));
            let h = henti.clone();
            std::thread::spawn(move || {
                let mut k = Keluar::baru(48000.0);
                while !h.load(Relaxed) && !s.putus.load(Relaxed) {
                    k.isi(&s, &mut [0f32; 960], 2, Duration::ZERO, Instant::now());
                    std::thread::sleep(Duration::from_millis(10));
                }
            });
            Ok(Box::new(Lepas(henti)))
        })
    }
    fn tunggu(p: &mut Player, ms: u64) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(ms) {
            p.jaga();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Perangkat suara yang sedang dipakai program lain saat CanCut dibuka dulu membuat pratinjau bisu sampai CanCut ditutup.
    #[test]
    fn perangkat_yang_gagal_dicoba_lagi_saat_putar() {
        let (ada, n) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let mut p = Player::dengan(Some(pembuka(ada.clone(), n.clone())));
        assert!(p.galat().is_some_and(|g| g.contains("DeviceBusy")));
        // Tanpa suara pun videonya tetap berjalan.
        p.play(0);
        tunggu(&mut p, 200);
        assert!(p.position() > TPS / 10 && n.load(Relaxed) == 0);
        p.pause();
        ada.store(true, Relaxed);
        p.play(0);
        tunggu(&mut p, 200);
        assert_eq!((p.galat(), n.load(Relaxed)), (None, 1));
        assert!(p.position() > TPS / 20, "jam tidak mengikuti perangkat yang baru dibuka");
    }

    /// Perangkat bawaan berganti, mis. headset dicabut: dulu alirannya mati dan tidak pernah dibuka lagi.
    #[test]
    fn perangkat_yang_berganti_dibuka_lagi_dari_posisi_yang_sama() {
        let (ada, n) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicU32::new(0)));
        let mut p = Player::dengan(Some(pembuka(ada.clone(), n.clone())));
        p.play(10 * TPS);
        tunggu(&mut p, 300);
        let tadi = p.position();
        assert!(tadi > 10 * TPS);
        p.s.putus.store(true, Relaxed);
        tunggu(&mut p, 300);
        let kini = p.position();
        assert_eq!((n.load(Relaxed), p.galat()), (2, None));
        assert!(kini > tadi && kini < tadi + TPS, "dari {tadi} ke {kini}");
        // Tidak ada perangkat pengganti: videonya terus berjalan tanpa suara, dan sebabnya bisa ditampilkan.
        ada.store(false, Relaxed);
        p.s.putus.store(true, Relaxed);
        tunggu(&mut p, 300);
        assert!(p.position() > kini && p.galat().is_some());
    }

    #[test]
    fn tanpa_perangkat_suara_jam_tetap_berjalan() {
        let (s, t) = (Shared::baru(true), Instant::now());
        s.putar(4800, true, t);
        assert_eq!(s.posisi(t + Duration::from_secs(5)), 4800.0 + 240_000.0);
    }
}
