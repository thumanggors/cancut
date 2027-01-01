//! Bagian khusus Android. Urusan yang hanya bisa dilakukan Java (pilih file, galeri, papan ketik,
//! pasang pembaruan) dikirim ke `Utama.java` lewat satu pintu: `minta(perintah, a, b)`.
use super::{News, VoiceInfo};
use anyhow::{Context, Result, bail};
use eframe::egui;
use jni::objects::{JByteArray, JClass, JString};
use jni::refs::Global;
use jni::{Env, JavaVM, jni_sig, jni_str, native_method};
use std::fs::File;
use std::io::Read;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use winit::platform::android::activity::AndroidApp;

pub const NAMA: &str = "Android";
pub const PERANGKAT: &str = "HP";
pub const IZIN_MIK: &str = "Periksa izin mikrofon CanCut di Setelan HP.";

// ---------- Jembatan ke Java ----------

static KELAS: OnceLock<Global<JClass<'static>>> = OnceLock::new();
static KABAR: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
static LAYAR: Mutex<Option<egui::Context>> = Mutex::new(None);

const _: jni::NativeMethod = native_method! {
    java_type = "id.cancut.app.Utama",
    static extern fn kabar(jenis: JString, isi: JString),
    fn = kabar,
};
fn kabar<'l>(_: &mut Env<'l>, _: JClass<'l>, jenis: JString<'l>, isi: JString<'l>) -> Result<(), jni::errors::Error> {
    KABAR.lock().unwrap().push((jenis.to_string(), isi.to_string()));
    if let Some(c) = &*LAYAR.lock().unwrap() {
        c.request_repaint();
    }
    Ok(())
}
/// Jawaban yang diawali "!" adalah pesan kesalahan dari Java.
fn minta(perintah: &str, a: &str, b: &str) -> Result<String> {
    let vm = JavaVM::singleton().context("Android belum siap")?;
    let kelas = KELAS.get().context("Android belum siap")?;
    let r: Result<String, jni::errors::Error> = vm.attach_current_thread(|env| {
        let (p, a, b) = (JString::from_str(env, perintah)?, JString::from_str(env, a)?, JString::from_str(env, b)?);
        let r = env.call_static_method(kelas, jni_str!("minta"), jni_sig!((JString, JString, JString) -> JString), &[(&p).into(), (&a).into(), (&b).into()])?.l()?;
        Ok(env.cast_local::<JString>(r)?.to_string())
    });
    let r = r.with_context(|| format!("Android menolak permintaan ({perintah})"))?;
    match r.strip_prefix('!') {
        Some(e) => bail!("{e}"),
        None => Ok(r),
    }
}

/// Pesan tentang crash sebelumnya sedang ditampilkan, jadi grafis tidak dimulai di proses ini.
static TUNDA: AtomicBool = AtomicBool::new(false);
const _: jni::NativeMethod = native_method! {
    java_type = "id.cancut.app.Utama",
    static extern fn awal(folder: JString, perangkat: JString, henti: JString, jejak: jbyte[]) -> JString,
    fn = awal,
};
/// Dipanggil Java sebelum jendela dibuat. Jawabannya pesan untuk pengguna; kosong = lanjut membuka CanCut.
fn awal<'l>(env: &mut Env<'l>, _: JClass<'l>, folder: JString<'l>, perangkat: JString<'l>, henti: JString<'l>, jejak: JByteArray<'l>) -> Result<JString<'l>, jni::errors::Error> {
    let b = env.convert_byte_array(&jejak)?;
    let t = periksa(Path::new(&folder.to_string()), &perangkat.to_string(), &henti.to_string(), &b);
    TUNDA.store(!t.is_empty(), Ordering::Relaxed);
    JString::from_str(env, t)
}
/// Keluarga driver grafis HP ini (mis. "powervr"), dibaca tanpa membuka drivernya.
fn driver() -> String {
    let mut b = [0u8; libc::PROP_VALUE_MAX as usize];
    let n = unsafe { libc::__system_property_get(c"ro.hardware.egl".as_ptr(), b.as_mut_ptr().cast()) };
    if n > 0 { String::from_utf8_lossy(&b[..n as usize]).into() } else { "tidak diketahui".into() }
}
fn periksa(folder: &Path, perangkat: &str, henti: &str, jejak: &[u8]) -> String {
    use crate::{catatan, grafis, jejak::ringkas};
    std::panic::set_hook(Box::new(|i| log(&format!("panik: {i}"))));
    catatan::pasang(folder);
    catatan::perangkat(&format!("{perangkat}, driver grafis {}", driver()));
    let Some(l) = grafis::buka(folder, env!("CARGO_PKG_VERSION"), grafis::Henti::baca(henti)) else { return String::new() };
    if let Some(t) = ringkas(jejak) {
        catatan::catat(&format!("tempat crash: {t}"));
    }
    if let Some(f) = &l.fitur {
        return grafis::pesan_fitur(f);
    }
    match (l.saat_dibuka, l.kini) {
        (true, Some(j)) => format!("CanCut tertutup saat dibuka. Kali berikutnya CanCut memakai {}.", j.label()),
        (true, None) => "CanCut dihentikan saat dibuka, mungkin karena memori HP hampir habis. Tutup aplikasi lain, lalu buka lagi.".into(),
        _ => "CanCut tertutup mendadak saat dipakai. Proyek Anda disimpan otomatis.".into(),
    }
}

/// Di Android GPU dibaca dari Vulkan, lihat `compositor`.
pub fn kartu_grafis() -> Vec<(u32, String)> {
    vec![]
}

/// Dipanggil sekali sebelum editor dibuka.
pub fn start(app: &AndroidApp) -> Result<()> {
    // Menulis ke FFmpeg yang sudah berhenti harus menjadi galat biasa, bukan mematikan aplikasi.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> Result<(), jni::errors::Error> {
        let k = env.load_class(jni_str!("id.cancut.app.Utama"))?;
        let _ = KELAS.set(env.new_global_ref(k)?);
        Ok(())
    })?;
    // Model pemisah latar dan wajah dibuka dari dalam APK sekali saja.
    let app = app.clone();
    std::thread::spawn(move || {
        let r = (|| -> Result<()> {
            let dir = data_dir().join("models");
            std::fs::create_dir_all(&dir)?;
            for n in [c"yunet.onnx", c"wajah.onnx", c"modnet.onnx"] {
                let name = n.to_string_lossy();
                let mut a = app.asset_manager().open(n).with_context(|| format!("{name} tidak ada di APK"))?;
                let out = dir.join(&*name);
                if out.metadata().is_ok_and(|m| m.len() == a.length() as u64) {
                    continue;
                }
                let mut b = vec![];
                a.read_to_end(&mut b)?;
                crate::store::write_atomic(&out, &b)?;
            }
            Ok(())
        })();
        if let Err(e) = r {
            KABAR.lock().unwrap().push(("gagal".into(), format!("{e:#}")));
        }
    });
    Ok(())
}
pub fn attach(ctx: &egui::Context) {
    *LAYAR.lock().unwrap() = Some(ctx.clone());
}

fn paths() -> &'static [PathBuf; 2] {
    static P: OnceLock<[PathBuf; 2]> = OnceLock::new();
    P.get_or_init(|| {
        // Tes mesin dijalankan dari adb tanpa aplikasinya.
        if let (Ok(d), Ok(f)) = (std::env::var("CANCUT_DATA"), std::env::var("CANCUT_FFMPEG")) {
            return [d.into(), f.into()];
        }
        let s = minta("tempat", "", "").unwrap_or_default();
        let mut i = s.lines().map(PathBuf::from);
        [i.next().unwrap_or_default(), i.next().unwrap_or_default()]
    })
}

// ---------- Proses dan file ----------

pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(f, b, at)
}
pub fn quiet(c: &mut Command) {
    // Pustaka FFmpeg berada di folder yang sama dengan programnya.
    c.env("LD_LIBRARY_PATH", &paths()[1]).env("TMPDIR", cache_dir());
}
pub fn background(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    quiet(c);
    unsafe {
        c.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 5);
            Ok(())
        });
    }
}
/// Android hanya mau menjalankan program yang bernama seperti pustaka.
pub fn program_file(name: &str) -> String {
    format!("lib{}.so", name.replace('-', "_"))
}
pub fn home() -> Option<PathBuf> {
    Some(paths()[1].clone())
}
/// Android sendiri menghentikan semua proses aplikasi yang ditutup.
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

// ---------- Folder ----------

pub fn data_dir() -> PathBuf {
    paths()[0].clone()
}
pub fn cache_dir() -> PathBuf {
    data_dir().join("cache")
}
/// Hasil disusun di sini, lalu dipindah ke galeri.
pub fn video_dir() -> PathBuf {
    data_dir().join("keluaran")
}

// ---------- Huruf ----------

pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] {
    // Roboto di Android baru memuat semua ketebalan dalam satu file.
    let r = std::fs::read("/system/fonts/Roboto-Regular.ttf").ok();
    let m = std::fs::read("/system/fonts/Roboto-Medium.ttf").ok();
    [r.clone().map(|b| (b, 400.0)), r.or(m).map(|b| (b, 600.0))]
}
pub fn load_fonts(db: &mut cosmic_text::fontdb::Database) {
    db.load_fonts_dir("/system/fonts");
    // Emoji bawaan Android 13 ke atas memakai COLRv1 yang belum bisa digambar, jadi CanCut membawa sendiri.
    static EMOJI: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/android/NotoColorEmoji.ttf"));
    let old: Vec<_> = db.faces().filter(|f| f.families.iter().any(|n| n.0.contains("Emoji"))).map(|f| f.id).collect();
    old.into_iter().for_each(|id| db.remove_face(id));
    db.load_font_source(cosmic_text::fontdb::Source::Binary(std::sync::Arc::new(EMOJI)));
    db.set_sans_serif_family("Roboto");
    db.set_serif_family("Noto Serif");
    db.set_monospace_family("Droid Sans Mono");
}
/// Nama huruf Windows di proyek diganti padanannya saat digambar; proyeknya tidak diubah.
pub fn font(name: &str) -> &str {
    match name {
        "Segoe UI" | "Arial" | "Arial Black" | "Impact" | "Calibri" | "Verdana" | "Tahoma" | "Bahnschrift" => "Roboto",
        "Georgia" | "Times New Roman" | "Cambria" => "Noto Serif",
        "Consolas" | "Courier New" => "Droid Sans Mono",
        "Segoe UI Emoji" => "Noto Color Emoji",
        n => n,
    }
}

// ---------- File pilihan pengguna ----------

/// `None`: hasilnya menyusul sebagai `News::Picked`.
pub fn pick(_: &str, _: &str, ext: &[&str], many: bool) -> Option<Vec<PathBuf>> {
    let kind = if ext.contains(&"mp4") { if ext.contains(&"png") { "media" } else { "video" } } else if ext.contains(&"png") { "foto" } else { "*/*" };
    if let Err(e) = minta("pilih", kind, if many { "banyak" } else { "" }) {
        KABAR.lock().unwrap().push(("gagal".into(), format!("{e:#}")));
    }
    None
}
pub fn save_as(name: &str, _: &str, _: &str, _: Option<&Path>) -> Option<PathBuf> {
    let d = video_dir();
    std::fs::create_dir_all(&d).ok()?;
    Some(d.join(name))
}
/// Pindahkan ke galeri atau folder Download supaya terlihat di aplikasi lain.
pub fn publish(p: &Path) -> Result<String> {
    let r = minta("simpan", &p.to_string_lossy(), "")?;
    let _ = std::fs::remove_file(p);
    Ok(r)
}
pub fn reveal(p: &str) {
    if let Err(e) = minta("buka", p, "") {
        KABAR.lock().unwrap().push(("gagal".into(), format!("{e:#}")));
    }
}
/// Bagikan ke aplikasi tertentu (nama paket, dipisah koma); kosong = pilih sendiri.
pub fn share(p: &str, app: &str) {
    if let Err(e) = minta("bagikan", p, app) {
        KABAR.lock().unwrap().push(("gagal".into(), format!("{e:#}")));
    }
}
/// Buka alamat di browser pengguna.
pub fn browse(url: &str) -> Result<()> {
    minta("jelajah", url, "").map(|_| ())
}
/// Isi papan klip, hanya setelah pengguna menekan Tempel.
pub fn papan_klip(_: &egui::Context) -> Result<Option<String>> {
    // Java mengawali isinya dengan satu spasi, supaya tidak tertukar dengan tanda galat.
    minta("tempel", "", "").map(|t| Some(t[1..].to_string()))
}
pub fn news() -> Vec<News> {
    let mut k = KABAR.lock().unwrap();
    let mut out = vec![];
    k.retain(|(j, s)| {
        out.push(match j.as_str() {
            "terpilih" => News::Picked(s.lines().map(PathBuf::from).collect()),
            "mikrofon" => News::Microphone(s == "1"),
            "gagal" => News::Failed(s.clone()),
            _ => return true,
        });
        false
    });
    out
}
pub fn microphone() -> bool {
    minta("mikrofon", "", "").is_ok_and(|s| s == "1")
}
/// Selama pekerjaan panjang layar tetap menyala dan Android diberi tahu supaya tidak menghentikannya.
pub fn busy(on: bool) {
    // Ekspor dan cloud bisa berjalan bersamaan: dilepas setelah keduanya selesai.
    static N: Mutex<i32> = Mutex::new(0);
    let notify = {
        let mut n = N.lock().unwrap();
        *n = (*n + if on { 1 } else { -1 }).max(0);
        *n == on as i32
    };
    if notify {
        let _ = minta("sibuk", if on { "1" } else { "" }, "");
    }
}
/// Warna ikon bilah status mengikuti tema.
pub fn light_bars(on: bool) {
    let _ = minta("tema", if on { "1" } else { "" }, "");
}
/// Warna aksen dan tulisan di atasnya (ARGB) untuk layar galeri: tema gelap, lalu terang.
pub fn aksen(warna: [[u32; 2]; 2]) {
    let [g, t] = warna.map(|w| format!("{:08X} {:08X}", w[0], w[1]));
    let _ = minta("aksen", &g, &t);
}
/// Layar penuh: sembunyikan bilah sistem, dan miringkan layar untuk video mendatar.
pub fn fullscreen(on: bool, wide: bool) {
    let _ = minta("penuh", if on { "1" } else { "" }, if on && wide { "1" } else { "" });
}
pub fn leave() {
    let _ = minta("keluar", "", "");
}

// ---------- Papan ketik dan tepi layar ----------

#[derive(Default)]
pub struct Keyboard {
    shown: bool,
    edges: [f32; 4],
    pub tempel: crate::ui::tempel::Tempel,
}
impl Keyboard {
    /// Masukkan ketikan dan ukuran tepi layar ke masukan egui.
    pub fn feed(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let events: Vec<(String, String)> = {
            let mut k = KABAR.lock().unwrap();
            let (a, b) = std::mem::take(&mut *k).into_iter().partition(|x| matches!(x.0.as_str(), "ketik" | "hapus" | "masuk" | "tempel" | "tepi"));
            *k = b;
            a
        };
        let key = |k: egui::Key| [true, false].map(|pressed| egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
        for (j, s) in events {
            match j.as_str() {
                "ketik" => raw.events.push(egui::Event::Text(s)),
                "hapus" => (0..s.parse().unwrap_or(0)).for_each(|_| raw.events.extend(key(egui::Key::Backspace))),
                "masuk" => raw.events.extend(key(egui::Key::Enter)),
                // Perintah tempel dari papan ketik HP.
                "tempel" => raw.events.push(egui::Event::Paste(s)),
                _ => {
                    let v: Vec<f32> = s.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let Ok(v) = v.try_into() {
                        self.edges = v;
                    }
                }
            }
        }
        let mut gagal = None;
        self.tempel.saring(raw, || {
            // Java memberi awalan satu spasi, supaya teks yang diawali "!" tidak dikira pesan kesalahan.
            minta("tempel", "", "").map(|t| t[1..].to_string()).map_err(|e| gagal = Some(format!("{e:#}"))).ok()
        });
        if let Some(e) = gagal {
            KABAR.lock().unwrap().push(("gagal".into(), e));
        }
        let k = ctx.pixels_per_point();
        let [l, t, r, b] = self.edges.map(|v| v / k);
        raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left: l, right: r, top: t, bottom: b }));
    }
    /// Tampilkan papan ketik selama ada kolom teks yang aktif.
    pub fn follow(&mut self, ctx: &egui::Context) {
        let want = ctx.egui_wants_keyboard_input();
        let touched = ctx.input(|i| i.pointer.any_released());
        if want != self.shown || (want && touched) {
            let _ = minta("papan", if want { "1" } else { "" }, "");
            self.shown = want;
        }
        // Teks yang disalin dari CanCut masuk ke papan klip HP.
        for c in ctx.output(|o| o.commands.clone()) {
            if let egui::OutputCommand::CopyText(t) = c {
                let _ = minta("salin", &t, "");
            }
        }
    }
}

// ---------- Rahasia: dienkripsi dengan Android Keystore ----------

pub fn secret_save(name: &str, secret: &str) -> Result<()> {
    minta("kunci-simpan", name, secret.trim()).map(|_| ())
}
pub fn secret_load(name: &str) -> Option<String> {
    minta("kunci-baca", name, "").ok().filter(|s| !s.is_empty())
}
pub fn secret_delete(name: &str) -> Result<()> {
    minta("kunci-hapus", name, "").map(|_| ())
}

// ---------- Suara ----------

pub fn voices() -> Vec<VoiceInfo> {
    let s = minta("suara", "", "").unwrap_or_default();
    s.lines()
        .filter_map(|l| {
            let (id, language) = l.split_once('\t')?;
            Some(VoiceInfo { id: id.into(), name: id.into(), language: language.into() })
        })
        .collect()
}
pub fn speak(out: &Path, text: &str, voice: &str, rate: f32) -> Result<()> {
    let tmp = out.with_file_name(format!(".tts-{}.tmp", crate::store::new_id()));
    let clean_voice = voice.replace(['\r', '\n'], "");
    let rate = if rate.is_finite() { rate.clamp(0.5, 3.0) } else { 1.0 };
    let res = minta("ucap", &format!("{}\n{clean_voice}\n{rate}", tmp.display()), text);
    if res.is_err() || tmp.metadata().map_or(0, |m| m.len()) < 1000 {
        let _ = std::fs::remove_file(&tmp);
        res?;
        bail!("Suara ini tidak menghasilkan ucapan. Coba suara lain.");
    }
    std::fs::rename(&tmp, out)?;
    Ok(())
}

// ---------- Pembaruan ----------

/// Android menampilkan persetujuan pemasangannya sendiri, lalu mengganti aplikasinya.
pub fn install(p: &Path) -> Result<bool> {
    minta("pasang", &p.to_string_lossy(), "")?;
    Ok(false)
}
/// Android selalu memasang lewat tombol di aplikasinya.
pub fn install_on_exit(_: &Path) -> Result<()> {
    Ok(())
}

// ---------- Pintu masuk ----------

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    if TUNDA.load(Ordering::Relaxed) {
        return;
    }
    let buka = || start(&app).and_then(|_| {
        let mut native = eframe::NativeOptions { android_app: Some(app.clone()), ..Default::default() };
        crate::compositor::fit_window(&mut native);
        let o = crate::ui::Options::default();
        eframe::run_native("CanCut", native, Box::new(|cc| Ok(Box::new(crate::ui::App::new(cc, o)?)))).map_err(|e| {
            // Galat dari persiapan CanCut sendiri bisa menyebut nama file proyek.
            let why = if matches!(e, eframe::Error::AppCreation(_)) { "persiapan gagal, rincian tidak dicatat".into() } else { crate::catatan::bersih(&e.to_string()) };
            crate::catatan::catat(&format!("tidak bisa dibuka: {why}"));
            anyhow::anyhow!("{e}")
        })
    });
    let kata = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(buka)) {
        Ok(Ok(())) => return crate::grafis::selesai(),
        Ok(Err(e)) => {
            log(&format!("{e:#}"));
            format!("CanCut tidak bisa dibuka.\n{e:#}")
        }
        Err(_) => "CanCut berhenti karena galat di dalam program. Proyek Anda disimpan otomatis.".into(),
    };
    let lanjut = crate::grafis::berhenti().unwrap_or_default();
    // Jendela ini segera ditutup, jadi pesannya tampil di layar pemulihan.
    let _ = minta("pulih", &(kata + &lanjut), "");
}
pub fn log(s: &str) {
    if let Ok(s) = std::ffi::CString::new(s.replace('\0', " ")) {
        unsafe { __android_log_write(5, c"CanCut".as_ptr(), s.as_ptr()) };
    }
}
#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(prio: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
}
