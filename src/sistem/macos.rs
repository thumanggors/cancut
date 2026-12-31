//! Bagian khusus macOS.
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub const NAMA: &str = "macOS";
pub const PERANGKAT: &str = "komputer";
pub const IZIN_MIK: &str = "Periksa izin mikrofon di Pengaturan Sistem > Privasi & Keamanan > Mikrofon.";
pub const BRANKAS: &str = "Keychain macOS";
pub const PETUNJUK_SUARA: &str = "Suara Indonesia belum ada di Mac ini. Tambahkan lewat Pengaturan Sistem, Aksesibilitas, Konten Lisan (Spoken Content), Suara Sistem, lalu buka ulang CanCut.";
/// Nama tombol pintasan utama di label.
pub const CTRL: &str = "Cmd";
/// Versi baru dipasang pengguna sendiri dari .dmg.
pub const PASANG_SENDIRI: bool = false;
/// FFmpeg di sini bisa 9.1 ke atas: menolak `-thread_queue_size`, dan penyandi AAC bawaannya bisa
/// berputar tanpa henti.
pub const FFMPEG_BARU: bool = true;

// ---------- Proses dan file ----------

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(f, b, at)
}
/// Di macOS proses anak tidak membuka jendela apa pun.
pub fn quiet(_: &mut Command) {}
pub fn background(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    // setpriority aman dipanggil di antara fork dan exec.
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
/// Folder tempat program berada.
pub fn home() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}
/// Tempat Homebrew dan pemasang lain menaruh program. Aplikasi yang dibuka dari Finder
/// tidak mewarisi PATH dari Terminal, jadi folder ini dicari sendiri.
pub fn program_dirs() -> Vec<PathBuf> {
    // `ffmpeg-full` didahulukan: `ffmpeg` biasa dari Homebrew tidak memuat zscale untuk video HDR.
    let mut v: Vec<PathBuf> = ["/opt/homebrew/opt/ffmpeg-full/bin", "/usr/local/opt/ffmpeg-full/bin", "/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from).into();
    v.extend(std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin")));
    v
}
/// Nama file program baris perintah milik pengguna (Claude Code, Codex).
pub fn cli_names(name: &str) -> Vec<String> {
    vec![name.to_string()]
}
/// FFmpeg berhenti sendiri saat pipanya putus karena CanCut mati.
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

fn user() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()))
}
pub fn data_dir() -> PathBuf {
    user().join("Library/Application Support/CanCut")
}
pub fn cache_dir() -> PathBuf {
    user().join("Library/Caches/CanCut")
}
pub fn video_dir() -> PathBuf {
    user().join("Movies")
}

// ---------- Huruf ----------

/// Huruf antarmuka: San Francisco. Satu file memuat semua ketebalan.
pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    let f = std::fs::read("/System/Library/Fonts/SFNS.ttf").ok();
    [f.clone().map(|b| (b, 400.0)), f.map(|b| (b, 600.0))]
}
/// Huruf sistem sudah dibaca oleh cosmic-text.
pub fn load_fonts(_: &mut cosmic_text::fontdb::Database) {}
/// Nama huruf Windows di proyek diganti padanannya saat digambar; proyeknya tidak diubah.
pub fn font(name: &str) -> &str {
    match name {
        "Segoe UI" | "Calibri" => "Helvetica Neue",
        "Bahnschrift" => "Avenir Next Condensed",
        "Cambria" => "Georgia",
        "Consolas" => "Menlo",
        "Segoe UI Emoji" => "Apple Color Emoji",
        n => n,
    }
}

// ---------- File pilihan pengguna ----------

// Panel macOS menggabungkan semua saringan, jadi tidak ada pilihan "Semua file" terpisah.
pub fn pick(title: &str, label: &str, ext: &[&str], many: bool) -> Option<Vec<PathBuf>> {
    let d = rfd::FileDialog::new().set_title(title).add_filter(label, ext);
    Some(if many { d.pick_files() } else { d.pick_file().map(|f| vec![f]) }.unwrap_or_default())
}
pub fn save_as(name: &str, label: &str, ext: &str, dir: Option<&Path>) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().add_filter(label, &[ext]).set_file_name(name);
    if let Some(p) = dir {
        d = d.set_directory(p);
    }
    d.save_file()
}
/// File sudah berada di tempat pilihan pengguna.
pub fn publish(p: &Path) -> Result<String> {
    Ok(p.display().to_string())
}
/// Jalankan /usr/bin/open dan tunggu di utas lain supaya tidak tertinggal sebagai proses zombi.
fn open(args: &[&std::ffi::OsStr]) -> Result<()> {
    let mut c = Command::new("/usr/bin/open").args(args).stdin(Stdio::null()).spawn()?;
    std::thread::spawn(move || {
        let _ = c.wait();
    });
    Ok(())
}
/// Tunjukkan hasilnya di Finder.
pub fn reveal(p: &str) {
    let _ = open(&["-R".as_ref(), p.as_ref()]);
}
/// Buka alamat di browser pengguna.
pub fn browse(url: &str) -> Result<()> {
    // `open` juga bisa menjalankan file dan aplikasi, jadi hanya alamat web yang diterima.
    if !url.starts_with("https://") && !url.starts_with("http://") {
        bail!("Alamat tidak dikenal");
    }
    open(&[url.as_ref()]).context("Browser tidak bisa dibuka")
}
pub fn news() -> Vec<News> {
    vec![]
}
pub fn microphone() -> bool {
    true
}
/// Tandai pekerjaan panjang; hanya berarti di HP.
pub fn busy(_: bool) {}

// ---------- Rahasia: Keychain ----------

const LAYANAN: &str = "CanCut";
/// errSecItemNotFound.
const TIDAK_ADA: i32 = -25300;

pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    security_framework::passwords::set_generic_password(LAYANAN, name, secret.trim().as_bytes()).context("API key tidak bisa disimpan di Keychain")
}
pub fn secret_load(name: &str) -> Option<String> {
    let b = security_framework::passwords::get_generic_password(LAYANAN, name).ok()?;
    String::from_utf8(b).ok().filter(|s| !s.is_empty())
}
pub fn secret_delete(name: &str) -> Result<()> {
    match security_framework::passwords::delete_generic_password(LAYANAN, name) {
        Err(e) if e.code() == TIDAK_ADA => Ok(()),
        r => r.context("API key tidak bisa dihapus"),
    }
}

// ---------- Suara: perintah `say` bawaan macOS ----------

/// Satu baris `say -v ?`: "Damayanti   id_ID    # Halo!". Nama boleh berisi spasi.
fn voice_line(l: &str) -> Option<VoiceInfo> {
    let (left, _) = l.split_once('#')?;
    let (name, language) = left.trim_end().rsplit_once(char::is_whitespace)?;
    let name = name.trim();
    (!name.is_empty()).then(|| VoiceInfo { id: name.into(), name: name.into(), language: language.replace('_', "-") })
}
pub fn voices() -> Vec<VoiceInfo> {
    let Ok(o) = Command::new("/usr/bin/say").args(["-v", "?"]).output() else { return vec![] };
    String::from_utf8_lossy(&o.stdout).lines().filter_map(voice_line).collect()
}
/// Ucapkan `text` ke file WAV `out`.
pub fn speak(out: &Path, text: &str, voice: &str, rate: f32) -> Result<()> {
    // Ditulis ke file sementara supaya hasil gagal tidak dianggap sudah jadi.
    let tmp = out.with_extension("tmp.wav");
    let words = (180.0 * rate.clamp(0.5, 3.0)).round().to_string();
    let mut c = Command::new("/usr/bin/say");
    if !voice.is_empty() {
        c.args(["-v", voice]);
    }
    c.args(["-r", &words, "--file-format=WAVE", "--data-format=LEI16@22050", "-o"]).arg(&tmp);
    // Teks lewat stdin supaya kalimat berawalan "-" tidak dibaca sebagai pilihan.
    c.args(["-f", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = c.spawn().context("Suara macOS tidak bisa dipakai")?;
    let wrote = child.stdin.take().map(|mut i| i.write_all(text.as_bytes()));
    let st = child.wait().context("Suara macOS tidak bisa dipakai")?;
    if !st.success() || !matches!(wrote, Some(Ok(()))) || !has_sound(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        bail!("Suara ini tidak menghasilkan ucapan. Coba suara lain.");
    }
    std::fs::rename(&tmp, out).context("Suara tidak bisa disimpan")
}
/// `say` menambah ruang kosong di kepala WAV, jadi yang diperiksa panjang bagian datanya.
fn has_sound(p: &Path) -> bool {
    let Ok(b) = std::fs::read(p) else { return false };
    let mut at = 12;
    while let Some(h) = b.get(at..at + 8) {
        let n = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as usize;
        if &h[..4] == b"data" {
            return n > 1000;
        }
        at += 8 + n + n % 2;
    }
    false
}

// ---------- Pembaruan ----------

/// Buka file .dmg; pengguna menyeret CanCut ke Applications. CanCut tidak menutup diri.
pub fn install(p: &Path) -> Result<bool> {
    open(&[p.as_os_str()]).context("Installer tidak bisa dibuka")?;
    Ok(false)
}
/// Di macOS tidak ada pemasangan diam-diam.
pub fn install_on_exit(_: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baris_suara() {
        let v = voice_line("Damayanti           id_ID    # Halo! Nama saya Damayanti.").unwrap();
        assert_eq!((v.name.as_str(), v.language.as_str()), ("Damayanti", "id-ID"));
        let v = voice_line("Eddy (English (US)) en_US    # Hello!").unwrap();
        assert_eq!((v.name.as_str(), v.language.as_str()), ("Eddy (English (US))", "en-US"));
        assert!(voice_line("").is_none());
    }
}
