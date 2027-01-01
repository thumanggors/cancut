//! Simpan otomatis, daftar proyek, pemulihan setelah crash, dan setelan.
use crate::model::Project;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("CANCUT_DATA") {
        return d.into();
    }
    crate::sistem::data_dir()
}
pub fn cache_dir() -> PathBuf {
    if let Ok(d) = std::env::var("CANCUT_DATA") {
        return Path::new(&d).join("cache");
    }
    crate::sistem::cache_dir()
}

pub fn new_id() -> String {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    format!("{t:x}-{:x}-{:x}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// Validasi ID proyek agar aman dipakai sebagai nama berkas (mencegah path traversal).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 96 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Tulis ke file sementara lalu ganti nama, supaya file lama tidak pernah rusak setengah jalan.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("cancut");
    let tmp = path.with_file_name(format!(".{fname}.{}.tmp", new_id()));
    let res = (|| -> Result<()> {
        let mut f = File::create(&tmp).with_context(|| format!("Tidak bisa menulis {}", tmp.display()))?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

pub fn load_file(p: &Path) -> Result<Project> {
    let b = std::fs::read(p).with_context(|| format!("Tidak bisa membuka {}", p.display()))?;
    let mut proj: Project = serde_json::from_slice(&b).context("File proyek rusak atau bukan proyek CanCut")?;
    if !valid_id(&proj.id) {
        anyhow::bail!("ID proyek tidak valid");
    }
    // Rapikan nilai kecepatan/crop/warna yang mungkin rusak di file JSON lama/eksternal.
    fn sanitize_tracks(tracks: &mut [crate::model::Track]) {
        for t in tracks {
            for c in &mut t.clips {
                c.speed = c.speed.sanitized();
                c.crop = c.crop.sanitized();
                c.color = c.color.sanitized();
                if let crate::model::Content::Group(inner) = &mut c.content {
                    sanitize_tracks(inner);
                }
            }
        }
    }
    sanitize_tracks(&mut proj.tracks);
    Ok(proj)
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub modified: SystemTime,
    pub seconds: f64,
    pub clips: usize,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "system", "dark", atau "light"
    pub theme: String,
    /// Warna aksen "#RRGGBB"; kosong = warna bawaan CanCut.
    pub aksen: String,
    pub provider: String,
    pub models: BTreeMap<String, String>,
    pub local_url: String,
    pub export_dir: String,
    pub whisper_model: String,
    pub language: String,
    pub snap: bool,
    /// Magnet track utama: klip video utama selalu rapat.
    pub pack: bool,
    /// Alamat pembaruan; kosong = alamat bawaan program.
    pub update_url: String,
    pub auto_update: bool,
    /// Unggah proyek ke cloud setiap kali ditutup. Mati sampai pengguna menyalakannya.
    pub auto_cloud: bool,
    /// Beranda komputer: daftar, bukan kisi.
    pub list_view: bool,
    /// Contoh efek, filter, dan transisi bergerak terus; mati = hanya saat disorot.
    pub moving_cards: bool,
    /// Pratinjau memakai salinan ringan 540p; mati = salinan lebih tajam.
    pub proxy: bool,
    /// Pembaca "Teks jadi suara": "perangkat" atau "gemini".
    pub sumber_suara: String,
    pub gemini_suara: String,
    pub gemini_gaya: String,
    /// Pengguna sudah menyetujui teksnya dikirim ke Google.
    pub gemini_setuju: bool,
    /// Kecepatan Agent AI menunjukkan pekerjaannya: "pelan", "normal", atau "langsung".
    pub agent_laju: String,
    /// Grafik warna yang ditampilkan: "histogram", "waveform", atau "vectorscope"; kosong = mati.
    pub scopes: String,
    /// Layar Warna (mode lanjutan) terbuka. Mati sampai pengguna membukanya.
    pub warna_lanjutan: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: if crate::sistem::PONSEL { "light" } else { "dark" }.into(),
            aksen: String::new(),
            provider: if crate::sistem::PONSEL { "openrouter" } else { "claude_cli" }.into(),
            models: BTreeMap::new(),
            local_url: "http://localhost:11434/v1".into(),
            export_dir: String::new(),
            whisper_model: "base".into(),
            language: "id".into(),
            snap: true,
            pack: crate::sistem::PONSEL,
            update_url: String::new(),
            auto_update: true,
            auto_cloud: false,
            list_view: false,
            moving_cards: true,
            proxy: true,
            sumber_suara: "perangkat".into(),
            gemini_suara: String::new(),
            gemini_gaya: String::new(),
            gemini_setuju: false,
            agent_laju: "normal".into(),
            scopes: String::new(),
            warna_lanjutan: false,
        }
    }
}

struct Slot {
    next: Option<Arc<Project>>,
    busy: bool,
    stop: bool,
    error: Option<String>,
    saved: Option<Instant>,
}

pub struct Store {
    pub dir: PathBuf,
    slot: Arc<(Mutex<Slot>, Condvar)>,
    worker: Option<std::thread::JoinHandle<()>>,
    session: Option<(PathBuf, File)>,
}

const HISTORY_EVERY: Duration = Duration::from_secs(300);
const HISTORY_KEEP: usize = 12;

impl Store {
    pub fn new(dir: PathBuf) -> Result<Store> {
        std::fs::create_dir_all(dir.join("projects"))?;
        std::fs::create_dir_all(dir.join("sessions"))?;
        let slot = Arc::new((Mutex::new(Slot { next: None, busy: false, stop: false, error: None, saved: None }), Condvar::new()));
        let (s, d) = (slot.clone(), dir.clone());
        let worker = std::thread::spawn(move || {
            let mut last: Option<(String, Instant)> = None;
            loop {
                let p = {
                    let mut g = s.0.lock().unwrap();
                    while g.next.is_none() && !g.stop {
                        g = s.1.wait(g).unwrap();
                    }
                    let Some(p) = g.next.take() else { return };
                    g.busy = true;
                    p
                };
                let keep = last.as_ref().is_none_or(|(id, t)| *id != p.id || t.elapsed() > HISTORY_EVERY);
                if keep {
                    let _ = archive(&d, &p.id);
                    last = Some((p.id.clone(), Instant::now()));
                }
                let r = serde_json::to_vec(&*p).map_err(Into::into).and_then(|b| write_atomic(&project_path(&d, &p.id), &b));
                let mut g = s.0.lock().unwrap();
                g.busy = false;
                match r {
                    Ok(()) => {
                        g.saved = Some(Instant::now());
                        g.error = None;
                    }
                    Err(e) => g.error = Some(format!("{e:#}")),
                }
                s.1.notify_all();
            }
        });
        Ok(Store { dir, slot, worker: Some(worker), session: None })
    }
    /// Simpan di latar; bila ada antrean, hanya versi terbaru yang ditulis.
    pub fn save(&self, p: Arc<Project>) {
        self.slot.0.lock().unwrap().next = Some(p);
        self.slot.1.notify_all();
    }
    pub fn flush(&self) {
        let mut g = self.slot.0.lock().unwrap();
        while g.next.is_some() || g.busy {
            g = self.slot.1.wait(g).unwrap();
        }
    }
    /// (sudah tersimpan semua, galat terakhir)
    pub fn status(&self) -> (bool, Option<String>) {
        let g = self.slot.0.lock().unwrap();
        (g.next.is_none() && !g.busy && g.saved.is_some(), g.error.clone())
    }
    pub fn load(&self, id: &str) -> Result<Project> {
        load_file(&project_path(&self.dir, id)).or_else(|e| {
            // Versi utama rusak: pakai cadangan terbaru.
            self.history(id).first().map(|h| load_file(h)).unwrap_or(Err(e))
        })
    }
    pub fn history(&self, id: &str) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(self.dir.join("projects").join(format!("{id}.history"))).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
        v.sort();
        v.reverse();
        v
    }
    pub fn list(&self) -> Vec<Entry> {
        self.entries("projects")
    }
    /// Proyek yang dihapus, terakhir dihapus lebih dulu.
    pub fn trash(&self) -> Vec<Entry> {
        self.entries("terhapus")
    }
    fn entries(&self, folder: &str) -> Vec<Entry> {
        let Ok(d) = std::fs::read_dir(self.dir.join(folder)) else { return vec![] };
        let mut v: Vec<Entry> = d
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| {
                let p = load_file(&e.path()).ok()?;
                Some(Entry { modified: e.metadata().ok()?.modified().ok()?, seconds: crate::model::secs(p.duration()), clips: p.clips().count(), id: p.id, name: p.name })
            })
            .collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.modified));
        v
    }
    pub fn delete(&self, id: &str) -> Result<()> {
        // Dipindah ke folder "terhapus" supaya masih bisa diselamatkan.
        let trash = self.dir.join("terhapus");
        std::fs::create_dir_all(&trash)?;
        let to = trash.join(format!("{id}.json"));
        std::fs::rename(project_path(&self.dir, id), &to)?;
        // Waktu ubahnya menjadi waktu dihapus, untuk urutan di Sampah.
        let _ = File::options().write(true).open(&to).and_then(|f| f.set_modified(SystemTime::now()));
        Ok(())
    }
    pub fn restore(&self, id: &str) -> Result<()> {
        let to = project_path(&self.dir, id);
        anyhow::ensure!(!to.exists(), "Proyek ini sudah ada di beranda");
        std::fs::rename(self.dir.join("terhapus").join(format!("{id}.json")), to).context("Proyek tidak bisa dipulihkan")
    }
    /// Hapus permanen satu proyek dari sampah beserta cadangannya.
    pub fn purge(&self, id: &str) -> Result<()> {
        std::fs::remove_file(self.dir.join("terhapus").join(format!("{id}.json"))).context("Proyek tidak bisa dihapus")?;
        if !project_path(&self.dir, id).exists() {
            let _ = std::fs::remove_dir_all(self.dir.join("projects").join(format!("{id}.history")));
        }
        Ok(())
    }
    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        self.flush();
        let mut p = self.load(id)?;
        p.name = name.into();
        write_atomic(&project_path(&self.dir, id), &serde_json::to_vec(&p)?)
    }
    /// Salinan proyek dengan id baru; medianya dipakai bersama.
    pub fn duplicate(&self, id: &str) -> Result<String> {
        self.flush();
        let mut p = self.load(id)?;
        p.id = new_id();
        p.name += " (salinan)";
        write_atomic(&project_path(&self.dir, &p.id), &serde_json::to_vec(&p)?)?;
        Ok(p.id)
    }

    /// Tandai proyek sebagai sedang dibuka. File ini terkunci selama CanCut hidup.
    pub fn begin_session(&mut self, project: &str) -> Result<()> {
        self.end_session();
        let p = self.dir.join("sessions").join(format!("{}.lock", new_id()));
        let mut f = File::create(&p)?;
        f.write_all(project.as_bytes())?;
        f.sync_all()?;
        f.lock()?;
        self.session = Some((p, f));
        Ok(())
    }
    pub fn end_session(&mut self) {
        if let Some((p, f)) = self.session.take() {
            drop(f);
            let _ = std::fs::remove_file(p);
        }
    }
    /// Proyek dari sesi yang mati tanpa ditutup dengan benar.
    pub fn crashed(&self) -> Vec<String> {
        let mut out = vec![];
        for e in std::fs::read_dir(self.dir.join("sessions")).into_iter().flatten().flatten() {
            let p = e.path();
            if self.session.as_ref().is_some_and(|s| s.0 == p) {
                continue;
            }
            // Masih terkunci berarti CanCut lain sedang berjalan.
            let Ok(f) = File::options().read(true).write(true).open(&p) else { continue };
            if f.try_lock().is_err() {
                continue;
            }
            let _ = f.unlock();
            drop(f);
            if let Ok(id) = std::fs::read_to_string(&p)
                && project_path(&self.dir, &id).exists()
                && !out.contains(&id)
            {
                out.push(id);
            }
            let _ = std::fs::remove_file(&p);
        }
        out
    }
    pub fn settings(&self) -> Settings {
        std::fs::read(self.dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        write_atomic(&self.dir.join("settings.json"), &serde_json::to_vec_pretty(s)?)
    }
}
impl Drop for Store {
    fn drop(&mut self) {
        self.slot.0.lock().unwrap().stop = true;
        self.slot.1.notify_all();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

/// Gambar kecil proyek untuk beranda.
pub fn cover_path(dir: &Path, id: &str) -> PathBuf {
    let safe = if valid_id(id) { id } else { "_invalid_" };
    dir.join("sampul").join(format!("{safe}.jpg"))
}
pub fn project_path(dir: &Path, id: &str) -> PathBuf {
    let safe = if valid_id(id) { id } else { "_invalid_" };
    dir.join("projects").join(format!("{safe}.json"))
}
fn archive(dir: &Path, id: &str) -> Result<()> {
    let src = project_path(dir, id);
    if !src.exists() {
        return Ok(());
    }
    let h = dir.join("projects").join(format!("{id}.history"));
    std::fs::create_dir_all(&h)?;
    let t = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    std::fs::copy(&src, h.join(format!("{t:014}.json")))?;
    let mut v: Vec<_> = std::fs::read_dir(&h)?.flatten().map(|e| e.path()).collect();
    v.sort();
    for old in v.iter().take(v.len().saturating_sub(HISTORY_KEEP)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}
