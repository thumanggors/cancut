//! Bagian khusus Linux (port tidak resmi untuk VM).
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::io::FromRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub const NAMA: &str = "Linux";
pub const PERANGKAT: &str = "komputer";
pub const IZIN_MIK: &str = "Periksa izin mikrofon di pengaturan Linux.";

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    f.read_at(b, at)
}
pub fn quiet(_: &mut Command) {}
pub fn background(_: &mut Command) {}
pub fn program_file(name: &str) -> String {
    name.to_string()
}
pub fn home() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}
pub fn adopt(_: &Child) {}
pub fn pipe() -> Result<(File, File)> {
    let mut fds = [0; 2];
    let r = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) };
    if r != 0 {
        return Err(std::io::Error::last_os_error()).context("Pipa tidak bisa dibuat");
    }
    // Perbesar penyangga pipa bila diizinkan kernel.
    unsafe {
        libc::fcntl(fds[1], libc::F_SETPIPE_SZ, 1 << 20);
        Ok((File::from_raw_fd(fds[0]), File::from_raw_fd(fds[1])))
    }
}
pub fn free_bytes(dir: &Path) -> Option<u64> {
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    Some(st.f_bavail as u64 * st.f_frsize as u64)
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    if let Some(v) = std::env::var_os(var).filter(|v| !v.is_empty()) {
        return PathBuf::from(v);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join(fallback)
}
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("CanCut")
}
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("CanCut")
}
pub fn video_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Videos")
}

pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    let regular = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    let bold = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ];
    [regular, bold].map(|paths| {
        paths.iter().find_map(|p| std::fs::read(p).ok()).map(|b| (b, 0.0))
    })
}
pub fn load_fonts(db: &mut cosmic_text::fontdb::Database) {
    db.load_system_fonts();
}
pub fn font(name: &str) -> &str {
    name
}

pub fn pick(title: &str, label: &str, ext: &[&str], many: bool) -> Option<Vec<PathBuf>> {
    let d = rfd::FileDialog::new().set_title(title).add_filter(label, ext).add_filter("Semua file", &["*"]);
    Some(if many { d.pick_files() } else { d.pick_file().map(|f| vec![f]) }.unwrap_or_default())
}
pub fn save_as(name: &str, label: &str, ext: &str, dir: Option<&Path>) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().add_filter(label, &[ext]).set_file_name(name);
    if let Some(p) = dir {
        d = d.set_directory(p);
    }
    d.save_file()
}
pub fn publish(p: &Path) -> Result<String> {
    Ok(p.display().to_string())
}
pub fn reveal(p: &str) {
    let path = Path::new(p);
    let target = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
    let _ = Command::new("xdg-open").arg(target).spawn();
}
pub fn browse(url: &str) -> Result<()> {
    Command::new("xdg-open").arg(url).spawn().context("Browser tidak bisa dibuka")?;
    Ok(())
}
pub fn news() -> Vec<News> {
    vec![]
}
pub fn microphone() -> bool {
    true
}
pub fn busy(_: bool) {}

fn secret_path(name: &str) -> PathBuf {
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    data_dir().join("secrets").join(safe)
}
pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    let path = secret_path(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
        let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
    }
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&path)?;
    use std::io::Write;
    f.write_all(secret.trim().as_bytes())?;
    Ok(())
}
pub fn secret_load(name: &str) -> Option<String> {
    std::fs::read_to_string(secret_path(name)).ok().filter(|s| !s.trim().is_empty())
}
pub fn secret_delete(name: &str) -> Result<()> {
    match std::fs::remove_file(secret_path(name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).context("API key tidak bisa dihapus"),
    }
}

pub fn voices() -> Vec<VoiceInfo> {
    vec![]
}
pub fn speak(_out: &Path, _text: &str, _voice: &str, _rate: f32) -> Result<()> {
    bail!("Suara pembaca Linux belum tersedia di port ini.")
}

pub fn install(_p: &Path) -> Result<bool> {
    bail!("Pembaruan otomatis belum tersedia di port Linux ini.")
}
pub fn install_on_exit(_p: &Path) -> Result<()> {
    Ok(())
}
