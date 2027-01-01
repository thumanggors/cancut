//! Bagian khusus Linux / Unix desktop (non-Android).
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

pub const NAMA: &str = "Linux";
pub const PERANGKAT: &str = "komputer";
pub const IZIN_MIK: &str = "Periksa izin mikrofon di pengaturan sistem.";

/// Di Linux GPU dibaca dari Vulkan/OpenGL lewat `compositor`.
pub fn kartu_grafis() -> Vec<(u32, String)> {
    vec![]
}

// ---------- Proses dan file ----------

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    FileExt::read_at(f, b, at)
}
pub fn quiet(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    let ppid = unsafe { libc::getpid() };
    unsafe {
        c.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            if libc::getppid() != ppid {
                libc::_exit(1);
            }
            Ok(())
        });
    }
}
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
pub fn home() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}
pub fn adopt(_child: &Child) {}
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
pub fn perangkat() -> String {
    "Linux".into()
}

// ---------- Folder ----------

pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("XDG_DATA_HOME")
        && !d.is_empty()
    {
        return PathBuf::from(d).join("cancut");
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".local/share/cancut")
}
pub fn cache_dir() -> PathBuf {
    if let Ok(d) = std::env::var("XDG_CACHE_HOME")
        && !d.is_empty()
    {
        return PathBuf::from(d).join("cancut");
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".cache/cancut")
}
pub fn video_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Videos")
}

// ---------- Huruf ----------

pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    let regular = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
    ]
    .into_iter()
    .find_map(|p| std::fs::read(p).ok())
    .map(|b| (b, 0.0));
    let bold = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/google-noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf",
    ]
    .into_iter()
    .find_map(|p| std::fs::read(p).ok())
    .map(|b| (b, 0.0));
    [regular, bold]
}
pub fn load_fonts(_: &mut cosmic_text::fontdb::Database) {}
pub fn font(name: &str) -> &str {
    match name {
        "Segoe UI" | "Arial" | "Arial Black" | "Impact" | "Calibri" | "Verdana" | "Tahoma" | "Bahnschrift" => "DejaVu Sans",
        "Georgia" | "Times New Roman" | "Cambria" => "DejaVu Serif",
        "Consolas" | "Courier New" => "DejaVu Sans Mono",
        n => n,
    }
}

// ---------- File pilihan pengguna ----------

pub fn pick(_title: &str, _label: &str, _ext: &[&str], _many: bool) -> Option<Vec<PathBuf>> {
    Some(vec![])
}
pub fn save_as(_name: &str, _label: &str, _ext: &str, _dir: Option<&Path>) -> Option<PathBuf> {
    None
}
pub fn publish(p: &Path) -> Result<String> {
    Ok(p.display().to_string())
}
pub fn reveal(p: &str) {
    let path = Path::new(p);
    let dir = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
    let _ = Command::new("xdg-open").arg(dir).spawn();
}
pub fn browse(url: &str) -> Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        bail!("Alamat tidak valid");
    }
    Command::new("xdg-open").arg(url).spawn().context("Browser tidak bisa dibuka")?;
    Ok(())
}
pub fn news() -> Vec<News> {
    vec![]
}
pub fn papan_klip(ctx: &eframe::egui::Context) -> Result<Option<String>> {
    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::RequestPaste);
    Ok(None)
}
pub fn microphone() -> bool {
    true
}
pub fn busy(_: bool) {}

// ---------- Rahasia ----------

fn secret_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        bail!("Nama kunci tidak valid");
    }
    Ok(data_dir().join("rahasia").join(format!("{name}.key")))
}
pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let p = secret_path(name)?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700))?;
    }
    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("secret");
    let tmp = p.with_file_name(format!(".{fname}.{}.tmp", crate::store::new_id()));
    let res = (|| -> Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        f.write_all(secret.trim().as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &p)?;
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}
pub fn secret_load(name: &str) -> Option<String> {
    let p = secret_path(name).ok()?;
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
pub fn secret_delete(name: &str) -> Result<()> {
    let p = secret_path(name)?;
    match std::fs::remove_file(p) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

// ---------- Suara ----------

pub fn voices() -> Vec<VoiceInfo> {
    vec![]
}
pub fn speak(_out: &Path, _text: &str, _voice: &str, _rate: f32) -> Result<()> {
    bail!("TTS bawaan belum tersedia di Linux")
}

// ---------- Pembaruan ----------

pub fn install(_p: &Path) -> Result<bool> {
    bail!("Pembaruan otomatis belum tersedia di Linux")
}
pub fn install_on_exit(_p: &Path) -> Result<()> {
    Ok(())
}
