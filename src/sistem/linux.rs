//! Bagian khusus Linux (port pribadi untuk Zorin/Ubuntu).
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::fs::{FileExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub const NAMA: &str = "Linux";
pub const PERANGKAT: &str = "komputer";
pub const IZIN_MIK: &str = "Periksa izin mikrofon di Setelan Linux.";

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    f.read_at(b, at)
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
pub fn home() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}
pub fn adopt(_: &Child) {}
pub fn pipe() -> Result<(File, File)> {
    use std::os::fd::AsRawFd;
    let (r, w) = std::io::pipe()?;
    unsafe { libc::fcntl(w.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20) };
    Ok((File::from(OwnedFd::from(r)), File::from(OwnedFd::from(w))))
}
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let p = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(p.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback)
    })
}
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("cancut")
}
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("cancut")
}
pub fn video_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Videos")
}

pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    let candidates = [
        ["/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"],
        ["/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"],
    ];
    candidates.map(|paths| paths.iter().find_map(|p| std::fs::read(p).ok()).map(|b| (b, 0.0)))
}
pub fn load_fonts(db: &mut cosmic_text::fontdb::Database) {
    db.load_system_fonts();
}
pub fn font(name: &str) -> &str {
    match name {
        "Segoe UI" | "Arial" | "Calibri" | "Verdana" | "Tahoma" | "Bahnschrift" => "Noto Sans",
        "Georgia" | "Times New Roman" | "Cambria" => "Noto Serif",
        "Consolas" | "Courier New" => "DejaVu Sans Mono",
        "Segoe UI Emoji" => "Noto Color Emoji",
        n => n,
    }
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
    let dir = path.parent().unwrap_or(path);
    let _ = Command::new("xdg-open").arg(dir).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
pub fn browse(url: &str) -> Result<()> {
    Command::new("xdg-open").arg(url).stdout(Stdio::null()).stderr(Stdio::null()).spawn().context("Browser tidak bisa dibuka")?;
    Ok(())
}
pub fn news() -> Vec<News> {
    vec![]
}
pub fn microphone() -> bool {
    true
}
pub fn busy(_: bool) {}

// Rahasia: GNOME Keyring lewat secret-tool bila ada; bila tidak, file 0600 di folder data.
fn secret_file(name: &str) -> PathBuf {
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect();
    data_dir().join("secrets").join(safe)
}
fn secret_tool(args: &[&str], input: Option<&str>) -> Option<std::process::Output> {
    let mut c = Command::new("secret-tool");
    c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = c.spawn().ok()?;
    if let Some(s) = input {
        let _ = child.stdin.take()?.write_all(s.as_bytes());
    }
    child.wait_with_output().ok()
}
pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    let secret = secret.trim();
    if let Some(o) = secret_tool(&["store", "--label=CanCut", "application", "cancut", "name", name], Some(secret)) {
        if o.status.success() {
            return Ok(());
        }
    }
    let p = secret_file(name);
    std::fs::create_dir_all(p.parent().unwrap())?;
    std::fs::write(&p, secret)?;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}
pub fn secret_load(name: &str) -> Option<String> {
    if let Some(o) = secret_tool(&["lookup", "application", "cancut", "name", name], None) {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    std::fs::read_to_string(secret_file(name)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
pub fn secret_delete(name: &str) -> Result<()> {
    let _ = secret_tool(&["clear", "application", "cancut", "name", name], None);
    match std::fs::remove_file(secret_file(name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub fn voices() -> Vec<VoiceInfo> {
    // espeak-ng opsional; tanpa itu fitur suara pembaca kosong seperti platform tanpa suara.
    let Ok(o) = Command::new("espeak-ng").args(["--voices"]).output() else { return vec![] };
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let _pty = it.next()?;
            let lang = it.next()?;
            let _age = it.next()?;
            let name = it.next()?;
            Some(VoiceInfo { id: lang.into(), name: name.into(), language: lang.into() })
        })
        .collect()
}
pub fn speak(out: &Path, text: &str, voice: &str, rate: f32) -> Result<()> {
    let wpm = (175.0 * rate.clamp(0.5, 3.0)) as u32;
    let st = Command::new("espeak-ng")
        .args(["-v", voice, "-s", &wpm.to_string(), "-w"])
        .arg(out)
        .arg(text)
        .status()
        .context("espeak-ng tidak ditemukan. Pasang paket espeak-ng untuk suara pembaca.")?;
    if !st.success() || out.metadata().map_or(0, |m| m.len()) < 1000 {
        bail!("Suara ini tidak menghasilkan ucapan. Coba suara lain.");
    }
    Ok(())
}

pub fn install(_: &Path) -> Result<bool> {
    bail!("Pembaruan otomatis belum tersedia di port Linux ini. Pasang paket .deb CanCut yang lebih baru secara manual.")
}
pub fn install_on_exit(_: &Path) -> Result<()> {
    Ok(())
}
