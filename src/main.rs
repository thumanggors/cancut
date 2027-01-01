#![windows_subsystem = "windows"]
//! CanCut. Tanpa argumen: membuka editor. Dengan argumen: beberapa perintah baris perintah.
use cancut::export::{Codec, Engine, Progress, Settings, recommended_kbps};
use cancut::{media, store};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

const HELP: &str = "CanCut - editor video

Pemakaian:
  cancut [FILE...]                    buka editor, impor FILE bila ada
  cancut info FILE                    tampilkan info media (JSON)
  cancut encoder                      daftar encoder yang berfungsi di komputer ini
  cancut ekspor PROYEK HASIL.mp4 [opsi]
      --ukuran 720|1080|1440|2160     sisi pendek (bawaan 1080)
      --fps 24|30|60                  (bawaan: fps proyek)
      --hevc                          pakai HEVC, bukan H.264
      --bitrate KBPS                  (bawaan: sesuai ukuran)
      --mesin nvenc|amf|videotoolbox|cpu (bawaan: otomatis)
  cancut hapus-kunci                  hapus semua API key dan login Google CanCut dari komputer ini
  cancut --help | --version
";

fn cli(a: &[String]) -> anyhow::Result<()> {
    let val = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    match a[0].as_str() {
        "--help" | "-h" => print!("{HELP}"),
        "--version" | "-V" => println!("cancut {}", env!("CARGO_PKG_VERSION")),
        "info" => {
            let f = a.get(1).ok_or_else(|| anyhow::anyhow!("Sebutkan nama file"))?;
            println!("{}", serde_json::to_string_pretty(&media::probe(f.as_ref())?)?);
        }
        "encoder" => {
            for c in [Codec::H264, Codec::Hevc] {
                let v: Vec<_> = cancut::export::engines(c).into_iter().map(Engine::label).collect();
                println!("{c:?}: {}", v.join(", "));
            }
        }
        "hapus-kunci" => {
            for p in cancut::llm::Provider::ALL {
                cancut::secrets::delete(p.id())?;
            }
            cancut::akun::Account::new().forget()?;
            println!("Semua API key dan login Google CanCut dihapus dari {}", cancut::sistem::BRANKAS);
        }
        "ekspor" => {
            let (Some(p), Some(o)) = (a.get(1), a.get(2)) else { anyhow::bail!("Sebutkan file proyek dan file hasil") };
            let p = store::load_file(p.as_ref())?;
            let num = |k: &str, d: u32| val(k).map_or(Ok(d), |v| v.parse().map_err(|_| anyhow::anyhow!("Nilai {k} tidak valid: {v}")));
            let short = num("--ukuran", 1080)?;
            anyhow::ensure!(cancut::export::SIZES.iter().any(|s| s.0 == short), "Ukuran harus 480, 720, 1080, 1440, 2160, atau 4320");
            let fps = num("--fps", p.fps)?;
            anyhow::ensure!(cancut::model::FPS.contains(&fps), "FPS harus 24, 25, 30, 50, atau 60");
            let codec = if a.iter().any(|x| x == "--hevc") { Codec::Hevc } else { Codec::H264 };
            let engine = match val("--mesin").as_deref() {
                None => None,
                Some("nvenc") => Some(Engine::Nvenc),
                Some("amf") => Some(Engine::Amf),
                Some("videotoolbox") => Some(Engine::VideoToolbox),
                Some("cpu") => Some(Engine::Cpu),
                Some(x) => anyhow::bail!("Mesin tidak dikenal: {x}"),
            };
            let s = Settings { path: std::path::absolute(o)?, short, fps, codec, video_kbps: num("--bitrate", recommended_kbps(short, fps, codec))?, audio_kbps: 256, engine };
            let lib = media::Library::new(store::cache_dir())?;
            let pr = Arc::new(Progress::default());
            let q = pr.clone();
            std::thread::spawn(move || {
                let mut last = 0;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    let n = (q.fraction() * 100.0) as u32;
                    if n >= last + 10 {
                        last = n / 10 * 10;
                        eprintln!("{last}% ({} frame)", q.done.load(Relaxed));
                    }
                }
            });
            let r = cancut::export::run(&p, &lib, &s, &pr)?;
            println!("Selesai: {} ({}x{}, {} frame, {}, {:.1} detik)", r.path.display(), r.size.0, r.size.1, r.frames, r.engine.label(), r.seconds);
            for n in r.notes {
                eprintln!("{n}");
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

/// Tampilkan galat yang menghentikan CanCut, beserta tempat lognya.
fn stopped(text: &str) -> ExitCode {
    let text = format!("{text}\n\nLog: {}\nLog ini hanya ada di komputer ini.", cancut::catatan::berkas(&store::data_dir()).display());
    #[cfg(any(windows, target_os = "macos"))]
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("CanCut").set_description(&text).show();
    eprintln!("Galat: {text}");
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    cancut::sistem::init();
    cancut::catatan::pasang(&store::data_dir());
    let a: Vec<String> = std::env::args().skip(1).collect();
    let is_cli = a.first().is_some_and(|x| ["--help", "-h", "--version", "-V", "info", "encoder", "ekspor", "hapus-kunci"].contains(&x.as_str()));
    if is_cli {
        // Program jendela tidak punya konsol; tumpangi konsol pemanggil bila ada.
        #[cfg(windows)]
        unsafe {
            let _ = windows::Win32::System::Console::AttachConsole(windows::Win32::System::Console::ATTACH_PARENT_PROCESS);
        }
        return match cli(&a) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Galat: {e:#}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(x) = a.iter().find(|x| x.starts_with('-')) {
        eprintln!("Opsi tidak dikenal: {x}\n\n{HELP}");
        return ExitCode::from(2);
    }
    let o = cancut::ui::Options { open: a.into_iter().map(PathBuf::from).collect(), ..Default::default() };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cancut::ui::launch(o))) {
        Ok(Ok(())) => ExitCode::SUCCESS,
        Ok(Err(e)) => {
            // Galat dari persiapan CanCut sendiri bisa menyebut nama file proyek; galat lainnya soal jendela dan kartu grafis.
            let why = if matches!(e, eframe::Error::AppCreation(_)) { "persiapan gagal, rincian tidak dicatat".into() } else { e.to_string() };
            cancut::catatan::catat(&format!("tidak bisa dibuka: {why}"));
            stopped(&format!("CanCut tidak bisa dibuka.\n{e}\n\nCoba mulai ulang komputer dan perbarui driver kartu grafis."))
        }
        // Rinciannya sudah dicatat saat panik terjadi.
        Err(_) => stopped("CanCut berhenti mendadak karena galat di dalam program.\n\nProyek disimpan otomatis. Buka CanCut lagi untuk melanjutkan."),
    }
}
