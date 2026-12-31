mod common;
use cancut::commands::*;
use cancut::export::*;
use common::*;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::Ordering;

fn settings(name: &str, short: u32, fps: u32, codec: Codec, engine: Option<Engine>) -> Settings {
    let path = dir("ekspor").join(name);
    let _ = std::fs::remove_file(&path);
    Settings { path, short, fps, codec, video_kbps: recommended_kbps(short, fps, codec), audio_kbps: 192, engine }
}
/// Timeline uji: potongan kedua digeser, jadi sinkron dites melewati sambungan.
fn timeline(w: u32, h: u32, fps: u32) -> Editor {
    let mut e = editor();
    let m = import(&mut e, &sync_clip(w, h, fps, 5));
    add(&mut e, m, 0.0, 0.5, 2.5);
    add(&mut e, m, 2.0, 0.5, 4.5);
    e.apply(&serde_json::from_value(json!({"cmd":"set_canvas","fps":fps})).unwrap(), &NoServices).unwrap();
    e
}
fn check(r: &Report, s: &Settings, codec: &str, size: (u64, u64), secs: f64) {
    let j = info(&s.path);
    let st = j["streams"].as_array().unwrap();
    let v = st.iter().find(|s| s["codec_type"] == "video").unwrap();
    let a = st.iter().find(|s| s["codec_type"] == "audio").unwrap();
    assert_eq!(v["codec_name"], codec);
    assert_eq!((v["width"].as_u64().unwrap(), v["height"].as_u64().unwrap()), size);
    assert_eq!(rate(&v["r_frame_rate"]), s.fps as f64);
    assert_eq!(rate(&v["avg_frame_rate"]), s.fps as f64);
    let n: u64 = v["nb_read_packets"].as_str().unwrap().parse().unwrap();
    assert_eq!(n, (secs * s.fps as f64).round() as u64);
    assert_eq!(v["color_space"], "bt709");
    let dv: f64 = v["duration"].as_str().unwrap().parse().unwrap();
    let da: f64 = a["duration"].as_str().unwrap().parse().unwrap();
    assert!((dv - secs).abs() < 0.02 && (da - secs).abs() < 0.05, "durasi video {dv}, audio {da}");
    let (flash, beep) = sync_marks(&s.path);
    assert_eq!(flash.len(), beep.len(), "{flash:?} {beep:?}");
    let worst = flash.iter().zip(&beep).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    println!("{} {}x{} {} fps, {} | {:.1}x waktu nyata | selisih A/V terbesar {:.1} ms | kilat {:?}", codec, size.0, size.1, s.fps, r.engine.label(), secs / r.seconds, worst * 1000.0, flash);
    assert!(worst < 0.020, "selisih audio-video {worst}");
}

#[test]
fn ekspor_4k_60_h264() {
    let e = timeline(3840, 2160, 60);
    let s = settings("4k60-h264.mp4", 2160, 60, Codec::H264, None);
    let r = run(e.project(), &lib("ekspor-4k"), &s, &Progress::default()).unwrap();
    check(&r, &s, "h264", (3840, 2160), 6.0);
}
#[test]
fn ekspor_4k_60_hevc() {
    let e = timeline(3840, 2160, 60);
    let s = settings("4k60-hevc.mp4", 2160, 60, Codec::Hevc, None);
    let r = run(e.project(), &lib("ekspor-4kh"), &s, &Progress::default()).unwrap();
    check(&r, &s, "hevc", (3840, 2160), 6.0);
}
#[test]
fn ekspor_semua_mesin_dan_ukuran() {
    let mut e = timeline(1280, 720, 30);
    let l = lib("ekspor-mesin");
    for (short, fps, codec, engine, ratio, size) in [
        (720, 24, Codec::H264, Engine::Cpu, "16:9", (1280, 720)),
        (1080, 30, Codec::Hevc, Engine::Cpu, "9:16", (1080, 1920)),
        (1080, 30, Codec::H264, Engine::Nvenc, "1:1", (1080, 1080)),
        (1440, 60, Codec::Hevc, Engine::Nvenc, "16:9", (2560, 1440)),
        (1440, 30, Codec::H264, Engine::Amf, "16:9", (2560, 1440)),
        (1080, 60, Codec::Hevc, Engine::Amf, "9:16", (1080, 1920)),
        (1080, 30, Codec::H264, Engine::VideoToolbox, "1:1", (1080, 1080)),
        (1440, 30, Codec::Hevc, Engine::VideoToolbox, "16:9", (2560, 1440)),
    ] {
        if !engines(codec).contains(&engine) {
            println!("dilewati: {} tidak ada di komputer ini", engine.label());
            continue;
        }
        e.apply(&serde_json::from_value(json!({"cmd":"set_canvas","fps":fps,"ratio":ratio})).unwrap(), &NoServices).unwrap();
        let s = settings(&format!("m-{short}-{fps}-{codec:?}-{engine:?}.mp4"), short, fps, codec, Some(engine));
        let r = run(e.project(), &l, &s, &Progress::default()).unwrap();
        assert_eq!(r.engine, engine, "{:?}", r.notes);
        let j = info(&s.path);
        let v = &j["streams"][0];
        assert_eq!((v["width"].as_u64().unwrap(), v["height"].as_u64().unwrap()), size);
        assert_eq!(rate(&v["r_frame_rate"]), fps as f64);
        // Layar tidak penuh di 9:16, jadi cek jumlah frame dan durasi saja.
        assert_eq!(v["nb_read_packets"].as_str().unwrap(), (6 * fps).to_string());
        println!("{} {:?} {}x{}@{fps}: {:.1} dtk", engine.label(), codec, size.0, size.1, r.seconds);
    }
}
#[test]
fn batal_disk_dan_file_asli() {
    let e = timeline(1280, 720, 30);
    let l = lib("ekspor-batal");
    let src = e.project().media[0].path.clone();
    let before = hash(src.as_ref());
    // Menimpa file asli ditolak.
    let mut s = settings("batal.mp4", 2160, 60, Codec::H264, None);
    s.path = src.clone().into();
    assert!(run(e.project(), &l, &s, &Progress::default()).unwrap_err().to_string().contains("asli"));
    // Bitrate raksasa: ditolak karena ruang disk.
    let mut s = settings("besar.mp4", 2160, 60, Codec::H264, None);
    s.video_kbps = 4_000_000_000;
    let m = run(e.project(), &l, &s, &Progress::default()).unwrap_err().to_string();
    assert!(m.contains("Ruang disk kurang"), "{m}");
    // Batal di tengah: tidak ada sisa file.
    let s = settings("batal.mp4", 2160, 60, Codec::H264, None);
    let pr = Arc::new(Progress::default());
    let p2 = pr.clone();
    std::thread::spawn(move || {
        while p2.done.load(Ordering::Relaxed) < 10 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        p2.cancel.store(true, Ordering::Relaxed);
    });
    assert!(run(e.project(), &l, &s, &pr).unwrap_err().to_string().contains("dibatalkan"));
    assert!(!s.path.exists() && !s.path.with_extension("part.mp4").exists());
    assert_eq!(before, hash(src.as_ref()));
}
/// Rekaman HP: laju frame berubah di tengah, dan suaranya mulai sedikit sesudah gambar.
#[test]
fn rekaman_hp_laju_berubah_tetap_sinkron() {
    let out = dir("media").join("uji-rekaman-hp.mp4");
    let video = "color=black:s=640x360:r=60:d=20,drawbox=c=white:t=fill:enable='lt(mod(t,1),0.1)',select='if(lt(t,10),1,not(mod(n,3)))'";
    let audio = "aevalsrc='if(lt(mod(t+0.35,1),0.1),0.8*sin(2*PI*1000*t),0)':s=48000:d=19.6";
    ff(&["-f", "lavfi", "-i", video, "-itsoffset", "0.35", "-f", "lavfi", "-i", audio, "-fps_mode", "vfr", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac"], &out);
    let j = info(&out);
    let late = j["streams"].as_array().unwrap().iter().find(|s| s["codec_type"] == "audio").unwrap()["start_time"].as_str().unwrap().parse::<f64>().unwrap();
    assert!((late - 0.35).abs() < 0.03, "video ujinya harus punya jeda suara: {late}");
    let mut e = editor();
    let m = import(&mut e, &out);
    add(&mut e, m, 0.0, 0.5, 19.5);
    e.apply(&serde_json::from_value(json!({"cmd":"set_canvas","fps":30})).unwrap(), &NoServices).unwrap();
    let s = settings("laju-berubah.mp4", 360, 30, Codec::H264, Some(Engine::Cpu));
    run(e.project(), &lib("ekspor-vfr"), &s, &Progress::default()).unwrap();
    let (flash, beep) = sync_marks(&s.path);
    let worst = flash.iter().zip(&beep).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    println!("{} kilat, {} bunyi, selisih terbesar {:.1} ms", flash.len(), beep.len(), worst * 1000.0);
    assert!(flash.len() == 19 && beep.len() == 19 && worst < 0.040, "selisih {worst}: {flash:?} {beep:?}");
}
/// Video yang diimpor saat kamera masih menyimpannya: ditunggu, bukan ditolak sebagai file yang tidak dikenal.
#[test]
fn video_yang_masih_disimpan_kamera_ditunggu() {
    let whole = std::fs::read(sync_clip(640, 360, 30, 5)).unwrap();
    let f = dir("media").join("uji-sedang-direkam.mp4");
    let part = &whole[..whole.len() / 2];
    std::fs::write(&f, part).unwrap();
    let (g, rest) = (f.clone(), whole.clone());
    let camera = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        std::fs::write(g, rest).unwrap();
    });
    let m = cancut::media::probe(&f);
    camera.join().unwrap();
    assert!((cancut::model::secs(m.unwrap().duration) - 5.0).abs() < 0.1);
    // File lama yang memang terpotong: langsung ditolak, dan alasannya jelas.
    std::fs::write(&f, part).unwrap();
    std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)).unwrap();
    let t = std::time::Instant::now();
    let e = cancut::media::probe(&f).unwrap_err().to_string();
    assert!(t.elapsed().as_secs() < 3 && e.contains("belum selesai disimpan"), "{e}");
    // Bukan media: alasan dari FFmpeg ikut ditampilkan, tanpa lokasi file.
    let t = dir("media").join("uji-bukan-media.mp4");
    std::fs::write(&t, "ini bukan video ".repeat(200)).unwrap();
    let e = cancut::media::probe(&t).unwrap_err().to_string();
    assert!(e.contains("Invalid data") && !e.contains("target"), "{e}");
}
