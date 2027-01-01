//! Cloud: proyek beserta medianya di folder CanCut di Google Drive milik pengguna sendiri.
//! Tidak ada yang diunggah tanpa diminta. Tiap file dikenali dari sidik SHA-256 isinya, jadi video
//! yang sama tidak diunggah dua kali dan file yang rusak di jalan ditolak.
use crate::akun::{Account, DRIVE, OFFLINE, escape, http};
use crate::model::Project;
use crate::store::{load_file, project_path, write_atomic};
use crate::update::hex;
use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MARK: &str = "awan:";
/// Kelipatan 256 KB, sesuai aturan Drive.
const PART: u64 = 8 << 20;
const TRIES: u32 = 6;
const MANIFEST_MAX: u64 = 64 << 20;
const COVER_MAX: u64 = 1 << 20;

/// Keterangan singkat untuk daftar cloud, disimpan di kolom deskripsi file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brief {
    pub name: String,
    pub seconds: f64,
    pub clips: usize,
    pub bytes: u64,
    pub device: String,
}
/// Satu proyek di cloud.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub project: String,
    pub brief: Brief,
    pub modified: SystemTime,
    file: String,
    stamp: String,
    /// (id file, sidik) gambar sampulnya.
    cover: Option<(String, String)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub used: u64,
    /// Kosong untuk akun tanpa batas.
    pub limit: Option<u64>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Sent {
    Done,
    /// Versi di cloud diubah dari perangkat lain sejak terakhir disamakan.
    Conflict,
}
/// Proyek yang sudah diunduh lengkap, belum masuk ke daftar perangkat ini.
#[derive(Debug)]
pub struct Fetched {
    pub project: Project,
    stamp: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Part {
    sha256: String,
    size: u64,
    name: String,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    cancut: u32,
    /// Lokasi file di dalamnya sudah diganti `awan:<sidik>`.
    project: Project,
    files: Vec<Part>,
}
/// Yang diingat perangkat ini tentang cloud.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    /// id proyek -> (sidik versi cloud, sidik versi lokal) saat terakhir sama.
    synced: BTreeMap<String, (String, String)>,
    /// lokasi -> (ukuran, waktu ubah, sidik), supaya video besar tidak dibaca ulang.
    hashes: BTreeMap<String, (u64, u64, String)>,
}

#[derive(Clone)]
struct Remote {
    id: String,
    name: String,
    size: u64,
    sha256: String,
    modified: String,
    description: String,
}

pub struct Cloud {
    pub account: Arc<Account>,
    data: PathBuf,
    memory: Mutex<Memory>,
}

fn sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn local_hash(p: &Project) -> Result<String> {
    Ok(hex(&Sha256::digest(serde_json::to_vec(p)?)))
}
fn mtime(m: &std::fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}
/// Semua lokasi file yang dipakai proyek: media dan LUT (termasuk di dalam klip gabungan).
fn paths(p: &mut Project) -> impl Iterator<Item = &mut String> {
    fn walk<'a>(tracks: &'a mut [crate::model::Track], out: &mut Vec<&'a mut String>) {
        for t in tracks {
            for c in &mut t.clips {
                if let Some(l) = &mut c.lut {
                    out.push(&mut l.path);
                }
                if let crate::model::Content::Group(inner) = &mut c.content {
                    walk(inner, out);
                }
            }
        }
    }
    let mut out: Vec<&mut String> = p.media.iter_mut().map(|m| &mut m.path).collect();
    walk(&mut p.tracks, &mut out);
    out.into_iter()
}
fn base(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}
/// Nama file dari cloud tidak dipercaya begitu saja: tanpa folder, tanpa huruf terlarang.
fn tidy(name: &str) -> String {
    let s: String = base(name).chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '-' } else { c }).collect();
    let (stem, ext) = s.rsplit_once('.').unwrap_or((&s, ""));
    let stem: String = stem.trim_matches(['.', ' ']).chars().take(80).collect();
    let ext: String = ext.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    // Garis bawah di depan menghindari nama khusus Windows seperti CON atau NUL.
    let plain = stem.len() > 4 && !stem.starts_with('-');
    format!("{}{stem}{}{ext}", if plain { "" } else { "_" }, if ext.is_empty() { "" } else { "." })
}
/// "2026-12-27T10:20:30.123Z" menjadi waktu sistem.
fn time(s: &str) -> SystemTime {
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).take(6).filter_map(|v| v.parse().ok()).collect();
    let [y, m, d, h, min, sec] = n[..] else { return UNIX_EPOCH };
    let (y, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m2 + 2) / 5 + d - 1 - 719_468;
    UNIX_EPOCH + Duration::from_secs((days * 86_400 + h * 3600 + min * 60 + sec).max(0) as u64)
}

/// Isi yang dikirim sambil melaporkan kemajuan dan bisa dihentikan.
struct Feed<'a> {
    f: std::io::Take<&'a mut File>,
    stop: &'a dyn Fn() -> bool,
    sent: &'a mut dyn FnMut(u64),
}
impl Read for Feed<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if (self.stop)() {
            return Err(std::io::Error::other("Dibatalkan"));
        }
        let n = self.f.read(b)?;
        (self.sent)(n as u64);
        Ok(n)
    }
}

impl Cloud {
    pub fn new(account: Arc<Account>, data: PathBuf) -> Cloud {
        let memory = std::fs::read(data.join("awan.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Cloud { account, data, memory: Mutex::new(memory) }
    }
    fn remember(&self, f: impl FnOnce(&mut Memory)) -> Result<()> {
        let mut m = self.memory.lock().unwrap();
        f(&mut m);
        write_atomic(&self.data.join("awan.json"), &serde_json::to_vec(&*m)?)
    }

    // ---------- Percakapan dengan Drive ----------

    /// Panggil Drive; izin yang habis diperbarui sekali, gangguan singkat diulang.
    fn call(&self, stop: &dyn Fn() -> bool, f: &dyn Fn(&str) -> Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<ureq::http::Response<ureq::Body>> {
        let mut renewed = false;
        for n in 0.. {
            ensure!(!stop(), "Dibatalkan");
            let t = self.account.token()?;
            match f(&t) {
                Ok(r) if r.status() == 401 && !renewed => {
                    renewed = true;
                    self.account.stale(&t);
                    continue;
                }
                Ok(mut r) => {
                    let st = r.status().as_u16();
                    if st < 400 {
                        return Ok(r);
                    }
                    let v: Value = r.body_mut().with_config().limit(1 << 20).read_json().unwrap_or_default();
                    let why = v.pointer("/error/errors/0/reason").and_then(Value::as_str).unwrap_or("");
                    let again = st == 429 || st >= 500 || why.contains("ateLimitExceeded");
                    if !again || n >= TRIES {
                        return Err(refusal(st, why, v.pointer("/error/message").and_then(Value::as_str).unwrap_or("")));
                    }
                }
                Err(_) if n < TRIES => {}
                Err(e) => bail!("{OFFLINE} ({e})"),
            }
            pause(n, stop)?;
        }
        unreachable!()
    }
    fn json(&self, url: &str, stop: &dyn Fn() -> bool) -> Result<Value> {
        self.call(stop, &|t| http(url, Duration::from_secs(60)).get(url).header("Authorization", format!("Bearer {t}")).call())?.body_mut().with_config().limit(MANIFEST_MAX).read_json().context("Jawaban Google Drive tidak bisa dibaca")
    }
    fn files(&self, stop: &dyn Fn() -> bool) -> Result<Vec<Remote>> {
        let (mut out, mut page) = (vec![], String::new());
        loop {
            let fields = escape("nextPageToken,files(id,name,size,sha256Checksum,modifiedTime,description)");
            let next = if page.is_empty() { String::new() } else { format!("&pageToken={}", escape(&page)) };
            let v = self.json(&format!("{}/files?spaces=appDataFolder&pageSize=1000&fields={fields}{next}", self.account.server.drive), stop)?;
            out.extend(v["files"].as_array().context("Daftar cloud tidak bisa dibaca")?.iter().map(remote));
            match v["nextPageToken"].as_str() {
                Some(p) if p != page && !p.is_empty() => page = p.into(),
                _ => return Ok(out),
            }
        }
    }
    /// Proyek di cloud, terbaru dulu, dan ruang Drive yang terpakai.
    pub fn list(&self) -> Result<(Vec<Item>, Option<Space>)> {
        let go = || false;
        let items = items(&self.files(&go)?);
        // Ruang hanya keterangan tambahan; daftar tetap tampil tanpanya.
        let v = self.json(&format!("{}/about?fields=storageQuota", self.account.server.drive), &go).unwrap_or_default();
        let n = |k: &str| v["storageQuota"][k].as_str().and_then(|s| s.parse().ok());
        Ok((items, n("usage").map(|used| Space { used, limit: n("limit") })))
    }

    /// Tempat sampul proyek cloud di perangkat ini, bila proyeknya punya sampul.
    pub fn cover_path(&self, i: &Item) -> Option<PathBuf> {
        i.cover.as_ref().map(|c| self.data.join("sampul-awan").join(format!("{}.jpg", c.1)))
    }
    /// Unduh sampul yang belum ada. Kegagalan di sini tidak mengganggu daftarnya.
    pub fn covers(&self, v: &[Item]) -> bool {
        let mut new = false;
        for (p, (id, want)) in v.iter().filter_map(|i| Some((self.cover_path(i)?, i.cover.as_ref()?))) {
            if p.exists() {
                continue;
            }
            let url = format!("{}/files/{}?alt=media", self.account.server.drive, escape(id));
            let get = || -> Result<()> {
                let mut b = vec![];
                self.call(&|| false, &|t| http(&url, Duration::from_secs(30)).get(&url).header("Authorization", format!("Bearer {t}")).call())?.into_body().into_reader().take(COVER_MAX).read_to_end(&mut b)?;
                ensure!(&hex(&Sha256::digest(&b)) == want, "Sampul rusak");
                std::fs::create_dir_all(p.parent().unwrap())?;
                write_atomic(&p, &b)
            };
            new |= get().is_ok();
        }
        new
    }
    /// Benar bila proyek ini belum berubah sejak terakhir disamakan dengan cloud.
    pub fn same(&self, p: &Project) -> bool {
        self.memory.lock().unwrap().synced.get(&p.id).is_some_and(|s| local_hash(p).is_ok_and(|h| h == s.1))
    }

    /// Unggah satu file. `over` menggantikan isi file yang sudah ada.
    fn put(&self, name: &str, about: &str, over: Option<&str>, f: &mut File, size: u64, want: &str, stop: &dyn Fn() -> bool, sent: &mut dyn FnMut(u64)) -> Result<Remote> {
        let mut meta = json!({"name": name, "description": about, "mimeType": "application/octet-stream"});
        if over.is_none() {
            meta["parents"] = json!(["appDataFolder"]);
        }
        let base = &self.account.server.upload;
        let url = format!("{base}{}?uploadType=resumable&fields={}", over.map_or(String::new(), |i| format!("/{}", escape(i))), escape("id,name,size,sha256Checksum,modifiedTime,description"));
        let begin = || -> Result<String> {
            let r = self.call(stop, &|t| {
                let a = http(&url, Duration::from_secs(60));
                let q = if over.is_some() { a.patch(&url) } else { a.post(&url) };
                q.header("Authorization", format!("Bearer {t}")).header("X-Upload-Content-Length", size.to_string()).send_json(&meta)
            })?;
            let l = r.headers().get("location").and_then(|v| v.to_str().ok()).context("Google Drive tidak memberi tempat mengunggah")?;
            // Alamat sesi adalah kunci menulis, jadi tidak boleh turun ke http biasa.
            ensure!(l.starts_with("https://") || !base.starts_with("https://"), "Alamat unggahan tidak aman");
            Ok(l.into())
        };
        let (mut session, mut at, mut bad, mut restarted, mut ask) = (begin()?, 0u64, 0u32, false, false);
        loop {
            ensure!(!stop(), "Dibatalkan");
            let http = http(&session, Duration::from_secs(1800));
            let n = PART.min(size - at);
            let r = if ask {
                http.put(&session).header("Content-Range", format!("bytes */{size}")).send_empty()
            } else {
                f.seek(SeekFrom::Start(at))?;
                let mut now = at;
                let mut tell = |k: u64| {
                    now += k;
                    sent(now);
                };
                let mut body = Feed { f: (&mut *f).take(n), stop, sent: &mut tell };
                http.put(&session).header("Content-Range", format!("bytes {at}-{}/{size}", at + n - 1)).header("Content-Length", n.to_string()).send(ureq::SendBody::from_reader(&mut body))
            };
            ensure!(!stop(), "Dibatalkan");
            match r {
                Ok(mut r) => match r.status().as_u16() {
                    200 | 201 => {
                        let v: Value = r.body_mut().with_config().limit(1 << 20).read_json().context("Jawaban Google Drive tidak bisa dibaca")?;
                        let x = remote(&v);
                        if x.size != size || x.sha256 != want {
                            if over.is_none() {
                                let _ = self.erase(&x.id);
                            }
                            bail!("File berubah atau rusak saat diunggah. Coba lagi.");
                        }
                        return Ok(x);
                    }
                    308 => {
                        let got = r.headers().get("range").and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit('-').next()?.parse::<u64>().ok()).map_or(0, |v| v + 1).min(size);
                        if got > at {
                            bad = 0;
                        } else if !ask {
                            bad += 1;
                        }
                        at = got;
                        // Semua sudah diterima tetapi belum disahkan: tanyakan lagi.
                        ask = got == size;
                        bad += ask as u32;
                        sent(at);
                    }
                    404 | 410 if !restarted => {
                        restarted = true;
                        ask = false;
                        (session, at) = (begin()?, 0);
                    }
                    429 | 500.. => {
                        bad += 1;
                        ask = true;
                    }
                    st => {
                        let v: Value = r.body_mut().with_config().limit(1 << 20).read_json().unwrap_or_default();
                        return Err(refusal(st, v.pointer("/error/errors/0/reason").and_then(Value::as_str).unwrap_or(""), v.pointer("/error/message").and_then(Value::as_str).unwrap_or("")));
                    }
                },
                Err(e) if bad >= TRIES => bail!("Unggahan terputus. {OFFLINE} ({e})"),
                Err(_) => {
                    bad += 1;
                    ask = true;
                }
            }
            ensure!(bad <= TRIES, "Unggahan terputus. {OFFLINE}.");
            if bad > 0 {
                pause(bad - 1, stop)?;
            }
        }
    }
    fn erase(&self, id: &str) -> Result<()> {
        let url = format!("{}/files/{}", self.account.server.drive, escape(id));
        self.call(&|| false, &|t| http(&url, Duration::from_secs(60)).delete(&url).header("Authorization", format!("Bearer {t}")).call()).map(|_| ())
    }
    fn manifest(&self, r: &Remote, stop: &dyn Fn() -> bool) -> Result<Manifest> {
        ensure!(r.size < MANIFEST_MAX, "Proyek di cloud tidak valid");
        let url = format!("{}/files/{}?alt=media", self.account.server.drive, escape(&r.id));
        let mut b = vec![];
        self.call(stop, &|t| http(&url, Duration::from_secs(120)).get(&url).header("Authorization", format!("Bearer {t}")).call())?.into_body().into_reader().take(MANIFEST_MAX).read_to_end(&mut b).context("Unduhan terputus")?;
        ensure!(hex(&Sha256::digest(&b)) == r.sha256, "Proyek di cloud berubah saat diunduh. Coba lagi.");
        let m: Manifest = serde_json::from_slice(&b).map_err(|_| anyhow!("Proyek ini dibuat versi CanCut yang lebih baru. Perbarui CanCut dulu."))?;
        ensure!(m.cancut == 1, "Proyek ini dibuat versi CanCut yang lebih baru. Perbarui CanCut dulu.");
        let id = &m.project.id;
        let safe = !id.is_empty() && id.len() < 100 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        ensure!(safe && m.files.iter().all(|f| sha(&f.sha256)), "Proyek di cloud tidak valid");
        Ok(m)
    }

    // ---------- Unggah ----------

    fn hash(&self, path: &str, stop: &dyn Fn() -> bool, read: &mut dyn FnMut(u64)) -> Result<Part> {
        let gone = || format!("{} tidak ditemukan. Buka proyeknya dan hubungkan ulang filenya dulu.", base(path));
        let mut f = File::open(path).with_context(gone)?;
        let m = f.metadata()?;
        ensure!(m.is_file() && m.len() > 0, gone());
        let (size, t) = (m.len(), mtime(&m));
        let known = self.memory.lock().unwrap().hashes.get(path).filter(|h| h.0 == size && h.1 == t).map(|h| h.2.clone());
        let sha256 = match known {
            Some(h) => h,
            None => {
                let (mut h, mut b) = (Sha256::new(), vec![0u8; 1 << 20]);
                loop {
                    ensure!(!stop(), "Dibatalkan");
                    let n = f.read(&mut b)?;
                    if n == 0 {
                        break;
                    }
                    h.update(&b[..n]);
                    read(n as u64);
                }
                let s = hex(&h.finalize());
                self.remember(|m| {
                    m.hashes.insert(path.into(), (size, t, s.clone()));
                })?;
                s
            }
        };
        Ok(Part { sha256, size, name: base(path).into() })
    }
    /// Unggah proyek beserta medianya. `over` menimpa versi cloud meski diubah dari perangkat lain.
    pub fn upload(&self, p: &Project, over: bool, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Result<Sent> {
        let there = self.files(stop)?;
        let name = format!("proyek-{}", p.id);
        let mut old: Vec<&Remote> = there.iter().filter(|r| r.name == name).collect();
        old.sort_by(|a, b| b.modified.cmp(&a.modified));
        let known = self.memory.lock().unwrap().synced.get(&p.id).map(|s| s.0.clone());
        if let Some(o) = old.first()
            && !over
            && known.as_ref() != Some(&o.sha256)
        {
            return Ok(Sent::Conflict);
        }
        // Menghitung sidik dihitung sepersepuluh perjalanan.
        let mut q = p.clone();
        let all: BTreeSet<String> = paths(&mut q).map(|s| s.clone()).collect();
        let bytes: u64 = all.iter().filter_map(|f| f_len(f)).sum::<u64>().max(1);
        let (mut parts, mut done) = (BTreeMap::new(), 0u64);
        for f in &all {
            parts.insert(f.clone(), self.hash(f, stop, &mut |n| {
                done += n;
                progress(0.1 * done as f32 / bytes as f32);
            })?);
        }
        let files: Vec<Part> = parts.values().map(|x| (x.sha256.clone(), x.clone())).collect::<BTreeMap<_, _>>().into_values().collect();
        let have: BTreeSet<&str> = there.iter().filter(|r| r.name.strip_prefix("media-") == Some(&r.sha256)).map(|r| r.sha256.as_str()).collect();
        let total: u64 = files.iter().filter(|f| !have.contains(f.sha256.as_str())).map(|f| f.size).sum::<u64>().max(1);
        let mut before = 0;
        for (path, x) in &parts {
            // Dua lokasi dengan isi yang sama cukup sekali.
            if have.contains(x.sha256.as_str()) || parts.iter().take_while(|y| y.0 != path).any(|y| y.1.sha256 == x.sha256) {
                continue;
            }
            let mut f = File::open(path)?;
            ensure!(f.metadata()?.len() == x.size, "{} berubah saat diunggah. Coba lagi.", x.name);
            let r = self.put(&format!("media-{}", x.sha256), "", None, &mut f, x.size, &x.sha256, stop, &mut |n| progress(0.1 + 0.88 * (before + n) as f32 / total as f32));
            if r.is_err() && !stop() {
                // Bisa jadi isinya berubah tanpa mengubah ukuran dan waktu; hitung ulang lain kali.
                self.remember(|m| {
                    m.hashes.remove(path);
                })?;
            }
            r.with_context(|| x.name.clone())?;
            before += x.size;
        }
        // Proyeknya paling akhir, jadi yang terlihat di cloud selalu lengkap.
        for s in paths(&mut q) {
            *s = format!("{MARK}{}", parts[s].sha256);
        }
        let brief = Brief { name: p.name.clone(), seconds: crate::model::secs(p.duration()), clips: p.clips().count(), bytes: files.iter().map(|f| f.size).sum(), device: crate::sistem::NAMA.into() };
        let b = serde_json::to_vec(&Manifest { cancut: 1, project: q, files })?;
        let tmp = self.data.join("unggah.tmp");
        std::fs::write(&tmp, &b)?;
        let mut f = File::open(&tmp)?;
        let r = self.put(&name, &serde_json::to_string(&brief)?, old.first().map(|o| o.id.as_str()), &mut f, b.len() as u64, &hex(&Sha256::digest(&b)), stop, &mut |_| ());
        drop(f);
        let _ = std::fs::remove_file(&tmp);
        let r = r?;
        for x in old.iter().skip(1) {
            let _ = self.erase(&x.id);
        }
        // Sampul hanya hiasan: gagal di sini tidak menggagalkan unggahan.
        if let Ok(b) = std::fs::read(crate::store::cover_path(&self.data, &p.id))
            && !b.is_empty()
            && (b.len() as u64) < COVER_MAX
        {
            let (name, want) = (format!("sampul-{}", p.id), hex(&Sha256::digest(&b)));
            let was = there.iter().find(|r| r.name == name);
            if was.is_none_or(|w| w.sha256 != want)
                && let Ok(mut f) = File::open(crate::store::cover_path(&self.data, &p.id))
            {
                let _ = self.put(&name, "", was.map(|w| w.id.as_str()), &mut f, b.len() as u64, &want, stop, &mut |_| ());
            }
        }
        let local = local_hash(p)?;
        self.remember(|m| {
            m.synced.insert(p.id.clone(), (r.sha256, local));
            if m.hashes.len() > 2000 {
                m.hashes.retain(|k, _| f_len(k).is_some());
            }
        })?;
        progress(1.0);
        Ok(Sent::Done)
    }

    // ---------- Unduh ----------

    /// Unduh proyek dan medianya, lalu periksa tiap file. Daftar proyek belum diubah.
    pub fn download(&self, i: &Item, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Result<Fetched> {
        let there = self.files(stop)?;
        let r = there.iter().find(|r| r.id == i.file).context("Proyek ini sudah tidak ada di cloud. Muat ulang daftarnya.")?;
        let m = self.manifest(r, stop)?;
        // File yang masih ada di perangkat ini tidak diunduh lagi.
        let mut at: BTreeMap<String, String> = BTreeMap::new();
        let mine: Vec<String> = load_file(&project_path(&self.data, &m.project.id)).map(|mut p| paths(&mut p).map(|s| s.clone()).collect()).unwrap_or_default();
        for f in mine {
            if f_len(&f).is_some_and(|n| m.files.iter().any(|x| x.size == n))
                && let Ok(x) = self.hash(&f, stop, &mut |_| ())
            {
                at.insert(x.sha256, f);
            }
        }
        for f in &m.files {
            let p = self.data.join("awan").join(&f.sha256).join(tidy(&f.name));
            if !at.contains_key(&f.sha256) && f_len(&p.to_string_lossy()) == Some(f.size) {
                at.insert(f.sha256.clone(), p.to_string_lossy().into_owned());
            }
        }
        let need: Vec<&Part> = m.files.iter().filter(|f| !at.contains_key(&f.sha256)).collect();
        let total: u64 = need.iter().map(|f| f.size).sum();
        std::fs::create_dir_all(&self.data)?;
        if let Some(free) = crate::sistem::free_bytes(&self.data) {
            ensure!(free > total + (200 << 20), "Ruang {} kurang: proyek ini butuh {}.", crate::sistem::PERANGKAT, crate::export::human(total));
        }
        let mut before = 0;
        for f in need {
            let r = there.iter().find(|r| r.name == format!("media-{}", f.sha256) && r.size == f.size).with_context(|| format!("{} tidak ada di cloud. Unggah ulang proyek ini dari perangkat asalnya.", tidy(&f.name)))?;
            let p = self.get(r, f, stop, &|n| progress((before + n) as f32 / total.max(1) as f32))?;
            at.insert(f.sha256.clone(), p.to_string_lossy().into_owned());
            before += f.size;
        }
        let mut p = m.project;
        let lost = "Proyek di cloud tidak valid";
        for s in paths(&mut p) {
            *s = at.get(s.strip_prefix(MARK).context(lost)?).context(lost)?.clone();
        }
        for x in &mut p.media {
            x.name = tidy_label(&x.name);
            let i = std::fs::metadata(&x.path)?;
            (x.size, x.mtime) = (i.len(), mtime(&i));
        }
        progress(1.0);
        Ok(Fetched { project: p, stamp: r.sha256.clone() })
    }
    fn get(&self, r: &Remote, f: &Part, stop: &dyn Fn() -> bool, progress: &dyn Fn(u64)) -> Result<PathBuf> {
        let dir = self.data.join("awan").join(&f.sha256);
        std::fs::create_dir_all(&dir)?;
        let (out, tmp) = (dir.join(tidy(&f.name)), dir.join("unduh.part"));
        let run = || -> Result<()> {
            let mut o = File::create(&tmp)?;
            let (mut h, mut n, mut bad) = (Sha256::new(), 0u64, 0);
            let url = format!("{}/files/{}?alt=media", self.account.server.drive, escape(&r.id));
            while n < f.size {
                let x = self.call(stop, &|t| {
                    let q = http(&url, Duration::from_secs(6 * 3600)).get(&url).header("Authorization", format!("Bearer {t}"));
                    if n > 0 { q.header("Range", format!("bytes={n}-")) } else { q }.call()
                })?;
                ensure!(x.status() == if n == 0 { 200 } else { 206 }, "Unduhan tidak bisa dilanjutkan. Coba lagi.");
                let (mut body, mut b, start) = (x.into_body().into_reader().take(f.size - n + 1), vec![0u8; 1 << 18], n);
                loop {
                    ensure!(!stop(), "Dibatalkan");
                    let Ok(k) = body.read(&mut b) else { break };
                    if k == 0 {
                        break;
                    }
                    o.write_all(&b[..k]).context("Tidak bisa menulis unduhan")?;
                    h.update(&b[..k]);
                    n += k as u64;
                    progress(n);
                }
                if n < f.size {
                    bad = if n > start { 0 } else { bad + 1 };
                    ensure!(bad < TRIES, "Unduhan terputus. {OFFLINE}.");
                    pause(bad, stop)?;
                }
            }
            o.sync_all()?;
            ensure!(n == f.size && hex(&h.finalize()) == f.sha256, "{} rusak di jalan, jadi ditolak. Coba lagi.", tidy(&f.name));
            drop(o);
            std::fs::rename(&tmp, &out)?;
            Ok(())
        };
        run().inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_dir(&dir);
        })?;
        Ok(out)
    }
    /// Masukkan hasil unduhan ke daftar proyek. Bila proyek yang sama sudah diubah di perangkat ini
    /// (atau `keep`), versi lokal dibiarkan dan yang dari cloud menjadi salinan. Hasil benar = salinan.
    pub fn place(&self, f: Fetched, keep: bool) -> Result<(Project, bool)> {
        let mut p = f.project;
        let changed = project_path(&self.data, &p.id).exists() && {
            let known = self.memory.lock().unwrap().synced.get(&p.id).map(|s| s.1.clone());
            let now = load_file(&project_path(&self.data, &p.id)).and_then(|l| local_hash(&l)).ok();
            known.is_none() || known != now
        };
        let copy = changed || keep;
        if copy {
            p.id = crate::store::new_id();
            p.name += " (dari cloud)";
        }
        write_atomic(&project_path(&self.data, &p.id), &serde_json::to_vec(&p)?)?;
        if !copy {
            let local = local_hash(&p)?;
            self.remember(|m| {
                m.synced.insert(p.id.clone(), (f.stamp, local));
            })?;
        }
        Ok((p, copy))
    }

    /// Hapus proyek dari cloud, lalu media yang tidak dipakai proyek cloud lain.
    pub fn remove(&self, i: &Item) -> Result<()> {
        let go = || false;
        let there = self.files(&go)?;
        let name = format!("proyek-{}", i.project);
        let (gone, rest): (Vec<&Remote>, Vec<&Remote>) = there.iter().filter(|r| r.name.starts_with("proyek-")).partition(|r| r.name == name);
        let mut mine = BTreeSet::new();
        for r in &gone {
            // Proyek yang rusak tetap boleh dihapus; medianya saja yang tertinggal.
            mine.extend(self.manifest(r, &go).map(|m| m.files).unwrap_or_default().into_iter().map(|f| f.sha256));
        }
        let cover = format!("sampul-{}", i.project);
        for r in gone.iter().copied().chain(there.iter().filter(|r| r.name == cover)) {
            self.erase(&r.id)?;
        }
        self.remember(|m| {
            m.synced.remove(&i.project);
        })?;
        for r in rest {
            if mine.is_empty() {
                break;
            }
            // Bila satu saja tidak terbaca, medianya dibiarkan daripada salah hapus.
            let Ok(m) = self.manifest(r, &go) else { return Ok(()) };
            for f in m.files {
                mine.remove(&f.sha256);
            }
        }
        for r in there.iter().filter(|r| r.name.strip_prefix("media-").is_some_and(|s| mine.contains(s))) {
            self.erase(&r.id)?;
        }
        Ok(())
    }
}

/// Hapus media hasil unduhan yang tidak dipakai proyek mana pun lagi. Mengembalikan jumlah byte.
pub fn sweep(data: &Path) -> u64 {
    // Semua proyek, cadangannya, dan isi Sampah masih bisa memakainya.
    let mut text = String::new();
    let mut look: Vec<PathBuf> = vec![data.join("projects"), data.join("terhapus")];
    while let Some(d) = look.pop() {
        for p in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.is_dir() {
                look.push(p);
            } else if p.extension().is_some_and(|x| x == "json") {
                let Ok(t) = std::fs::read_to_string(&p) else { return 0 };
                text.push_str(&t);
            }
        }
    }
    let mut n = 0;
    for d in std::fs::read_dir(data.join("awan")).into_iter().flatten().flatten() {
        let name = d.file_name().to_string_lossy().into_owned();
        if !sha(&name) || text.contains(&name) {
            continue;
        }
        for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let k = f.metadata().map_or(0, |m| m.len());
            if std::fs::remove_file(f.path()).is_ok() {
                n += k;
            }
        }
        let _ = std::fs::remove_dir(d.path());
    }
    n
}

fn f_len(p: &str) -> Option<u64> {
    std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len())
}
fn tidy_label(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(200).collect()
}
fn remote(v: &Value) -> Remote {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Remote { id: s("id"), name: s("name"), size: s("size").parse().unwrap_or(0), sha256: s("sha256Checksum"), modified: s("modifiedTime"), description: s("description") }
}
fn items(v: &[Remote]) -> Vec<Item> {
    let mut out: BTreeMap<&str, Item> = BTreeMap::new();
    for r in v {
        let Some(id) = r.name.strip_prefix("proyek-") else { continue };
        let mut brief: Brief = serde_json::from_str(&r.description).unwrap_or_default();
        brief.name = tidy_label(if brief.name.trim().is_empty() { "Tanpa judul" } else { &brief.name });
        let cover = v.iter().rfind(|c| c.name.strip_prefix("sampul-") == Some(id) && sha(&c.sha256) && c.size < COVER_MAX).map(|c| (c.id.clone(), c.sha256.clone()));
        let i = Item { project: id.into(), brief, modified: time(&r.modified), file: r.id.clone(), stamp: r.sha256.clone(), cover };
        if out.get(id).is_none_or(|o| o.modified < i.modified) {
            out.insert(id, i);
        }
    }
    let mut out: Vec<Item> = out.into_values().collect();
    out.sort_by(|a, b| (b.modified, &b.project).cmp(&(a.modified, &a.project)));
    out
}
fn pause(n: u32, stop: &dyn Fn() -> bool) -> Result<()> {
    for _ in 0..(4u32 << n.min(5)) {
        ensure!(!stop(), "Dibatalkan");
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}
fn refusal(st: u16, why: &str, text: &str) -> anyhow::Error {
    anyhow!(match (st, why) {
        (_, "storageQuotaExceeded") => "Ruang Google Drive Anda penuh. Kosongkan sebagian dulu.".into(),
        (_, "insufficientPermissions" | "insufficientScopes") => format!("CanCut belum mendapat izin penyimpanan ({DRIVE}). Keluar, lalu masuk lagi dan centang izinnya."),
        (_, "accessNotConfigured" | "SERVICE_DISABLED") => "Google Drive API belum diaktifkan di proyek Google Cloud milik CanCut.".into(),
        (401, _) => "Google menolak login ini. Keluar, lalu masuk lagi.".into(),
        (404, _) => "File tidak ada lagi di cloud. Muat ulang daftarnya.".into(),
        (429 | 500.., _) => "Google Drive sedang sibuk. Coba lagi nanti.".into(),
        _ => format!("Google Drive menolak permintaan ({st}{}{})", if text.is_empty() { "" } else { ": " }, text.chars().take(200).collect::<String>()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nama_dan_waktu() {
        assert_eq!(tidy("C:\\Users\\a\\Liburan 1.mp4"), "Liburan 1.mp4");
        for (a, b) in [("../../x.exe", "_x.exe"), ("CON.mp4", "_CON.mp4"), ("..", "_"), ("a:b?.m/p4", "_p4"), ("rahasia.txt:zone", "rahasia.txtzone"), ("NUL", "_NUL"), ("video. .mp4", "video.mp4")] {
            let t = tidy(a);
            assert!(!t.contains(['/', '\\', ':', '?']) && !t.starts_with('.') && !t.is_empty(), "{a} -> {t}");
            assert_eq!(t, b, "{a}");
        }
        let s = |t: &str| time(t).duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert_eq!((s("1970-01-02T00:00:01.000Z"), s("2024-02-29T12:00:00Z"), s("2026-12-27T00:00:00.5Z"), s("rusak")), (86_401, 1_709_208_000, 1_798_329_600, 0));
    }
}
