//! Mencari wajah dan 478 titiknya secara lokal: YuNet (MIT) menemukan wajah,
//! Face Landmarker dari MediaPipe (Apache-2.0) menandai mata, bibir, alis, dan garis wajah.
use crate::media::{Asset, Frame, Job, Library};
use crate::model::*;
use anyhow::{Context, Result, anyhow, bail};
use rayon::prelude::*;
use std::path::Path;
use std::sync::Arc;
use tract_onnx::prelude::*;

pub const POINTS: usize = 478;
/// Wajah yang ditandai dalam satu gambar.
const MOST: usize = 8;

/// Satu wajah; titiknya 0..1 di gambar sumber.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub id: u32,
    pub pts: Vec<[f32; 2]>,
}
impl Face {
    /// Kotak: kiri, atas, kanan, bawah.
    pub fn bounds(&self) -> [f32; 4] {
        self.pts.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
    }
}

/// Wajah di semua frame satu media.
#[derive(Clone, Debug, Default)]
pub struct Faces {
    pub fps: f64,
    pub frames: Vec<Vec<Face>>,
}
impl Faces {
    /// Wajah pada waktu sumber `t`, dihaluskan di antara dua frame.
    pub fn at(&self, t: Ticks) -> Vec<Face> {
        if self.frames.is_empty() {
            return vec![];
        }
        let x = (secs(t.max(0)) * self.fps).min((self.frames.len() - 1) as f64);
        let (i, k) = (x as usize, x.fract() as f32);
        let a = &self.frames[i];
        let Some(b) = self.frames.get(i + 1).filter(|_| k > 0.02) else { return a.clone() };
        a.iter()
            .map(|f| match b.iter().find(|g| g.id == f.id) {
                Some(g) => Face { id: f.id, pts: f.pts.iter().zip(&g.pts).map(|(p, q)| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k]).collect() },
                None => f.clone(),
            })
            .collect()
    }
    /// Nomor semua wajah yang pernah muncul, yang paling sering lebih dulu.
    pub fn people(&self) -> Vec<u32> {
        let mut n: std::collections::BTreeMap<u32, usize> = Default::default();
        for f in self.frames.iter().flatten() {
            *n.entry(f.id).or_default() += 1;
        }
        let mut v: Vec<_> = n.into_iter().collect();
        v.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
        v.into_iter().map(|x| x.0).collect()
    }
    fn save(&self, p: &Path) -> Result<()> {
        let mut b = b"CCW1".to_vec();
        b.extend(self.fps.to_le_bytes());
        b.extend((self.frames.len() as u32).to_le_bytes());
        for f in &self.frames {
            b.push(f.len() as u8);
            for w in f {
                b.extend(w.id.to_le_bytes());
                for v in w.pts.iter().flatten() {
                    b.extend(((v.clamp(-3.9, 3.9) * 8192.0).round() as i16).to_le_bytes());
                }
            }
        }
        crate::store::write_atomic(p, &b)
    }
    pub fn load(p: &Path) -> Option<Faces> {
        let b = std::fs::read(p).ok()?;
        let mut at = 0;
        let mut take = |n: usize| {
            let s = b.get(at..at + n);
            at += n;
            s
        };
        if take(4)? != b"CCW1" {
            return None;
        }
        let fps = f64::from_le_bytes(take(8)?.try_into().ok()?);
        let n = u32::from_le_bytes(take(4)?.try_into().ok()?);
        let mut frames = vec![];
        for _ in 0..n {
            let mut f = vec![];
            for _ in 0..take(1)?[0] {
                let id = u32::from_le_bytes(take(4)?.try_into().ok()?);
                let v = take(POINTS * 4)?;
                let g = |i: usize| i16::from_le_bytes([v[i], v[i + 1]]) as f32 / 8192.0;
                f.push(Face { id, pts: (0..POINTS).map(|i| [g(i * 4), g(i * 4 + 2)]).collect() });
            }
            frames.push(f);
        }
        Some(Faces { fps, frames })
    }
}

type Plan = Arc<TypedRunnableModel>;

pub struct Finder {
    find: Plan,
    size: (usize, usize),
    mark: Plan,
}
impl Finder {
    /// `w`,`h`: ukuran gambar yang akan diperiksa.
    pub fn new(w: u32, h: u32) -> Result<Finder> {
        let open = |file: &str, dims: &[usize]| -> Result<Plan> {
            let p = crate::tools::find("models", file).ok_or_else(|| anyhow!("Model pengenal wajah tidak ditemukan. Pasang ulang CanCut."))?;
            tract_onnx::onnx().model_for_path(p).context("Model pengenal wajah rusak")?.with_input_fact(0, f32::fact(dims).into())?.into_optimized()?.into_runnable()
        };
        let _ = (w, h);
        let size = (640, 640);
        Ok(Finder { find: open("yunet.onnx", &[1, 3, size.1, size.0])?, size, mark: open("wajah.onnx", &[1, 256, 256, 3])? })
    }
    /// Kotak wajah dan kedua matanya dalam piksel gambar, yang paling yakin lebih dulu.
    fn detect(&self, f: &Frame) -> Result<Vec<([f32; 4], [[f32; 2]; 2])>> {
        let (w, h) = self.size;
        let k = (w as f32 / f.w as f32).min(h as f32 / f.h as f32);
        let mut t = Tensor::zero::<f32>(&[1, 3, h, w])?;
        {
            let mut v = t.to_plain_array_view_mut::<f32>()?;
            for y in 0..((f.h as f32 * k) as usize).min(h) {
                for x in 0..((f.w as f32 * k) as usize).min(w) {
                    let c = sample(f, (x as f32 + 0.5) / k - 0.5, (y as f32 + 0.5) / k - 0.5);
                    // Model ini dilatih dengan urutan biru, hijau, merah.
                    for i in 0..3 {
                        v[[0, i, y, x]] = c[2 - i];
                    }
                }
            }
        }
        let out = self.find.run(tvec!(t.into()))?;
        let mut v = vec![];
        for (s, stride) in [8usize, 16, 32].into_iter().enumerate() {
            let get = |i: usize| out[i * 3 + s].to_plain_array_view::<f32>();
            let (cls_r, obj_r, bx_r, kp_r) = (get(0)?, get(1)?, get(2)?, get(3)?);
            let (cls_v, obj_v, bx_v, kp_v) = (
                cls_r.as_standard_layout(),
                obj_r.as_standard_layout(),
                bx_r.as_standard_layout(),
                kp_r.as_standard_layout(),
            );
            let (cls, obj, bx, kp) = (
                cls_v.as_slice().ok_or_else(|| anyhow!("Tensor tidak kontigu"))?,
                obj_v.as_slice().ok_or_else(|| anyhow!("Tensor tidak kontigu"))?,
                bx_v.as_slice().ok_or_else(|| anyhow!("Tensor tidak kontigu"))?,
                kp_v.as_slice().ok_or_else(|| anyhow!("Tensor tidak kontigu"))?,
            );
            let cols = w / stride;
            for i in 0..cls.len() {
                let score = (cls[i].clamp(0.0, 1.0) * obj[i].clamp(0.0, 1.0)).sqrt();
                if score < 0.6 {
                    continue;
                }
                let (c, r, st) = ((i % cols) as f32, (i / cols) as f32, stride as f32);
                let b = &bx[i * 4..i * 4 + 4];
                let (cx, cy, bw, bh) = ((c + b[0]) * st, (r + b[1]) * st, b[2].exp() * st, b[3].exp() * st);
                let eye = |j: usize| [(kp[i * 10 + j * 2] + c) * st / k, (kp[i * 10 + j * 2 + 1] + r) * st / k];
                v.push((score, [(cx - bw / 2.0) / k, (cy - bh / 2.0) / k, (cx + bw / 2.0) / k, (cy + bh / 2.0) / k], [eye(0), eye(1)]));
            }
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut keep: Vec<([f32; 4], [[f32; 2]; 2])> = vec![];
        for (_, b, e) in v {
            if keep.len() < MOST && keep.iter().all(|o| overlap(&o.0, &b) < 0.35) {
                keep.push((b, e));
            }
        }
        Ok(keep)
    }
    /// 478 titik (piksel) di dalam bujur sangkar miring: tengah, sisi, sudut.
    fn landmarks(&self, f: &Frame, [cx, cy, side, a]: [f32; 4]) -> Result<Option<Vec<[f32; 2]>>> {
        const N: usize = 256;
        let (s, c) = a.sin_cos();
        let k = side / N as f32;
        let to = |x: f32, y: f32| {
            let (x, y) = ((x - N as f32 / 2.0) * k, (y - N as f32 / 2.0) * k);
            [cx + x * c - y * s, cy + x * s + y * c]
        };
        let mut t = Tensor::zero::<f32>(&[1, N, N, 3])?;
        {
            let mut v = t.to_plain_array_view_mut::<f32>()?;
            // Gambar besar dirata-rata dulu supaya tidak bergerigi.
            let n = (k.ceil() as usize).clamp(1, 4);
            for y in 0..N {
                for x in 0..N {
                    let mut m = [0f32; 3];
                    for j in 0..n * n {
                        let p = to(x as f32 + ((j % n) as f32 + 0.5) / n as f32, y as f32 + ((j / n) as f32 + 0.5) / n as f32);
                        let q = sample(f, p[0] - 0.5, p[1] - 0.5);
                        (0..3).for_each(|i| m[i] += q[i]);
                    }
                    for i in 0..3 {
                        v[[0, y, x, i]] = m[i] / (255.0 * (n * n) as f32);
                    }
                }
            }
        }
        let out = self.mark.run(tvec!(t.into()))?;
        let (mut pts, mut sure) = (None, 1f32);
        for o in &out {
            let v = o.to_plain_array_view::<f32>()?;
            if v.len() == POINTS * 3 {
                if pts.is_none() {
                    pts = Some(v.iter().copied().collect::<Vec<f32>>());
                }
            } else if v.len() == 1 && sure == 1.0 {
                sure = v.iter().copied().next().unwrap_or(0.0);
            }
        }
        let pts = pts.ok_or_else(|| anyhow!("Model pengenal wajah rusak"))?;
        Ok((sure > 0.4).then(|| pts.chunks(3).map(|p| to(p[0], p[1])).collect()))
    }
    /// Semua wajah di satu gambar. `before`: wajah di frame sebelumnya (piksel), supaya titiknya tidak bergetar.
    fn faces(&self, f: &Frame, before: &[Vec<[f32; 2]>], look: bool) -> Result<Vec<Vec<[f32; 2]>>> {
        let mut out: Vec<Vec<[f32; 2]>> = vec![];
        let full = |v: &Vec<Vec<[f32; 2]>>, b: &[f32; 4]| v.iter().any(|o| overlap(&bounds(o), b) > 0.3);
        for p in before {
            if let Some(q) = self.landmarks(f, square(&bounds(p), p[33], p[263]))?
                && !full(&out, &bounds(&q))
            {
                out.push(q);
            }
        }
        if look || out.len() < before.len() {
            for (b, eyes) in self.detect(f)? {
                if out.len() >= MOST || full(&out, &b) {
                    continue;
                }
                // Sekali lagi dari hasilnya sendiri: bujur sangkarnya lalu lebih pas.
                let Some(p) = self.landmarks(f, square(&b, eyes[0], eyes[1]))? else { continue };
                if let Some(q) = self.landmarks(f, square(&bounds(&p), p[33], p[263]))?
                    && !full(&out, &bounds(&q))
                {
                    out.push(q);
                }
            }
        }
        Ok(out)
    }
    /// Wajah di satu gambar, nomor 1 = paling kiri.
    pub fn picture(&self, f: &Frame) -> Result<Vec<Face>> {
        let mut v = self.faces(f, &[], true)?;
        v.sort_by(|a, b| bounds(a)[0].total_cmp(&bounds(b)[0]));
        Ok(v.into_iter().enumerate().map(|(i, p)| Face { id: i as u32 + 1, pts: unit(&p, f) }).collect())
    }
}

fn unit(p: &[[f32; 2]], f: &Frame) -> Vec<[f32; 2]> {
    p.iter().map(|q| [q[0] / f.w as f32, q[1] / f.h as f32]).collect()
}
fn bounds(p: &[[f32; 2]]) -> [f32; 4] {
    p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}
fn overlap(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let i = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let s = |r: &[f32; 4]| (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0);
    i / (s(a) + s(b) - i).max(1e-6)
}
/// Bujur sangkar miring mengikuti garis mata.
fn square(b: &[f32; 4], e0: [f32; 2], e1: [f32; 2]) -> [f32; 4] {
    let (e0, e1) = if e0[0] <= e1[0] { (e0, e1) } else { (e1, e0) };
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, (b[2] - b[0]).max(b[3] - b[1]) * 1.5, (e1[1] - e0[1]).atan2(e1[0] - e0[0])]
}
fn sample(f: &Frame, x: f32, y: f32) -> [f32; 3] {
    if x < -1.0 || y < -1.0 || x > f.w as f32 || y > f.h as f32 {
        return [0.0; 3];
    }
    let (x, y) = (x.clamp(0.0, f.w as f32 - 1.0), y.clamp(0.0, f.h as f32 - 1.0));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(f.w as usize - 1), (y0 + 1).min(f.h as usize - 1));
    let (u, v) = (x.fract(), y.fract());
    std::array::from_fn(|c| {
        let g = |x: usize, y: usize| f.data[(y * f.w as usize + x) * 4 + c] as f32;
        (g(x0, y0) * (1.0 - u) + g(x1, y0) * u) * (1.0 - v) + (g(x0, y1) * (1.0 - u) + g(x1, y1) * u) * v
    })
}

/// Cari wajah di seluruh media, sekali per media.
pub fn start(lib: &Arc<Library>, a: &Arc<Asset>) {
    if a.faces.read().unwrap().is_some() || a.media.kind == MediaKind::Audio {
        return;
    }
    lib.job(a, "faces", format!("Mencari wajah di {}", a.media.name), |l, a, j| {
        let r = if a.media.kind == MediaKind::Image {
            l.wait_ready(a, &j.cancel)?;
            let f = a.image.read().unwrap().clone().ok_or_else(|| anyhow!("Gambar belum siap"))?;
            Faces { fps: 1.0, frames: vec![Finder::new(f.w, f.h)?.picture(&f)?] }
        } else {
            scan(l, a, j)?
        };
        r.save(&l.file(&a.key, "faces"))?;
        *a.faces.write().unwrap() = Some(Arc::new(r));
        Ok(())
    });
}

fn scan(l: &Arc<Library>, a: &Arc<Asset>, j: &Job) -> Result<Faces> {
    let reel = l.wait_proxy(a, &j.cancel)?;
    let finder = Finder::new(a.media.width, a.media.height)?;
    // Paling banyak 30 kali per detik; di antaranya dihaluskan.
    let every = ((reel.fps / 30.0).round() as usize).max(1);
    let picks: Vec<usize> = (0..reel.len()).step_by(every).collect();
    let done = std::sync::atomic::AtomicUsize::new(0);
    // Tiap potongan setengah detik dilacak berurutan; antar-potongan berjalan bersamaan.
    let len = ((reel.fps / every as f64 / 2.0) as usize).max(4);
    let parts: Result<Vec<Vec<Vec<Vec<[f32; 2]>>>>> = picks
        .par_chunks(len)
        .map(|v| {
            let mut out: Vec<Vec<Vec<[f32; 2]>>> = vec![];
            for (i, &k) in v.iter().enumerate() {
                if j.cancelled() {
                    bail!("Dibatalkan");
                }
                let f = reel.decode(k)?;
                let old = out.last().cloned().unwrap_or_default();
                out.push(finder.faces(&f, &old, i == 0)?.into_iter().map(|p| p.into_iter().collect()).collect());
                j.set(done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) as f32 / picks.len() as f32);
            }
            Ok(out)
        })
        .collect();
    let (w, h) = reel.decode(0).map(|f| (f.w, f.h))?;
    // Beri nomor yang sama untuk wajah yang sama.
    let mut live: Vec<(u32, [f32; 4], usize)> = vec![];
    let mut next = 1;
    let mut frames: Vec<Vec<Face>> = vec![];
    for (n, f) in parts?.into_iter().flatten().enumerate() {
        let mut used = vec![];
        let mut f = f;
        f.sort_by(|a, b| bounds(a)[0].total_cmp(&bounds(b)[0]));
        let mut row = vec![];
        for p in f {
            let b = bounds(&p);
            let near = |o: &[f32; 4]| {
                let d = ((o[0] + o[2] - b[0] - b[2]) / 2.0).hypot((o[1] + o[3] - b[1] - b[3]) / 2.0);
                overlap(o, &b) - d / (b[2] - b[0]).max(1.0) * 0.5
            };
            let hit = live.iter().enumerate().filter(|(_, l)| !used.contains(&l.0) && n - l.2 < 45).map(|(i, l)| (i, near(&l.1))).filter(|x| x.1 > -0.5).max_by(|x, y| x.1.total_cmp(&y.1));
            let id = match hit {
                Some((i, _)) => {
                    (live[i].1, live[i].2) = (b, n);
                    live[i].0
                }
                None => {
                    live.push((next, b, n));
                    next += 1;
                    next - 1
                }
            };
            used.push(id);
            row.push(Face { id, pts: p.iter().map(|q| [q[0] / w as f32, q[1] / h as f32]).collect() });
        }
        frames.push(row);
    }
    Ok(Faces { fps: reel.fps / every as f64, frames: calm(frames) })
}

/// Redam getaran kecil titik wajah; gerakan sungguhan tetap diikuti.
fn calm(v: Vec<Vec<Face>>) -> Vec<Vec<Face>> {
    (0..v.len())
        .map(|i| {
            v[i].iter()
                .map(|f| {
                    let b = f.bounds();
                    let still = (b[2] - b[0]).max(1e-4) * 0.02;
                    let near: Vec<&Face> = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|j| v.get(j)?.iter().find(|g| g.id == f.id)).collect();
                    let pts = f.pts.iter().enumerate().map(|(k, p)| {
                        let (mut s, mut w) = (*p, 1.0);
                        for g in &near {
                            let q = g.pts[k];
                            let d = (q[0] - p[0]).hypot(q[1] - p[1]);
                            let g = 0.7 * (-(d / still).powi(2)).exp();
                            s = [s[0] + q[0] * g, s[1] + q[1] * g];
                            w += g;
                        }
                        [s[0] / w, s[1] / w]
                    });
                    Face { id: f.id, pts: pts.collect() }
                })
                .collect()
        })
        .collect()
}
