//! Pembaruan otomatis. Daftar versi (`pembaruan.json`) ditandatangani kunci rilis, jadi tempat
//! penyimpanannya tidak perlu dipercaya: file yang diubah orang lain selalu ditolak.
use anyhow::{Context, Result, bail, ensure};
use ring::signature::{ED25519, Ed25519KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Perangkat yang diperbarui. Tiap jenis punya daftar versi sendiri di alamat yang sama.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Windows,
    Android,
    Mac,
}
impl Device {
    pub const HERE: Device = if crate::sistem::PONSEL {
        Device::Android
    } else if cfg!(target_os = "macos") {
        Device::Mac
    } else {
        Device::Windows
    };
    pub fn list(self) -> &'static str {
        match self {
            Device::Windows => "pembaruan.json",
            Device::Android => "pembaruan-android.json",
            Device::Mac => "pembaruan-macos.json",
        }
    }
    fn ext(self) -> &'static str {
        match self {
            Device::Windows => ".exe",
            Device::Android => ".apk",
            Device::Mac => ".dmg",
        }
    }
}

/// Alamat bawaan yang tertanam di program; boleh kosong.
pub fn default_address() -> &'static str {
    // Belum ada rilis macOS, jadi tidak ada yang bisa dicek. Hapus begitu .dmg diterbitkan.
    if cfg!(target_os = "macos") {
        return "";
    }
    include_str!("../assets/pembaruan.txt").trim()
}
/// Kunci publik rilis. Pasangan rahasianya hanya ada di komputer pembuat.
pub fn release_key() -> Vec<u8> {
    unhex(include_str!("../assets/kunci-rilis.pub")).expect("kunci rilis tertanam rusak")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// Nama file installer, berada di tempat yang sama dengan daftarnya.
    pub file: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub notes: String,
}
/// Isi rilis disimpan sebagai teks utuh supaya yang diperiksa persis yang ditandatangani.
#[derive(Serialize, Deserialize)]
struct Signed {
    release: String,
    signature: String,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}
pub fn unhex(s: &str) -> Result<Vec<u8>> {
    let s = s.trim();
    ensure!(s.is_ascii() && s.len() % 2 == 0, "Teks heksadesimal tidak valid");
    (0..s.len()).step_by(2).map(|i| Ok(u8::from_str_radix(&s[i..i + 2], 16)?)).collect()
}
fn number(v: &str) -> Result<[u32; 3]> {
    let p: Vec<u32> = v.split('.').map(str::parse).collect::<Result<_, _>>().context("Nomor versi tidak valid")?;
    p.try_into().map_err(|_| anyhow::anyhow!("Nomor versi tidak valid: {v}"))
}
pub fn newer(a: &str, than: &str) -> Result<bool> {
    Ok(number(a)? > number(than)?)
}

/// Tandatangani satu rilis dengan kunci rahasia (PKCS#8). Dipakai saat membuat installer.
pub fn sign(secret: &[u8], r: &Release) -> Result<String> {
    let k = Ed25519KeyPair::from_pkcs8_maybe_unchecked(secret).map_err(|e| anyhow::anyhow!("Kunci rahasia tidak valid: {e}"))?;
    let release = serde_json::to_string(r)?;
    let signature = hex(k.sign(release.as_bytes()).as_ref());
    Ok(serde_json::to_string_pretty(&Signed { release, signature })?)
}
fn verify(text: &[u8], key: &[u8], d: Device) -> Result<Release> {
    let s: Signed = serde_json::from_slice(text).map_err(|_| anyhow::anyhow!("Isi daftar pembaruan tidak bisa dibaca. Periksa alamatnya."))?;
    UnparsedPublicKey::new(&ED25519, key).verify(s.release.as_bytes(), &unhex(&s.signature)?).map_err(|_| anyhow::anyhow!("Tanda tangan pembaruan tidak cocok, jadi ditolak"))?;
    let r: Release = serde_json::from_str(&s.release).context("Isi pembaruan tidak bisa dibaca")?;
    number(&r.version)?;
    let safe = r.file.ends_with(d.ext()) && !r.file.starts_with('.') && r.file.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    ensure!(safe && r.sha256.len() == 64 && r.size > 0 && r.size < 2 << 30, "Isi pembaruan tidak valid");
    Ok(r)
}

/// Tempat daftar versi dan installernya.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    Web(String),
    Folder(PathBuf),
}
fn place(address: &str) -> Result<Place> {
    let a = address.trim().trim_end_matches(['/', '\\']);
    ensure!(!a.is_empty(), "Alamat pembaruan belum diisi");
    let low = a.to_ascii_lowercase();
    if !low.starts_with("http://") && !low.starts_with("https://") {
        let p = PathBuf::from(a);
        ensure!(p.is_absolute(), "Alamat pembaruan harus berupa https://… atau folder lengkap");
        return Ok(Place::Folder(if low.ends_with(".json") { p.parent().unwrap_or(&p).into() } else { p }));
    }
    let host = low.split('/').nth(2).unwrap_or("").split(':').next().unwrap_or("");
    ensure!(low.starts_with("https://") || host == "127.0.0.1" || host == "localhost", "Alamat pembaruan harus memakai https://");
    // Halaman proyek GitHub: ambil rilis terbarunya.
    let parts: Vec<&str> = a.split('/').collect();
    if host == "github.com" && parts.len() == 5 {
        return Ok(Place::Web(format!("{a}/releases/latest/download")));
    }
    Ok(Place::Web(if low.ends_with(".json") { a[..a.rfind('/').unwrap()].into() } else { a.into() }))
}
impl Place {
    fn open(&self, file: &str, limit: Duration) -> Result<Box<dyn Read>> {
        match self {
            Place::Folder(d) => Ok(Box::new(std::fs::File::open(d.join(file)).with_context(|| format!("{file} tidak ditemukan di folder pembaruan"))?)),
            Place::Web(u) => {
                let a: ureq::Agent = ureq::Agent::config_builder()
                    .user_agent(format!("CanCut/{VERSION}"))
                    .https_only(u.to_ascii_lowercase().starts_with("https://"))
                    .timeout_connect(Some(Duration::from_secs(15)))
                    .timeout_global(Some(limit))
                    .build()
                    .into();
                let r = a.get(format!("{u}/{file}")).call().map_err(|e| match e {
                    ureq::Error::StatusCode(404) => anyhow::anyhow!("Belum ada {file} di alamat pembaruan"),
                    e => anyhow::anyhow!("Alamat pembaruan tidak bisa dibuka: {e}"),
                })?;
                Ok(Box::new(r.into_body().into_reader()))
            }
        }
    }
}

pub struct Updater {
    pub device: Device,
    pub address: String,
    pub key: Vec<u8>,
    pub current: String,
    /// Folder unduhan milik CanCut sendiri.
    pub dir: PathBuf,
}
impl Updater {
    /// Versi yang lebih baru dari yang berjalan, bila ada.
    pub fn check(&self) -> Result<Option<Release>> {
        let mut b = vec![];
        place(&self.address)?.open(self.device.list(), Duration::from_secs(30))?.take(256 << 10).read_to_end(&mut b).context("Daftar pembaruan tidak terbaca")?;
        let r = verify(&b, &self.key, self.device)?;
        Ok(newer(&r.version, &self.current)?.then_some(r))
    }
    /// Unduh installer, atau pakai yang sudah diunduh bila masih utuh.
    pub fn fetch(&self, r: &Release, stop: &dyn Fn() -> bool, progress: &dyn Fn(f32)) -> Result<PathBuf> {
        let out = self.dir.join(&r.file);
        if intact(&out, r) {
            return Ok(out);
        }
        // Sisa unduhan lama tidak dibutuhkan lagi.
        self.clear();
        std::fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join(format!("{}.part", r.file));
        let run = || -> Result<()> {
            let mut body = place(&self.address)?.open(&r.file, Duration::from_secs(3600))?.take(r.size + 1);
            let mut f = std::fs::File::create(&tmp)?;
            let (mut buf, mut n) = (vec![0u8; 1 << 18], 0u64);
            loop {
                if stop() {
                    bail!("Dibatalkan");
                }
                let k = body.read(&mut buf).context("Unduhan pembaruan terputus")?;
                if k == 0 {
                    break;
                }
                f.write_all(&buf[..k])?;
                n += k as u64;
                progress(n as f32 / r.size as f32);
            }
            f.sync_all()?;
            drop(f);
            ensure!(intact(&tmp, r), "File pembaruan rusak atau tidak cocok, jadi ditolak");
            std::fs::rename(&tmp, &out)?;
            Ok(())
        };
        run().inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })?;
        Ok(out)
    }
    /// Hapus installer yang pernah diunduh.
    pub fn clear(&self) {
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}
fn intact(p: &Path, r: &Release) -> bool {
    let Ok(mut f) = std::fs::File::open(p) else { return false };
    if f.metadata().map_or(0, |m| m.len()) != r.size {
        return false;
    }
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).is_ok() && hex(&h.finalize()) == r.sha256
}

/// Jalankan installer. Hasil `true` berarti CanCut harus menutup diri supaya filenya bisa diganti.
pub fn install(p: &Path, r: &Release) -> Result<bool> {
    ensure!(intact(p, r), "File pembaruan berubah sejak diunduh. Cek pembaruan lagi.");
    crate::sistem::install(p)
}
pub fn install_on_exit(p: &Path, r: &Release) -> Result<()> {
    ensure!(intact(p, r), "File pembaruan berubah sejak diunduh");
    crate::sistem::install_on_exit(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alamat_dan_versi() {
        let web = |s: &str| Place::Web(s.into());
        assert_eq!(place("https://github.com/a/b/").unwrap(), web("https://github.com/a/b/releases/latest/download"));
        assert_eq!(place("https://x.id/unduh/pembaruan.json").unwrap(), web("https://x.id/unduh"));
        assert_eq!(place("https://x.id/unduh").unwrap(), web("https://x.id/unduh"));
        let (folder, file) = if cfg!(windows) { ("D:\\rilis", "D:\\rilis\\pembaruan.json") } else { ("/rilis", "/rilis/pembaruan.json") };
        assert_eq!(place(file).unwrap(), Place::Folder(folder.into()));
        assert!(place("http://x.id").is_err() && place("").is_err() && place("rilis").is_err() && place("http://localhost.x.id").is_err());
        assert!(place("http://127.0.0.1:90/a").is_ok());
        assert!(newer("0.10.0", "0.9.9").unwrap() && !newer("0.2.0", "0.2.0").unwrap() && newer("1.x.0", "0.1.0").is_err() && newer("1.0", "0.1.0").is_err());
        assert_eq!(release_key().len(), 32);
        assert!(place("http://192.168.1.5:8717").is_err());
    }
}
