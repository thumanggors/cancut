//! Bagian khusus Windows.
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use std::fs::File;
use std::os::windows::fs::FileExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::OnceLock;
use windows::Win32::Foundation::{ERROR_NOT_FOUND, HANDLE};
use windows::Win32::Security::Credentials::*;
use windows::core::{HSTRING, PWSTR};

pub const NAMA: &str = "Windows";
pub const PERANGKAT: &str = "komputer";
pub const IZIN_MIK: &str = "Periksa izin mikrofon di Setelan Windows.";
pub const BRANKAS: &str = "Windows Credential Manager";
pub const PETUNJUK_SUARA: &str = "Suara Indonesia belum ada di Windows ini. Tambahkan lewat Setelan Windows, Waktu & bahasa, Ucapan, lalu buka ulang CanCut.";
/// Nama tombol pintasan utama di label.
pub const CTRL: &str = "Ctrl";
/// Versi baru bisa dipasang sendiri, termasuk saat CanCut ditutup.
pub const PASANG_SENDIRI: bool = true;
/// FFmpeg di sini bisa 9.1 ke atas: menolak `-thread_queue_size`, dan penyandi AAC bawaannya bisa
/// berputar tanpa henti.
pub const FFMPEG_BARU: bool = false;

// ---------- Proses dan file ----------

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL: u32 = 0x0000_4000;

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    f.seek_read(b, at)
}
/// Tanpa jendela konsol.
pub fn quiet(c: &mut Command) {
    c.creation_flags(CREATE_NO_WINDOW);
}
pub fn background(c: &mut Command) {
    c.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL);
}
pub fn program_file(name: &str) -> String {
    format!("{name}.exe")
}
pub fn program_dirs() -> Vec<PathBuf> {
    vec![]
}
pub fn cli_names(name: &str) -> Vec<String> {
    vec![format!("{name}.exe"), format!("{name}.cmd")]
}
/// Folder tempat program berada.
pub fn home() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}

/// Proses anak ikut berhenti kalau CanCut mati mendadak.
pub fn adopt(child: &Child) {
    use windows::Win32::System::JobObjects::*;
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let Ok(h) = CreateJobObjectW(None, None) else { return 0 };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = SetInformationJobObject(h, JobObjectExtendedLimitInformation, &info as *const _ as *const _, size_of_val(&info) as u32);
        h.0 as usize
    });
    if job != 0 {
        unsafe {
            let _ = AssignProcessToJobObject(HANDLE(job as *mut _), HANDLE(child.as_raw_handle()));
        }
    }
}

/// Pipa sinkron dengan penyangga besar. Pipa bawaan std bersifat asinkron dan
/// terbukti bisa menghentikan program saat beban tinggi.
pub fn pipe() -> Result<(File, File)> {
    use windows::Win32::System::Pipes::CreatePipe;
    let (mut r, mut w) = (HANDLE::default(), HANDLE::default());
    unsafe {
        CreatePipe(&mut r, &mut w, None, 4 << 20)?;
        Ok((File::from_raw_handle(r.0), File::from_raw_handle(w.0)))
    }
}
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut n = 0u64;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut n), None, None).ok()? };
    Some(n)
}

// ---------- Folder ----------

pub fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("CanCut")
}
pub fn cache_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("CanCut").join("cache")
}
pub fn video_dir() -> PathBuf {
    PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Videos")
}

// ---------- Huruf ----------

/// Huruf antarmuka: biasa dan tebal. Dibaca langsung dari sistem, tidak ikut dibagikan.
pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    ["segoeui.ttf", "seguisb.ttf"].map(|f| std::fs::read(format!("{win}\\Fonts\\{f}")).ok().map(|b| (b, 0.0)))
}
pub fn load_fonts(_: &mut cosmic_text::fontdb::Database) {}
pub fn font(name: &str) -> &str {
    name
}

// ---------- File pilihan pengguna ----------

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
/// Di Windows file sudah berada di tempat pilihan pengguna.
pub fn publish(p: &Path) -> Result<String> {
    Ok(p.display().to_string())
}
/// Tunjukkan hasilnya di Explorer.
pub fn reveal(p: &str) {
    let _ = Command::new("explorer").raw_arg(format!("/select,\"{p}\"")).spawn();
}
/// Buka alamat di browser pengguna.
pub fn browse(url: &str) -> Result<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let r = unsafe { ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    // Sesuai aturan Windows: di atas 32 berarti berhasil.
    if r.0 as usize > 32 { Ok(()) } else { bail!("Browser tidak bisa dibuka") }
}
pub fn news() -> Vec<News> {
    vec![]
}
pub fn microphone() -> bool {
    true
}
/// Tandai pekerjaan panjang; hanya berarti di HP.
pub fn busy(_: bool) {}

// ---------- Rahasia: Windows Credential Manager ----------

fn target(name: &str) -> HSTRING {
    HSTRING::from(format!("CanCut/{name}"))
}
pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    let mut t: Vec<u16> = target(name).iter().copied().chain([0]).collect();
    let mut user: Vec<u16> = "CanCut".encode_utf16().chain([0]).collect();
    let mut blob = secret.trim().as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(t.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    let r = unsafe { CredWriteW(&c, 0) };
    blob.fill(0);
    r.context("API key tidak bisa disimpan di Windows Credential Manager")
}
pub fn secret_load(name: &str) -> Option<String> {
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(&target(name), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        let s = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
        let r = String::from_utf8(s.to_vec()).ok();
        CredFree(p as *const _);
        r.filter(|s| !s.is_empty())
    }
}
pub fn secret_delete(name: &str) -> Result<()> {
    match unsafe { CredDeleteW(&target(name), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(()),
        r => r.context("API key tidak bisa dihapus"),
    }
}

// ---------- Suara ----------

pub fn voices() -> Vec<VoiceInfo> {
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    (|| -> windows::core::Result<Vec<VoiceInfo>> {
        let v = SpeechSynthesizer::AllVoices()?;
        (0..v.Size()?)
            .map(|i| {
                let x = v.GetAt(i)?;
                Ok(VoiceInfo { id: x.Id()?.to_string(), name: x.DisplayName()?.to_string(), language: x.Language()?.to_string() })
            })
            .collect()
    })()
    .unwrap_or_default()
}
/// Ucapkan `text` ke file WAV `out`.
pub fn speak(out: &Path, text: &str, voice: &str, rate: f32) -> Result<()> {
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    use windows::Storage::Streams::DataReader;
    let bytes = (|| -> windows::core::Result<Vec<u8>> {
        let s = SpeechSynthesizer::new()?;
        let all = SpeechSynthesizer::AllVoices()?;
        for i in 0..all.Size()? {
            let v = all.GetAt(i)?;
            if v.Id()?.to_string() == voice {
                s.SetVoice(&v)?;
            }
        }
        s.Options()?.SetSpeakingRate(rate.clamp(0.5, 3.0) as f64)?;
        let st = s.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.join()?;
        let n = st.Size()? as u32;
        let r = DataReader::CreateDataReader(&st.GetInputStreamAt(0)?)?;
        r.LoadAsync(n)?.join()?;
        let mut b = vec![0u8; n as usize];
        r.ReadBytes(&mut b)?;
        Ok(b)
    })()
    .context("Suara Windows tidak bisa dipakai")?;
    if bytes.len() < 1000 {
        bail!("Suara ini tidak menghasilkan ucapan. Coba suara lain.");
    }
    crate::store::write_atomic(out, &bytes)
}

// ---------- Pembaruan ----------

/// Jalankan installer. Hasil `true` berarti CanCut harus menutup diri supaya filenya bisa diganti.
pub fn install(p: &Path) -> Result<bool> {
    run_installer(p, "/PERBARUI")
}
/// Pasang diam-diam sesudah CanCut ditutup, tanpa membukanya lagi. Hanya untuk CanCut yang terpasang.
pub fn install_on_exit(p: &Path) -> Result<()> {
    if home().is_some_and(|h| h.join("uninstall.exe").exists()) {
        run_installer(p, "/PERBARUI=tutup")?;
    }
    Ok(())
}
fn run_installer(p: &Path, how: &str) -> Result<bool> {
    let here = home().context("Lokasi program tidak diketahui")?;
    let installed = here.join("uninstall.exe").exists();
    let mut c = Command::new(p);
    if installed {
        // /D harus paling akhir dan tanpa tanda kutip.
        c.args(["/S", how]).raw_arg(format!("/D={}", here.display()));
    }
    c.current_dir(p.parent().unwrap_or(p)).spawn().context("Installer tidak bisa dijalankan")?;
    Ok(installed)
}
