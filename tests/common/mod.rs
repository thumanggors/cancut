#![allow(dead_code)]
//! Video uji dibuat sendiri dengan FFmpeg; tidak ada media orang lain.
use cancut::commands::{Command, Editor, NoServices};
use cancut::media::{Library, probe, tool};
use cancut::model::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub fn dir(name: &str) -> PathBuf {
    // CANCUT_TES: folder kerja saat tes dijalankan di dalam Android.
    let d = std::env::var_os("CANCUT_TES").map_or(PathBuf::from(env!("CARGO_TARGET_TMPDIR")), PathBuf::from).join(name);
    std::fs::create_dir_all(&d).unwrap();
    d
}
static LOCK: Mutex<()> = Mutex::new(());

pub fn ff(args: &[&str], out: &Path) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if out.exists() {
        return;
    }
    let tmp = out.with_file_name(format!("tmp-{}-{}", std::process::id(), out.file_name().unwrap().to_string_lossy()));
    let o = tool("ffmpeg").unwrap().args(["-v", "error", "-y"]).args(args).args(if cfg!(any(target_os = "android", target_os = "macos")) && args.contains(&"aac") { &["-aac_coder", "fast"][..] } else { &[] }).arg(&tmp).output().unwrap();
    assert!(o.status.success(), "ffmpeg: {}", String::from_utf8_lossy(&o.stderr));
    let _ = std::fs::rename(&tmp, out);
}
/// Kilat putih + bunyi 1 kHz selama 0,1 dtk di tiap detik (mulai 1,0): penanda sinkron.
pub fn sync_clip(w: u32, h: u32, fps: u32, secs: u32) -> PathBuf {
    let p = dir("media").join(format!("sync-{w}x{h}-{fps}-{secs}.mp4"));
    let v = format!("testsrc2=s={w}x{h}:r={fps}:d={secs},eq=brightness=-0.25,drawbox=c=white:t=fill:enable='gte(t,0.999)*lt(mod(t+0.0005,1),0.1)'");
    let a = format!("aevalsrc='if(gte(t,1)*lt(mod(t,1),0.1),0.8*sin(2*PI*1000*t),0)':s=48000:d={secs}");
    ff(&["-f", "lavfi", "-i", &v, "-f", "lavfi", "-i", &a, "-c:v", "libx264", "-preset", "ultrafast", "-crf", "16", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-shortest"], &p);
    p
}
pub fn color_clip(color: &str, w: u32, h: u32, secs: f32) -> PathBuf {
    let p = dir("media").join(format!("color-{}-{w}x{h}-{secs}.mp4", color.replace(['#', '@'], "")));
    ff(&["-f", "lavfi", "-i", &format!("color={color}:s={w}x{h}:r=30:d={secs}"), "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-c:v", "libx264", "-crf", "8", "-pix_fmt", "yuv420p"], &p);
    p
}
pub fn lib(name: &str) -> Arc<Library> {
    Library::new(dir(name).join("cache")).unwrap()
}
pub fn editor() -> Editor {
    Editor::new(Project::new("tes", "Tes"))
}
pub fn import(e: &mut Editor, p: &Path) -> u64 {
    let m = probe(p).unwrap();
    e.apply(&Command::AddMedia { media: m }, &NoServices).unwrap()["media"].as_u64().unwrap()
}
pub fn add(e: &mut Editor, media: u64, start: f64, a: f64, b: f64) -> u64 {
    e.apply(&Command::AddClip { media, track: None, start: Some(start), src_in: Some(a), src_out: Some(b) }, &NoServices).unwrap()["clip"].as_u64().unwrap()
}
pub fn wait(l: &Arc<Library>, p: &Project) {
    let c = AtomicBool::new(false);
    for m in &p.media {
        let a = l.asset(m);
        l.wait_ready(&a, &c).unwrap();
    }
}
pub fn px(b: &[u8], w: u32, x: u32, y: u32) -> [i32; 3] {
    let i = ((y * w + x) * 4) as usize;
    [b[i] as i32, b[i + 1] as i32, b[i + 2] as i32]
}
pub fn near(a: [i32; 3], b: [i32; 3], tol: i32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}
pub fn hash(p: &Path) -> Vec<u8> {
    use sha2::Digest;
    sha2::Sha256::digest(std::fs::read(p).unwrap()).to_vec()
}
/// Waktu kilat (dtk) dan waktu bunyi (dtk) di sebuah file.
pub fn sync_marks(p: &Path) -> (Vec<f64>, Vec<f64>) {
    let o = tool("ffmpeg").unwrap().args(["-v", "error", "-i"]).arg(p).args(["-map", "0:v", "-vf", "scale=32:18:flags=area,format=gray", "-f", "rawvideo", "-"]).output().unwrap();
    let j = info(p);
    let fps = rate(&j["streams"][0]["r_frame_rate"]);
    let lum: Vec<f64> = o.stdout.chunks(32 * 18).map(|c| c.iter().map(|v| *v as f64).sum::<f64>() / c.len() as f64).collect();
    let flash = (0..lum.len()).filter(|&i| lum[i] > 200.0 && (i == 0 || lum[i - 1] <= 200.0)).map(|i| i as f64 / fps).collect();
    let o = tool("ffmpeg").unwrap().args(["-v", "error", "-i"]).arg(p).args(["-map", "0:a", "-ac", "1", "-ar", "48000", "-f", "f32le", "-"]).output().unwrap();
    let s: Vec<f32> = o.stdout.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let (mut beeps, mut quiet) = (vec![], 48_000);
    for (i, v) in s.iter().enumerate() {
        if v.abs() > 0.2 {
            if quiet > 9600 {
                beeps.push(i as f64 / 48000.0);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    (flash, beeps)
}
pub fn rate(v: &serde_json::Value) -> f64 {
    let s = v.as_str().unwrap();
    let (a, b) = s.split_once('/').unwrap();
    a.parse::<f64>().unwrap() / b.parse::<f64>().unwrap()
}
pub fn info(p: &Path) -> serde_json::Value {
    let o = tool("ffprobe").unwrap().args(["-v", "error", "-count_packets", "-show_streams", "-show_format", "-of", "json"]).arg(p).output().unwrap();
    serde_json::from_slice(&o.stdout).unwrap()
}
pub fn speech_wav() -> std::path::PathBuf {
    static L: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = L.lock().unwrap();
    // Suara dibuat oleh Windows sendiri, jadi tidak memakai rekaman siapa pun.
    let w = dir("media").join("ucapan.wav");
    if !w.exists() {
        #[cfg(windows)]
        {
            let s = format!("Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SetOutputToWaveFile('{}'); $s.Speak('Hello world. This is a video editing test.'); $s.Dispose()", w.display());
            let o = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &s]).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        }
        #[cfg(target_os = "macos")]
        {
            let o = std::process::Command::new("/usr/bin/say").args(["--file-format=WAVE", "--data-format=LEI16@22050", "-o"]).arg(&w).arg("Hello world. This is a video editing test.").output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        }
    }
    w
}
pub fn moving_box() -> PathBuf {
    let p = dir("media").join("objek.mp4");
    // Kotak bercorak bergerak melingkar di atas latar polos bergradasi.
    ff(&["-f", "lavfi", "-i", "gradients=s=960x540:c0=0x203040:c1=0x506070:r=30:d=3:speed=0.00001", "-f", "lavfi", "-i", "testsrc=s=120x120:r=30:d=3", "-filter_complex", "[0][1]overlay=x='420+250*sin(t*1.6)':y='210+120*cos(t*1.6)'", "-t", "3", "-c:v", "libx264", "-crf", "14", "-pix_fmt", "yuv420p"], &p);
    p
}
/// Pasangan kunci rilis khusus tes: (rahasia, publik).
pub fn kunci() -> (Vec<u8>, Vec<u8>) {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    static K: std::sync::OnceLock<(Vec<u8>, Vec<u8>)> = std::sync::OnceLock::new();
    K.get_or_init(|| {
        let s = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
        let p = Ed25519KeyPair::from_pkcs8(s.as_ref()).unwrap().public_key().as_ref().to_vec();
        (s.as_ref().to_vec(), p)
    })
    .clone()
}

/// Potret buatan: orang yang digambar rumus, bukan foto siapa pun. Tiap wajah: tengah x, y dan setengah tinggi (piksel), warna kulit.
pub fn portrait(w: u32, h: u32, faces: &[(f32, f32, f32, [f32; 3])], sleeve: [f32; 3]) -> image::RgbImage {
    let step = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // Jarak elips yang dinormalkan: < 1 di dalam.
    let el = |x: f32, y: f32, cx: f32, cy: f32, a: f32, b: f32| ((x - cx) / a).hypot((y - cy) / b);
    image::RgbImage::from_fn(w, h, |px, py| {
        let (u, v) = (px as f32 / w as f32, py as f32 / h as f32);
        let mut c = [96.0 + 40.0 * u, 118.0 + 30.0 * v, 128.0 + 20.0 * u];
        for &(cx, cy, r, skin) in faces {
            let (x, y) = ((px as f32 + 0.5 - cx) / r, (py as f32 + 0.5 - cy) / r);
            let aa = 1.5 / r;
            let mut mix = |k: [f32; 3], a: f32| (0..3).for_each(|i| c[i] += (k[i] - c[i]) * a.clamp(0.0, 1.0));
            let sh = |k: f32| skin.map(|s| s * k);
            // Badan, rambut belakang, leher.
            let hair = [38.0, 27.0, 22.0];
            mix(sleeve, step(1.02, 0.98, el(x, y, 0.0, 2.35, 1.5, 1.05)));
            mix(hair, step(1.01, 0.99, el(x, y, 0.0, -0.2, 0.9, 1.0)));
            mix(sh(0.72), step(0.36, 0.36 - 2.0 * aa, x.abs()) * step(0.4, 0.5, y) * step(1.5, 1.4, y));
            // Kepala: lonjong yang menyempit ke dagu.
            let wide = 0.74 - 0.2 * step(0.1, 1.05, y) - 0.05 * step(-0.2, -0.9, y);
            let d = (x / wide).hypot(y / 1.0);
            let head = step(1.0 + aa, 1.0 - aa, d);
            let z = (1.0 - d.min(1.0).powi(2)).max(0.0).sqrt();
            let light = 0.62 + 0.42 * z + 0.05 * -x - 0.03 * y;
            mix(skin.map(|s| s * light.min(1.06)), head);
            if head > 0.0 {
                let ax = x.abs();
                // Pipi merona, lekuk mata, hidung, dan bayangan bawah bibir.
                mix([skin[0] * 0.98, skin[1] * 0.78, skin[2] * 0.76], 0.35 * step(1.0, 0.0, el(ax, y, 0.42, 0.28, 0.2, 0.16)));
                mix(sh(0.7), 0.45 * step(1.2, 0.5, el(ax, y, 0.3, -0.14, 0.2, 0.12)));
                mix(sh(0.72), 0.5 * step(1.0, 0.2, el(ax, y, 0.105, 0.12, 0.05, 0.26)));
                mix(sh(1.12), 0.6 * step(1.0, 0.0, el(x, y, 0.0, 0.12, 0.05, 0.3)));
                mix(sh(0.66), 0.7 * step(1.1, 0.7, el(ax, y, 0.12, 0.27, 0.075, 0.055)));
                mix(sh(1.08), 0.7 * step(1.0, 0.3, el(x, y, 0.0, 0.25, 0.09, 0.08)));
                mix(sh(0.3), step(1.1, 0.8, el(ax, y, 0.065, 0.315, 0.035, 0.018)));
                mix(sh(0.72), 0.5 * step(1.0, 0.3, el(x, y, 0.0, 0.71, 0.18, 0.05)));
                // Alis.
                let by = -0.33 + 0.35 * (ax - 0.33).powi(2) * 4.0 - 0.02;
                mix([50.0, 36.0, 30.0], 0.9 * step(0.034, 0.018, (y - by).abs()) * step(0.12, 0.15, ax) * step(0.5, 0.45, ax));
                // Mata.
                let (ex, ey) = (ax - 0.3, y + 0.13);
                let open = 0.075 * (1.0 - (ex / 0.15).powi(2)).max(0.0);
                let eye = step(open + aa, open - aa, ey.abs()) * step(0.15, 0.147, ex.abs());
                mix([238.0, 236.0, 232.0], eye);
                let iris = ex.hypot(ey);
                mix([88.0, 58.0, 36.0], eye * step(0.07, 0.066, iris));
                mix([14.0, 10.0, 10.0], eye * step(0.034, 0.03, iris));
                mix([255.0; 3], eye * step(0.016, 0.012, (x.abs() - 0.32).hypot(y + 0.155)));
                mix([30.0, 20.0, 18.0], step(0.02, 0.008, (ey + open).abs()) * step(0.165, 0.155, ex.abs()));
                mix(sh(0.5), 0.6 * step(0.012, 0.004, (ey - open).abs()) * step(0.155, 0.14, ex.abs()));
                mix(sh(0.55), 0.6 * step(0.014, 0.004, (ey + open + 0.045).abs()) * step(0.15, 0.13, ex.abs()));
                // Bibir atas berlekuk, bibir bawah penuh.
                let my = 0.535 - 0.02 * (ax / 0.25).powi(2);
                let k = (1.0 - (ax / 0.255).powi(2)).max(0.0);
                let top = my - (0.052 + 0.02 * step(0.0, 0.07, ax) * step(0.18, 0.07, ax)) * k.sqrt();
                let low = my + 0.085 * k.sqrt();
                mix([168.0, 74.0, 74.0], step(top - aa, top + aa, y) * step(my + aa, my - aa, y) * step(0.255, 0.25, ax));
                mix([192.0, 92.0, 90.0], step(my - aa, my + aa, y) * step(low + aa, low - aa, y) * step(0.255, 0.25, ax));
                mix([88.0, 34.0, 36.0], step(0.012, 0.004, (y - my).abs()) * step(0.26, 0.24, ax));
                // Mulut sedikit terbuka: gigi agak kuning.
                mix([206.0, 188.0, 140.0], step(0.03, 0.026, (y - my - 0.012).abs() + 0.03 * (ax / 0.16).powi(2)) * step(0.16, 0.15, ax));
                // Garis rambut.
                mix(hair, step(-0.6, -0.66, y - 0.55 * x * x * 0.9) * step(1.02, 1.0, d));
            }
        }
        image::Rgb(c.map(|v| v.clamp(0.0, 255.0) as u8))
    })
}
pub const KULIT: [f32; 3] = [222.0, 174.0, 146.0];
/// Satu potret 1280x720 dengan satu wajah di tengah.
pub fn face_png() -> PathBuf {
    let p = dir("media").join("potret.png");
    portrait(1280, 720, &[(640.0, 330.0, 220.0, KULIT)], [60.0, 90.0, 150.0]).save(&p).unwrap();
    p
}
/// Dua orang dalam satu gambar.
pub fn pair_png() -> PathBuf {
    let p = dir("media").join("berdua.png");
    portrait(1280, 720, &[(390.0, 340.0, 180.0, KULIT), (890.0, 330.0, 180.0, [176.0, 122.0, 92.0])], [120.0, 60.0, 70.0]).save(&p).unwrap();
    p
}
/// Potret yang bergerak ke kanan selama 2 detik.
pub fn face_clip() -> PathBuf {
    let i = dir("media").join("potret-lebar.png");
    portrait(1700, 720, &[(640.0, 330.0, 200.0, KULIT)], [60.0, 90.0, 150.0]).save(&i).unwrap();
    let p = dir("media").join("potret-gerak.mp4");
    ff(&["-loop", "1", "-framerate", "30", "-i", &i.to_string_lossy(), "-vf", "crop=1280:720:x='300-120*t':y=0", "-t", "2", "-c:v", "libx264", "-crf", "14", "-pix_fmt", "yuv420p"], &p);
    p
}
