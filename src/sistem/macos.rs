//! Bagian khusus macOS.
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub const NAMA: &str = "macOS";
pub const PERANGKAT: &str = "Mac";
pub const IZIN_MIK: &str = "Periksa izin mikrofon CanCut di System Settings > Privacy & Security > Microphone.";
pub const BRANKAS: &str = "Keychain macOS";
pub const PANDUAN_SUARA_ID: &str = "Suara Indonesia belum ada di Mac ini. Tambahkan lewat System Settings > Accessibility > Spoken Content > System Voice, lalu buka ulang CanCut.";

const KEYCHAIN_SERVICE: &str = "CanCut";

/// Dipanggil sekali saat program dimulai.
pub fn init() {
    // Menulis ke pipa FFmpeg yang sudah berhenti harus menjadi galat biasa, bukan mematikan aplikasi.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
}

// ---------- Proses dan file ----------

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(f, b, at)
}
pub fn quiet(_: &mut Command) {}
pub fn background(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    unsafe {
        c.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 5);
            Ok(())
        });
    }
}
pub fn program_file(name: &str) -> String {
    name.to_string()
}
/// Folder tempat program berada (mis. `CanCut.app/Contents/MacOS` atau `target/release`).
pub fn home() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}
/// Folder `Contents/Resources` bila dijalankan dari bundel `.app`.
pub fn resources() -> Option<PathBuf> {
    let h = home()?;
    if h.file_name().is_some_and(|n| n == "MacOS") {
        let r = h.parent()?.join("Resources");
        if r.is_dir() {
            return Some(r);
        }
    }
    None
}
/// Cari program pendamping di PATH serta lokasi umum Homebrew dan lokal pengguna (Finder tidak mewariskan PATH shell).
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let local_bin = user_home().join(".local").join("bin");
    for extra in [PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin"), local_bin, PathBuf::from("/usr/bin")] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}
pub fn adopt(_: &Child) {}
pub fn pipe() -> Result<(File, File)> {
    let (r, w) = std::io::pipe()?;
    Ok((File::from(OwnedFd::from(r)), File::from(OwnedFd::from(w))))
}
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let p = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(p.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

// ---------- Folder ----------

fn user_home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}
pub fn data_dir() -> PathBuf {
    user_home().join("Library").join("Application Support").join("CanCut")
}
pub fn cache_dir() -> PathBuf {
    user_home().join("Library").join("Caches").join("CanCut")
}
pub fn video_dir() -> PathBuf {
    user_home().join("Movies")
}

// ---------- Huruf ----------

/// Huruf antarmuka: biasa dan tebal dari sistem macOS.
pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    if let Ok(b) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
        return [Some((b.clone(), 400.0)), Some((b, 600.0))];
    }
    [
        std::fs::read("/System/Library/Fonts/Supplemental/Arial.ttf").ok().map(|b| (b, 0.0)),
        std::fs::read("/System/Library/Fonts/Supplemental/Arial Bold.ttf").ok().map(|b| (b, 0.0)),
    ]
}
pub fn load_fonts(db: &mut cosmic_text::fontdb::Database) {
    db.set_sans_serif_family("Helvetica Neue");
    db.set_serif_family("Georgia");
    db.set_monospace_family("Menlo");
}
/// Nama huruf Windows di proyek lama dipetakan ke padanan macOS saat digambar.
pub fn font(name: &str) -> &str {
    match name {
        "Segoe UI" | "Calibri" | "Tahoma" | "Bahnschrift" => "Helvetica Neue",
        "Cambria" => "Georgia",
        "Consolas" => "Menlo",
        "Segoe UI Emoji" => "Apple Color Emoji",
        n => n,
    }
}

// ---------- File pilihan pengguna ----------

pub fn pick(title: &str, label: &str, ext: &[&str], many: bool) -> Option<Vec<PathBuf>> {
    let mut d = rfd::FileDialog::new().set_title(title);
    if !ext.is_empty() && !ext.contains(&"*") {
        d = d.add_filter(label, ext);
    }
    Some(if many { d.pick_files() } else { d.pick_file().map(|f| vec![f]) }.unwrap_or_default())
}
pub fn save_as(name: &str, label: &str, ext: &str, dir: Option<&Path>) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().add_filter(label, &[ext]).set_file_name(name);
    if let Some(p) = dir {
        d = d.set_directory(p);
    }
    d.save_file()
}
/// Di macOS file sudah berada di tempat pilihan pengguna.
pub fn publish(p: &Path) -> Result<String> {
    Ok(p.display().to_string())
}
/// Tunjukkan hasilnya di Finder.
pub fn reveal(p: &str) {
    let _ = Command::new("open").args(["-R", p]).spawn();
}
/// Buka alamat di browser pengguna.
pub fn browse(url: &str) -> Result<()> {
    let st = Command::new("open").arg(url).status().context("Browser tidak bisa dibuka")?;
    if st.success() { Ok(()) } else { bail!("Browser tidak bisa dibuka") }
}
pub fn news() -> Vec<News> {
    vec![]
}
pub fn microphone() -> bool {
    true
}
/// Tandai pekerjaan panjang; hanya berarti di HP.
pub fn busy(_: bool) {}

// ---------- Rahasia: Keychain macOS ----------

fn encode_hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(4 + b.len() * 2);
    s.push_str("hex:");
    for v in b {
        s.push_str(&format!("{v:02x}"));
    }
    s
}
fn decode_hex(s: &str) -> Option<String> {
    let h = s.strip_prefix("hex:")?;
    if !h.is_ascii() || h.len() % 2 != 0 {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}
fn quote_security_arg(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    let mut encoded = encode_hex(secret.trim().as_bytes());
    let mut child = Command::new("/usr/bin/security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("Keychain macOS tidak bisa dibuka")?;
    let line = format!(
        "add-generic-password -U -s {} -a {} -w {}\n",
        quote_security_arg(KEYCHAIN_SERVICE),
        quote_security_arg(name),
        quote_security_arg(&encoded),
    );
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(line.as_bytes());
    }
    // Bersihkan salinan sementara di memori.
    unsafe { encoded.as_bytes_mut().fill(0) };
    let out = child.wait_with_output().context("API key tidak bisa disimpan di Keychain macOS")?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() || !err.trim().is_empty() {
        bail!("API key tidak bisa disimpan di Keychain macOS: {}", err.trim());
    }
    Ok(())
}
pub fn secret_load(name: &str) -> Option<String> {
    let out = Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a", name, "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8(out.stdout).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val = decode_hex(trimmed).unwrap_or_else(|| trimmed.to_string());
    (!val.is_empty()).then_some(val)
}
pub fn secret_delete(name: &str) -> Result<()> {
    let out = Command::new("/usr/bin/security")
        .args(["delete-generic-password", "-s", KEYCHAIN_SERVICE, "-a", name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .context("API key tidak bisa dihapus dari Keychain macOS")?;
    // 44 = errSecItemNotFound: dianggap sudah terhapus.
    if out.status.success() || out.status.code() == Some(44) {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    bail!("API key tidak bisa dihapus: {}", err.trim())
}

// ---------- Suara ----------

pub fn voices() -> Vec<VoiceInfo> {
    let Ok(out) = Command::new("/usr/bin/say").args(["-v", "?"]).stdin(Stdio::null()).stderr(Stdio::null()).output() else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let head = line.split('#').next()?.trim();
            let idx = head.rfind(char::is_whitespace)?;
            let name = head[..idx].trim();
            let lang = head[idx..].trim().replace('_', "-");
            if name.is_empty() || lang.is_empty() {
                return None;
            }
            Some(VoiceInfo { id: name.to_string(), name: name.to_string(), language: lang })
        })
        .collect()
}
/// Ucapkan `text` ke file WAV `out` memakai perintah `say` bawaan macOS.
pub fn speak(out: &Path, text: &str, voice: &str, rate: f32) -> Result<()> {
    let tmp = out.with_extension("tmp.wav");
    let wpm = (rate.clamp(0.5, 3.0) * 180.0).round() as u32;
    let mut c = Command::new("/usr/bin/say");
    if !voice.is_empty() {
        c.args(["-v", voice]);
    }
    c.args(["-r", &wpm.to_string(), "--file-format=WAVE", "--data-format=LEI16@22050", "-o"]).arg(&tmp).args(["-f", "-"]);
    c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = c.spawn().context("Suara macOS tidak bisa dijalankan")?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let res = child.wait_with_output().context("Suara macOS gagal dijalankan")?;
    if !res.status.success() {
        let _ = std::fs::remove_file(&tmp);
        bail!("Suara macOS gagal: {}", String::from_utf8_lossy(&res.stderr).trim());
    }
    if tmp.metadata().map_or(0, |m| m.len()) <= 4096 {
        let _ = std::fs::remove_file(&tmp);
        bail!("Suara ini tidak menghasilkan ucapan. Coba suara lain.");
    }
    std::fs::rename(&tmp, out)?;
    Ok(())
}

// ---------- Pembaruan ----------

/// Buka file DMG/installer pembaruan di Finder.
pub fn install(p: &Path) -> Result<bool> {
    Command::new("open").arg(p).spawn().context("File pembaruan tidak bisa dibuka")?;
    Ok(false)
}
pub fn install_on_exit(_: &Path) -> Result<()> {
    Ok(())
}
