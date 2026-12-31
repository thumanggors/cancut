//! Antarmuka dijalankan tanpa jendela, diklik seperti pengguna, dan dipotret.
//! Potret ada di target/tmp/ui/*.png.
mod common;
#[path = "common/google.rs"]
mod google;
use cancut::akun::{Account, Client, Server};
use cancut::commands::Command;
use cancut::model::*;
use cancut::ui::{App, Options};
use common::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use eframe::egui::{Role, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_phosphor::regular as ic;
use std::path::PathBuf;
use std::time::{Duration, Instant};

type H = Harness<'static, App>;

fn fresh(name: &str) -> PathBuf {
    let d = dir("ui-data").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn start(d: &std::path::Path) -> H {
    start_sized(d, vec2(1360.0, 820.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())))
}
fn start_sized(d: &std::path::Path, size: eframe::egui::Vec2, account: Account) -> H {
    let account = std::sync::Arc::new(account);
    let d = d.to_path_buf();
    let mut h = Harness::builder().with_size(size).with_max_steps(4000).wgpu_setup(eframe::egui_wgpu::WgpuSetup::without_display_handle()).build_eframe(move |cc| App::new(cc, Options { data: d.join("data"), cache: d.join("cache"), sound: false, open: vec![], update_key: kunci().1, account }).unwrap());
    h.run_steps(3);
    h
}
/// Jalankan frame demi frame sampai syarat terpenuhi.
fn until(h: &mut H, what: &str, f: impl Fn(&H) -> bool) {
    let t = Instant::now();
    loop {
        h.step();
        if f(h) {
            h.run_steps(3);
            return;
        }
        if t.elapsed() > Duration::from_secs(90) {
            shot(h, "gagal");
            panic!("terlalu lama menunggu: {what}");
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}
fn shot(h: &mut H, name: &str) {
    // Gambar kecil dan film di timeline dimuat bertahap.
    for _ in 0..12 {
        h.step();
        std::thread::sleep(Duration::from_millis(8));
    }
    h.render().unwrap().save(dir("ui").join(format!("{name}.png"))).unwrap();
}
fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}
fn click_part(h: &mut H, part: &str) {
    h.get_all_by_label_contains(part).next().unwrap_or_else(|| panic!("tidak ada: {part}")).click();
    h.run_steps(3);
}
/// Gulir sampai terlihat, lalu klik.
fn reach(h: &mut H, part: &str) {
    h.get_all_by_label_contains(part).next().unwrap_or_else(|| panic!("tidak ada: {part}")).scroll_to_me();
    h.run_steps(8);
    click_part(h, part);
}
/// Buka bagian yang terlipat.
fn open(h: &mut H, title: &str) {
    reach(h, title);
    h.run_steps(6);
}
fn drag(h: &mut H, a: Pos2, b: Pos2) {
    h.hover_at(a);
    h.step();
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=8 {
        h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 8.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}
fn key(h: &mut H, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(3);
}
fn project_with(h: &mut H, files: &[PathBuf]) {
    let name = if h.query_by_label("Buat proyek").is_some() { "Buat proyek" } else { "Video baru" };
    click(h, name);
    for (i, f) in files.iter().enumerate() {
        h.state_mut().import(vec![f.clone()]);
        until(h, "impor", |h| h.state().p.media.len() == i + 1);
    }
    let lib = h.state().lib.clone();
    let p = h.state().p.clone();
    wait(&lib, &p);
    for m in p.media.iter().filter(|m| m.kind == MediaKind::Video) {
        lib.wait_proxy(&lib.asset(m), &Default::default()).unwrap();
    }
    h.run_steps(3);
}
fn starts(h: &H) -> Vec<(f64, f64)> {
    let mut v: Vec<_> = h.state().p.tracks.iter().filter(|t| t.kind == TrackKind::Video).flat_map(|t| &t.clips).map(|c| (secs(c.start), secs(c.duration()))).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

#[test]
fn klik_impor_susun_potong_undo_tema() {
    let d = fresh("alur");
    let mut h = start(&d);
    shot(&mut h, "01-awal");
    let v = sync_clip(640, 360, 30, 6);
    let img = dir("media").join("uji-gambar.png");
    ff(&["-f", "lavfi", "-i", "testsrc2=s=600x800:d=1", "-frames:v", "1"], &img);
    let snd = dir("media").join("uji-nada.wav");
    ff(&["-f", "lavfi", "-i", "sine=f=330:d=8", "-af", "tremolo=f=2:d=0.8"], &snd);
    project_with(&mut h, &[v.clone(), img, snd]);
    let n = v.file_name().unwrap().to_string_lossy().into_owned();
    click(&mut h, &format!("Tambahkan {n}"));
    assert_eq!(starts(&h), [(0.0, 6.0)]);
    click(&mut h, &format!("Tambahkan {n}"));
    click(&mut h, "Tambahkan uji-gambar.png");
    click(&mut h, "Tambahkan uji-nada.wav");
    let s = starts(&h);
    assert_eq!(s.len(), 3, "{s:?}");
    assert_eq!(s[1].0, 6.0);
    click_part(&mut h, "Paskan");
    shot(&mut h, "02-timeline-gelap");

    // Klik penggaris memindahkan garis putar; tombol S memotong.
    let r = h.get_by_label("Penggaris waktu").rect();
    let clip = |h: &H, i: usize| {
        let mut v: Vec<_> = h.get_all_by_label(&format!("Klip {n}")).map(|x| x.rect()).collect();
        v.sort_by(|a, b| a.left().total_cmp(&b.left()));
        v[i]
    };
    let c0 = clip(&h, 0);
    let at = Pos2::new(c0.left() + c0.width() / 3.0, r.center().y);
    drag(&mut h, at, at);
    key(&mut h, Modifiers::NONE, Key::Escape);
    let t = secs(h.state().playhead);
    assert!((t - 2.0).abs() < 0.06, "garis putar di {t}");
    key(&mut h, Modifiers::NONE, Key::S);
    assert_eq!(starts(&h).len(), 4);
    assert!((starts(&h)[1].0 - t).abs() < 0.001);
    // Trim: tarik tepi kanan potongan pertama ke kiri.
    let c = clip(&h, 0);
    let e = Pos2::new(c.right() - 2.0, c.center().y);
    let gone = c.width() / 2.0;
    drag(&mut h, e, e - vec2(gone, 0.0));
    let s = starts(&h);
    assert!((s[0].1 - 1.0).abs() < 0.12, "{s:?}");
    // Geser: tarik klip pertama ke kanan 0,5 dtk.
    let c = clip(&h, 0);
    let px = c.width() as f64 / s[0].1;
    drag(&mut h, c.center(), c.center() + vec2((0.5 * px) as f32, 0.0));
    let s2 = starts(&h);
    assert!((s2[0].0 - 0.5).abs() < 0.1, "{s2:?}");
    // Undo tiga kali: kembali ke keadaan sebelum dipotong; satu tarikan = satu langkah.
    for _ in 0..3 {
        key(&mut h, Modifiers::COMMAND, Key::Z);
    }
    assert_eq!(starts(&h).len(), 3);
    key(&mut h, Modifiers::COMMAND, Key::Y);
    assert_eq!(starts(&h).len(), 4);
    key(&mut h, Modifiers::COMMAND, Key::Z);
    // Hapus dan rapatkan.
    let c = clip(&h, 0);
    drag(&mut h, c.center(), c.center());
    assert_eq!(h.state().selection.len(), 1);
    click(&mut h, "Hapus dan rapatkan");
    let s = starts(&h);
    assert_eq!((s.len(), s[0].0), (2, 0.0), "{s:?}");
    key(&mut h, Modifiers::COMMAND, Key::Z);
    // Tema terang.
    click(&mut h, ic::SUN);
    let c = clip(&h, 0);
    drag(&mut h, c.center(), c.center());
    shot(&mut h, "03-timeline-terang");
    assert_eq!(h.state().settings.theme, "light");
    click(&mut h, ic::MOON);
    // Putar: posisi maju mengikuti waktu.
    key(&mut h, Modifiers::NONE, Key::Home);
    key(&mut h, Modifiers::NONE, Key::Space);
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_millis(1000) {
        h.step();
    }
    let went = secs(h.state().playhead);
    key(&mut h, Modifiers::NONE, Key::Space);
    assert!((went - t0.elapsed().as_secs_f64()).abs() < 0.25, "maju {went}");
}

#[test]
fn semua_panel_dan_pengaturan() {
    let d = fresh("panel");
    let mut h = start(&d);
    let v = sync_clip(640, 360, 30, 6);
    let n = v.file_name().unwrap().to_string_lossy().into_owned();
    project_with(&mut h, std::slice::from_ref(&v));
    click(&mut h, &format!("Tambahkan {n}"));
    click(&mut h, &format!("Tambahkan {n}"));
    let sel = |h: &H| h.state().p.clip(h.state().selection[0]).unwrap().clone();
    // Gambar: keyframe lewat tombol belah ketupat.
    h.state_mut().seek(ticks(7.0));
    h.step();
    click(&mut h, "Keyframe Skala");
    assert_eq!(sel(&h).keys[&Prop::Scale].len(), 1);
    shot(&mut h, "04-gambar");
    click(&mut h, "Audio");
    shot(&mut h, "05-audio");
    click(&mut h, "Kecepatan");
    click(&mut h, "Speed ramp");
    assert!(matches!(sel(&h).speed, Speed::Ramp(_)));
    let g = h.get_by_label("Kurva kecepatan").rect();
    let before = sel(&h).speed;
    drag(&mut h, g.center() + vec2(0.0, 30.0), g.center() - vec2(0.0, 30.0));
    assert_ne!(sel(&h).speed, before);
    shot(&mut h, "06-tempo");
    click(&mut h, "Tetap");
    click(&mut h, "Penyesuaian");
    shot(&mut h, "07-warna");
    click(&mut h, "Video");
    click(&mut h, "Masker");
    click(&mut h, "Elips");
    assert!(sel(&h).mask.is_some());
    shot(&mut h, "08-efek");
    // Transisi pada klip kedua.
    click(&mut h, "Tab Transisi");
    click(&mut h, TransitionKind::ALL[0].label());
    assert!(sel(&h).transition.is_some());
    shot(&mut h, "09-transisi");
    // Teks.
    h.state_mut().seek(ticks(1.0));
    click(&mut h, "Tab Teks");
    click(&mut h, "Judul besar");
    assert_eq!(sel(&h).text().unwrap().text, "Judul");
    h.get_by_label("Isi teks").focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.step();
    h.get_by_label("Isi teks").type_text("Halo Dunia");
    h.run_steps(3);
    assert_eq!(sel(&h).text().unwrap().text, "Halo Dunia");
    shot(&mut h, "10-teks");
    // Tarik teks di pratinjau.
    let r = h.get_by_label("Pratinjau").rect();
    let x = sel(&h).transform.x;
    drag(&mut h, r.center(), r.center() + vec2(r.width() * 0.12, 60.0));
    assert!(sel(&h).transform.x > x + 0.05, "{}", sel(&h).transform.x);
    // Tanpa pilihan: pengaturan kanvas.
    key(&mut h, Modifiers::NONE, Key::Escape);
    click_part(&mut h, "9:16");
    assert_eq!(h.state().p.ratio, Ratio::Tall);
    shot(&mut h, "11-kanvas-tegak");
    // Subtitle: isi contoh, sunting, lalu cek panel.
    click(&mut h, "Tab Subtitle");
    shot(&mut h, "12-subtitle");
    click(&mut h, ic::GEAR);
    shot(&mut h, "13-pengaturan");
    reach(&mut h, "Lisensi komponen");
    shot(&mut h, "14-lisensi");
    click(&mut h, "Tutup");
}

#[test]
fn ekspor_dari_dialog() {
    let d = fresh("ekspor");
    let mut h = start(&d);
    let v = sync_clip(320, 180, 30, 3);
    let n = v.file_name().unwrap().to_string_lossy().into_owned();
    h.state_mut().settings.export_dir = d.to_string_lossy().into_owned();
    project_with(&mut h, &[v]);
    click(&mut h, &format!("Tambahkan {n}"));
    click(&mut h, &format!("{} Ekspor", ic::EXPORT));
    shot(&mut h, "15-ekspor");
    click(&mut h, "720p");
    assert_eq!(h.state().export.kbps, cancut::export::recommended_kbps(720, 30, cancut::export::Codec::H264));
    let out = h.state().export.path.clone();
    click(&mut h, "Mulai ekspor");
    until(&mut h, "ekspor selesai", |h| !h.state().export.running());
    shot(&mut h, "16-ekspor-selesai");
    let j = info(&out);
    assert_eq!((j["streams"][0]["width"].as_i64(), j["streams"][0]["height"].as_i64()), (Some(1280), Some(720)));
    assert!(h.query_by_label("Buka folder").is_some());
}

#[test]
fn pulih_setelah_crash() {
    let d = fresh("crash");
    let mut h = start(&d);
    let v = sync_clip(320, 180, 30, 3);
    let n = v.file_name().unwrap().to_string_lossy().into_owned();
    project_with(&mut h, &[v]);
    click(&mut h, &format!("Tambahkan {n}"));
    let id = h.state().p.id.clone();
    let rev = h.state().p.clone();
    // Tunggu simpan otomatis, lalu buang program tanpa penutupan normal.
    let f = cancut::store::project_path(&d.join("data"), &id);
    until(&mut h, "simpan otomatis", |_| cancut::store::load_file(&f).is_ok_and(|p| p.clips().count() == 1));
    drop(h);
    // Penanda sesi milik proses yang masih hidup tidak dianggap crash; tirukan proses mati.
    let mark: Vec<_> = walk(&d.join("data")).into_iter().filter(|p| p.to_string_lossy().contains("sessions")).collect();
    assert!(!mark.is_empty(), "{:?}", walk(&d.join("data")));
    let mut h = start(&d);
    shot(&mut h, "17-pemulihan");
    click(&mut h, "Pulihkan");
    assert_eq!(h.state().p.clips().count(), 1);
    assert_eq!(*h.state().p, *rev);
}
fn walk(d: &std::path::Path) -> Vec<PathBuf> {
    std::fs::read_dir(d).into_iter().flatten().flatten().flat_map(|e| if e.path().is_dir() { walk(&e.path()) } else { vec![e.path()] }).collect()
}

#[test]
fn panel_agent_sampai_selesai() {
    use std::io::{BufRead, BufReader, Read, Write};
    let d = fresh("agent");
    let mut h = start(&d);
    let v = sync_clip(320, 180, 30, 3);
    project_with(&mut h, &[v]);
    let m = h.state().p.media[0].id;
    let replies = [
        r#"{"title":"Pembuka toko","script":"Adegan 1: suasana.\nAdegan 2: judul muncul.","steps":["Taruh klip utama","Tambah judul di awal"],"duration":3,"notes":"Musik bisa ditambahkan nanti."}"#.to_string(),
        format!(r#"{{"say":"Klip dan judul dipasang.","commands":[{{"cmd":"add_clip","media":{m},"start":0,"in":0,"out":3}},{{"cmd":"add_text","text":"Buka Hari Ini","start":0,"duration":2}}],"done":true}}"#),
    ];
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for (i, s) in l.incoming().enumerate() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut len = 0;
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
            }
            r.read_exact(&mut vec![0; len]).unwrap();
            let text = replies.get(i).cloned().unwrap_or(r#"{"say":"selesai","commands":[],"done":true}"#.into());
            let b = serde_json::json!({"choices":[{"message":{"role":"assistant","content":text}}],"usage":{"prompt_tokens":900,"completion_tokens":120}}).to_string();
            write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).unwrap();
        }
    });
    {
        let s = &mut h.state_mut().settings;
        s.provider = "local".into();
        s.local_url = url;
        s.models.insert("local".into(), "model-uji".into());
    }
    click(&mut h, "Tab Agent AI");
    h.get_by_role_and_label(Role::TextInput, "Ide video").focus();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Ide video").type_text("Video pembuka untuk toko kue, 3 detik");
    h.run_steps(3);
    click(&mut h, "Cuplikan gambar kecil");
    shot(&mut h, "18-agent-ide");
    click(&mut h, "Buat naskah dan rencana");
    // Izin wajib ditanyakan dulu.
    shot(&mut h, "19-agent-izin");
    assert!(!h.state().agent.busy());
    click(&mut h, "Izinkan dan lanjut");
    until(&mut h, "rencana", |h| h.query_by_label("Setujui dan kerjakan").is_some());
    assert_eq!(h.state().p.clips().count(), 0);
    shot(&mut h, "20-agent-rencana");
    click(&mut h, "Setujui dan kerjakan");
    until(&mut h, "agent selesai", |h| matches!(h.state().agent.phase(), cancut::agent::Phase::Done(_) | cancut::agent::Phase::Failed(_)));
    assert_eq!(h.state().p.clips().count(), 2);
    shot(&mut h, "21-agent-selesai");
    click_part(&mut h, "Urungkan semua hasil agent");
    assert_eq!(h.state().p.clips().count(), 0);
    let _ = Command::Rename { name: String::new() };
}

#[test]
fn lacak_pipet_dan_subtitle_lewat_layar() {
    let d = fresh("efek");
    let mut h = start(&d);
    h.state_mut().settings.language = "en".into();
    let hijau = color_clip("0x804020", 640, 360, 2.0);
    let suara = speech_wav();
    project_with(&mut h, &[moving_box(), hijau.clone(), suara]);
    click(&mut h, "Tambahkan objek.mp4");
    // Lacak: tarik kotak di sekitar objek pada detik 1.
    h.state_mut().seek(ticks(1.0));
    h.step();
    open(&mut h, "Pelacakan");
    reach(&mut h, "Lacak objek");
    let r = h.get_by_label("Pratinjau").rect();
    // Kanvas 16:9 berada di tengah panel; cari dari ukuran panel.
    let pos = |t: f64| ((480.0 + 250.0 * (t * 1.6).sin()) / 960.0, (270.0 + 120.0 * (t * 1.6).cos()) / 540.0);
    let (x, y) = pos(1.0);
    let at = |dx: f64, dy: f64| Pos2::new(r.left() + r.width() * (x + dx) as f32, r.top() + r.height() * (y + dy) as f32);
    drag(&mut h, at(-0.06, -0.11), at(0.06, 0.11));
    until(&mut h, "pelacakan", |h| h.state().p.clips().any(|c| !c.trackers.is_empty()));
    let c = h.state().p.clips().next().unwrap().clone();
    let worst = c.trackers[0].samples.iter().map(|s| { let (x, y) = pos(secs(s.t)); ((s.x as f64 - x) * 960.0).hypot((s.y as f64 - y) * 540.0) }).fold(0.0, f64::max);
    println!("  galat lacak lewat layar: {worst:.2} px dari 960");
    assert!(worst < 12.0);
    reach(&mut h, "Tempel teks");
    assert!(h.state().p.clip(h.state().selection[0]).unwrap().follow.is_some());
    shot(&mut h, "22-lacak");
    // Pipet: klik gambar hijau.
    let n = hijau.file_name().unwrap().to_string_lossy().into_owned();
    click(&mut h, "Tab Media");
    click(&mut h, &format!("Tambahkan {n}"));
    let id = h.state().selection[0];
    let t = h.state().p.clip(id).unwrap().start + ticks(0.5);
    h.state_mut().seek(t);
    h.step();
    click(&mut h, "Potong latar");
    reach(&mut h, "Hapus satu warna (layar hijau)");
    reach(&mut h, "Ambil dari gambar");
    h.get_by_label("Pratinjau").click();
    h.run_steps(3);
    let k = h.state().p.clip(id).unwrap().chroma.unwrap().color;
    assert!(near([k[0] as i32, k[1] as i32, k[2] as i32], [128, 64, 32], 6), "{k:?}");
    // Subtitle otomatis dari klip suara terpilih.
    click(&mut h, "Tambahkan ucapan.wav");
    click(&mut h, "Tab Subtitle");
    click(&mut h, "Buat subtitle untuk 1 klip terpilih");
    until(&mut h, "subtitle", |h| h.state().p.clips().any(|c| c.text().is_some_and(|t| t.subtitle)));
    let all = cancut::ui::srt(&h.state().p).to_lowercase();
    assert!(all.contains("hello world") && all.contains("video editing test"), "{all}");
    let s = h.state().p.clips().find(|c| c.text().is_some_and(|t| t.subtitle)).unwrap().start;
    h.state_mut().seek(s + ticks(0.2));
    shot(&mut h, "23-subtitle");
}

#[test]
fn kartu_efek_filter_stiker_dan_lapisan() {
    let d = fresh("kartu");
    let mut h = start(&d);
    let v = sync_clip(640, 360, 30, 6);
    let n = v.file_name().unwrap().to_string_lossy().into_owned();
    project_with(&mut h, std::slice::from_ref(&v));
    click(&mut h, &format!("Tambahkan {n}"));
    click_part(&mut h, "Paskan");
    let id = h.state().selection[0];
    let sel = |h: &H| h.state().p.clip(h.state().selection[0]).unwrap().clone();
    // Efek ke klip terpilih: klik memasang, klik lagi melepas.
    click(&mut h, "Tab Efek");
    shot(&mut h, "30-efek");
    click(&mut h, "Pisah warna");
    assert_eq!(sel(&h).fx.iter().map(|f| f.kind).collect::<Vec<_>>(), [FxKind::RgbSplit]);
    shot(&mut h, "31-efek-terpasang");
    click(&mut h, "Hapus efek Pisah warna");
    assert!(sel(&h).fx.is_empty());
    // Filter dengan kelompok.
    click(&mut h, "Tab Filter");
    click(&mut h, "Bagian Sinema");
    click(&mut h, "Biru malam");
    assert_eq!(sel(&h).filter.unwrap().name, "biru_malam");
    shot(&mut h, "32-filter");
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(h.state().p.clip(id).unwrap().filter.is_none());
    // Tanpa pilihan: filter menjadi lapisan penyesuaian di garis putar.
    key(&mut h, Modifiers::NONE, Key::Escape);
    h.state_mut().seek(ticks(1.0));
    h.step();
    click(&mut h, "Drama");
    assert_eq!((sel(&h).content, sel(&h).start), (Content::Adjust, ticks(1.0)));
    // Tarik kartu transisi dari panel ke klip di timeline.
    click(&mut h, "Tab Transisi");
    click(&mut h, "Bagian Bentuk");
    let from = h.get_by_label("Lingkaran").rect().center() - vec2(0.0, 10.0);
    let to = h.get_by_label(&format!("Klip {n}")).rect().center();
    drag(&mut h, from, to);
    assert_eq!(h.state().p.clip(id).unwrap().transition.map(|t| t.kind), Some(TransitionKind::Circle));
    // Stiker dan teks bergaya.
    click(&mut h, "Tab Stiker");
    click(&mut h, "Bagian Bentuk");
    click(&mut h, "Bintang");
    assert!(sel(&h).text().is_some_and(|t| t.font == "Phosphor-Fill"));
    shot(&mut h, "33-stiker");
    click(&mut h, "Tab Teks");
    click(&mut h, "Bagian Neon");
    let undo = h.state().editor.lock().unwrap().undo_depth();
    click(&mut h, "Lampu berkedip");
    assert!(sel(&h).anim_in.is_some() && sel(&h).text().unwrap().glow.is_some());
    assert_eq!(h.state().editor.lock().unwrap().undo_depth(), undo + 1, "teks beranimasi harus satu langkah undo");
    h.state_mut().seek(ticks(2.6));
    shot(&mut h, "34-teks-neon");
    // Animasi klip.
    click(&mut h, "Animasi");
    click(&mut h, "Berulang");
    click(&mut h, "Denyut");
    assert_eq!(sel(&h).anim_loop.unwrap().kind, AnimKind::Pulse);
    shot(&mut h, "35-animasi");
}

/// Issue #16: timeline yang diperbesar bisa digeser dengan menarik bilah di bawahnya, tanpa zoom out.
#[test]
fn timeline_digeser_dengan_bilah() {
    let d = fresh("bilah-geser");
    let mut h = start(&d);
    let v = sync_clip(640, 360, 30, 6);
    let img = dir("media").join("uji-geser.png");
    ff(&["-f", "lavfi", "-i", "testsrc2=s=600x800:d=1", "-frames:v", "1"], &img);
    let n = v.file_name().unwrap().to_string_lossy().into_owned();
    project_with(&mut h, &[v, img]);
    click(&mut h, &format!("Tambahkan {n}"));
    click(&mut h, "Tambahkan uji-geser.png");
    click_part(&mut h, "Paskan");
    let (first, last) = (format!("Klip {n}"), "Klip uji-geser.png");
    let bar = "Geser timeline";
    assert!(h.query_by_label(bar).is_none(), "seluruh proyek sudah terlihat, tidak ada yang perlu digeser");
    h.state_mut().seek(0);
    for _ in 0..8 {
        click(&mut h, "Perbesar");
    }
    assert!(h.query_by_label(&first).is_some() && h.query_by_label(last).is_none());
    let (at, before) = (h.state().playhead, starts(&h));
    let r = h.get_by_label(bar).rect();
    // Tarik pegangannya ke ujung kanan, lalu kembali ke kiri.
    drag(&mut h, Pos2::new(r.left() + 6.0, r.center().y), Pos2::new(r.right() + 80.0, r.center().y));
    assert!(h.query_by_label(&first).is_none() && h.query_by_label(last).is_some(), "akhir proyek harus terlihat");
    shot(&mut h, "46-bilah-geser");
    drag(&mut h, Pos2::new(r.right() - 6.0, r.center().y), Pos2::new(r.left() - 80.0, r.center().y));
    assert!(h.query_by_label(&first).is_some() && h.query_by_label(last).is_none(), "awal proyek harus terlihat lagi");
    // Klik di luar pegangan langsung melompat ke sana.
    let q = Pos2::new(r.right() - 4.0, r.center().y);
    drag(&mut h, q, q);
    assert!(h.query_by_label(&first).is_none() && h.query_by_label(last).is_some());
    // Hanya tampilan yang bergeser.
    assert_eq!((h.state().playhead, starts(&h)), (at, before));
}

#[test]
fn hsl_kurva_roda_suara_dan_alat_timeline() {
    let d = fresh("lanjutan");
    let mut h = start(&d);
    let v = sync_clip(640, 360, 30, 6);
    let n = v.file_name().unwrap().to_string_lossy().into_owned();
    project_with(&mut h, std::slice::from_ref(&v));
    click(&mut h, &format!("Tambahkan {n}"));
    click_part(&mut h, "Paskan");
    let id = h.state().selection[0];
    let clip = |h: &H| h.state().p.clip(id).unwrap().clone();
    click(&mut h, "Penyesuaian");
    reach(&mut h, "Otomatis");
    assert_ne!(clip(&h).color, ColorAdj::default());
    click(&mut h, "HSL");
    click(&mut h, "Rona Biru");
    let r = h.get_by_role_and_label(Role::Slider, "Pekat").rect();
    drag(&mut h, Pos2::new(r.left() + 20.0, r.center().y), Pos2::new(r.left() + 6.0, r.center().y));
    assert!(clip(&h).grade.unwrap().hsl[5][1] < -0.5);
    shot(&mut h, "40-hsl");
    click(&mut h, "Kurva");
    let r = h.get_by_label("Kurva warna").rect();
    drag(&mut h, r.center(), r.center() - vec2(0.0, 40.0));
    let k = clip(&h).grade.unwrap().curves[0].clone();
    assert!(k.len() == 3 && k[1][1] > 0.6, "{k:?}");
    shot(&mut h, "41-kurva");
    click(&mut h, "Roda warna");
    let r = h.get_by_label("Roda Gelap").rect();
    drag(&mut h, r.center(), r.center() + vec2(20.0, 0.0));
    assert!(clip(&h).grade.unwrap().wheels[0][0] > 0.3);
    shot(&mut h, "42-roda");
    click(&mut h, "Audio");
    click(&mut h, "Pengubah suara");
    click(&mut h, "Robot");
    assert_eq!(clip(&h).sound.voice, Voice::Robot);
    shot(&mut h, "43-suara");
    // Penanda, gambar diam, cermin, putar 90 derajat, putar mundur.
    h.state_mut().seek(ticks(2.0));
    h.step();
    key(&mut h, Modifiers::NONE, Key::M);
    assert_eq!(h.state().p.markers, [ticks(2.0)]);
    click(&mut h, "Cerminkan");
    click(&mut h, "Putar 90 derajat");
    assert!(clip(&h).transform.flip_h && clip(&h).transform.rotation == 90.0);
    click(&mut h, "Putar 90 derajat");
    click(&mut h, "Putar 90 derajat");
    click(&mut h, "Putar 90 derajat");
    assert_eq!(clip(&h).transform.rotation, 0.0);
    click(&mut h, "Putar mundur");
    until(&mut h, "putar mundur", |h| h.state().p.media.len() == 2);
    assert!(h.state().p.media[1].name.contains("dibalik") && (secs(clip(&h).duration()) - 6.0).abs() < 0.05);
    click(&mut h, "Gambar diam");
    until(&mut h, "gambar diam", |h| h.state().p.media.len() == 3);
    assert_eq!(starts(&h).len(), 3);
    assert!((secs(h.state().p.duration()) - 9.0).abs() < 0.1);
    shot(&mut h, "44-alat-timeline");
    // Simpan satu gambar.
    let f = d.join("gambar.png");
    h.state_mut().seek(ticks(3.0));
    h.state_mut().save_still_to(f.clone());
    until(&mut h, "simpan gambar", |_| image::image_dimensions(&f).is_ok());
    assert_eq!(image::image_dimensions(&f).unwrap(), (1920, 1080));
    // Layar penuh dan kembali.
    click(&mut h, "Layar penuh");
    assert!(h.query_by_label("Tab Media").is_none());
    shot(&mut h, "45-layar-penuh");
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.query_by_label("Tab Media").is_some());
    // Magnet track utama: menghapus otomatis merapatkan.
    click(&mut h, "Magnet track utama");
    let first = h.state().p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().clips[0].id;
    h.state_mut().selection = vec![first];
    key(&mut h, Modifiers::NONE, Key::Delete);
    let s = starts(&h);
    assert!(s.len() == 2 && s[0].0 == 0.0, "{s:?}");
}

/// Server AI tiruan yang menjawab satu permintaan dengan teks tetap.
fn fake_ai(text: &'static str) -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut len = 0;
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
            }
            r.read_exact(&mut vec![0; len]).unwrap();
            let b = serde_json::json!({"choices":[{"message":{"role":"assistant","content":text}}]}).to_string();
            write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).unwrap();
        }
    });
    url
}

#[test]
fn subtitle_gaya_terjemah_suara_dan_edit_teks() {
    let d = fresh("subtitle");
    let mut h = start(&d);
    {
        let s = &mut h.state_mut().settings;
        s.language = "en".into();
        s.provider = "local".into();
        s.local_url = fake_ai(r#"["Halo dunia.", "Ini uji sunting video."]"#);
        s.models.insert("local".into(), "model-uji".into());
    }
    project_with(&mut h, &[speech_wav()]);
    let items = [(0.2, 1.4, "Hello world."), (1.8, 3.4, "This is a video editing test.")].map(|(start, end, t)| cancut::commands::SubtitleItem { start, end, text: t.into() });
    h.state_mut().run(Command::AddSubtitles { items: items.to_vec(), style: Default::default() });
    let texts = |h: &H| {
        let mut v: Vec<_> = h.state().p.clips().filter(|c| c.text().is_some_and(|t| t.subtitle)).map(|c| (c.start, c.text().unwrap().text.clone())).collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect::<Vec<_>>()
    };
    click(&mut h, "Tab Subtitle");
    click(&mut h, "Bagian Gaya kata");
    click(&mut h, "Subtitle sorot kata");
    assert!(h.state().p.clips().filter_map(|c| c.text()).all(|t| t.highlight.is_some()));
    h.state_mut().seek(ticks(2.4));
    shot(&mut h, "50-gaya-subtitle");
    // Terjemahan: izin dulu, baru dikirim.
    click(&mut h, "Bagian Terjemahan");
    click(&mut h, "Tampilkan dua bahasa");
    click(&mut h, "Terjemahkan subtitle");
    shot(&mut h, "51-izin-terjemah");
    assert_eq!(texts(&h)[0], "Hello world.");
    click(&mut h, "Izinkan dan terjemahkan");
    until(&mut h, "terjemahan", |h| texts(h)[0].contains("Halo"));
    assert_eq!(texts(&h), ["Hello world.\nHalo dunia.", "This is a video editing test.\nIni uji sunting video."]);
    // Bacakan semua subtitle: satu klip suara per baris, satu langkah undo.
    click(&mut h, "Bagian Daftar");
    let undo = h.state().editor.lock().unwrap().undo_depth();
    click(&mut h, "Bacakan");
    until(&mut h, "suara buatan", |h| h.state().p.tracks.iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.clips.len()).sum::<usize>() == 2);
    assert_eq!(h.state().editor.lock().unwrap().undo_depth(), undo + 1);
    shot(&mut h, "52-daftar-subtitle");
    key(&mut h, Modifiers::COMMAND, Key::Z);
    // Edit lewat teks: coret kalimat pertama, klip ikut terpotong.
    click(&mut h, "Tab Media");
    click(&mut h, "Tambahkan ucapan.wav");
    let long = h.state().p.clip(h.state().selection[0]).unwrap().duration();
    click(&mut h, "Tab Subtitle");
    click(&mut h, "Bagian Edit lewat teks");
    click(&mut h, "Tulis ucapan di klip ini");
    let line = || egui_kittest::kittest::by().role(Role::Button).label_contains("Coret ");
    until(&mut h, "transkrip", |h| h.query_all(line()).count() > 0);
    h.query_all(line()).next().unwrap().click();
    h.run_steps(3);
    shot(&mut h, "53-edit-lewat-teks");
    click(&mut h, "Buang 1 bagian yang dicoret");
    let total: i64 = h.state().p.tracks.iter().filter(|t| t.kind == TrackKind::Audio).flat_map(|t| &t.clips).map(|c| c.duration()).sum();
    assert!(total < long - ticks(0.4), "{} -> {}", secs(long), secs(total));
    // Tab audio.
    click(&mut h, "Tab Audio");
    click(&mut h, "Bagian Teks jadi suara");
    shot(&mut h, "54-teks-jadi-suara");
}

#[test]
fn rekaman_disimpan_dengan_benar() {
    // Tanpa menyalakan mikrofon: sampel mono 44,1 kHz buatan.
    let v: Vec<f32> = (0..44_100 * 2).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin() * 0.3).collect();
    let m = cancut::record::save(&dir("rekaman"), &v, 44_100, 1).unwrap();
    assert!((secs(m.duration) - 2.0).abs() < 0.03 && m.kind == MediaKind::Audio);
    assert!(cancut::record::save(&dir("rekaman"), &v[..100], 44_100, 1).is_err());
}

#[test]
fn cari_efek_dan_gaya_kata() {
    let d = fresh("pustaka");
    let mut h = start(&d);
    project_with(&mut h, &[sync_clip(640, 360, 30, 4), color_clip("0x3060A0", 640, 360, 3.0)]);
    until(&mut h, "pustaka efek", |h| h.state().effects_ready());
    for (tab, name) in [("Tab Efek", "60-efek"), ("Tab Transisi", "61-transisi"), ("Tab Filter", "62-filter")] {
        click(&mut h, tab);
        shot(&mut h, name);
    }
    click(&mut h, "Tab Efek");
    for (part, name) in [("Bagian Tubuh", "63-tubuh"), ("Bagian Pesta", "64-pesta")] {
        reach(&mut h, part);
        shot(&mut h, name);
    }
    // Pencarian melintasi semua kategori.
    h.get_by_label("Cari").click();
    h.run_steps(2);
    h.event(Event::Text("bulu".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Kelopak").is_none());
    for _ in 0..4 {
        key(&mut h, Modifiers::NONE, Key::Backspace);
    }
    h.event(Event::Text("HUJAN".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Hujan").is_some());
    shot(&mut h, "65-cari");
    // Efek tubuh butuh video; tanpa klip terpilih muncul penjelasan, bukan lapisan kosong.
    reach(&mut h, "Bagian Tubuh");
    h.state_mut().selection.clear();
    let n = h.state().p.clips().count();
    click(&mut h, "Garis neon tubuh");
    assert_eq!(h.state().p.clips().count(), n);
    assert!(h.query_by_label_contains("butuh klip video").is_some());
    click(&mut h, "Tab Subtitle");
    click(&mut h, "Bagian Gaya kata");
    shot(&mut h, "66-gaya-kata");
    click(&mut h, ic::SUN);
    click(&mut h, "Tab Efek");
    shot(&mut h, "67-efek-terang");
}

#[test]
fn contoh_efek_memakai_pohon_yang_bergerak() {
    let d = fresh("pohon");
    let mut h = start(&d);
    project_with(&mut h, &[color_clip("0x3060A0", 640, 360, 3.0)]);
    until(&mut h, "pustaka efek", |h| h.state().effects_ready());
    // Rata-rata perubahan gambar sebuah kartu selama beberapa langkah.
    let change = |h: &mut H, label: &str| {
        let r = h.get_by_label(label).rect();
        let take = |h: &mut H| {
            let i = h.render().unwrap();
            image::imageops::crop_imm(&i, r.left() as u32 + 4, r.top() as u32 + 4, r.width() as u32 - 8, (r.width() * 0.6) as u32 - 8).to_image()
        };
        let mut old = take(h);
        let mut most = 0.0f64;
        for _ in 0..8 {
            h.run_steps(3);
            let new = take(h);
            most = most.max(old.iter().zip(new.iter()).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / old.len() as f64);
            old = new;
        }
        most
    };
    for (tab, part, labels) in [("Tab Efek", "", ["Pisah warna", "Glitch"]), ("Tab Filter", "Bagian Sinema", ["Drama", "Biru malam"]), ("Tab Transisi", "Bagian Bentuk", ["Lingkaran", "Bintang"])] {
        click(&mut h, tab);
        if !part.is_empty() {
            click(&mut h, part);
        }
        shot(&mut h, &format!("36-{}-a", &tab[4..]));
        for l in labels {
            let v = change(&mut h, l);
            println!("{l}: {v:.2}");
            assert!(v > 0.5, "{l} harus bergerak: {v}");
        }
        h.run_steps(5);
        shot(&mut h, &format!("36-{}-b", &tab[4..]));
    }
    // Biaya tiap gambar layar selama semua kartu bergerak.
    let mut t: Vec<f32> = (0..60).map(|_| { let t = Instant::now(); h.step(); t.elapsed().as_secs_f32() * 1000.0 }).collect();
    t.sort_by(f32::total_cmp);
    println!("langkah: tengah {:.1} ms, terlama {:.1} ms", t[30], t[59]);
    click(&mut h, "Tab Efek");
    for part in ["Gerak", "Retro", "Alam", "Layar bagi"] {
        reach(&mut h, &format!("Bagian {part}"));
        shot(&mut h, &format!("37-{part}"));
    }
    click(&mut h, "Tab Transisi");
    // Dimatikan di pengaturan: diam, dan bergerak lagi hanya saat disorot.
    h.state_mut().settings.moving_cards = false;
    h.run_steps(4);
    assert!(change(&mut h, "Bintang") < 0.05);
    h.hover_at(h.get_by_label("Bintang").rect().center());
    h.run_steps(2);
    assert!(change(&mut h, "Bintang") > 0.5);
    h.hover_at(vec2(700.0, 5.0).to_pos2());
    h.state_mut().settings.moving_cards = true;
    h.run_steps(4);
    // Selama video diputar kartu berhenti supaya pratinjau lancar.
    let n = color_clip("0x3060A0", 640, 360, 3.0).file_name().unwrap().to_string_lossy().into_owned();
    click(&mut h, "Tab Media");
    click(&mut h, &format!("Tambahkan {n}"));
    click(&mut h, "Tab Transisi");
    click(&mut h, "Bagian Bentuk");
    h.state_mut().seek(0);
    key(&mut h, Modifiers::NONE, Key::Space);
    h.run_steps(2);
    assert!(h.state().playhead > 0, "video harus sedang diputar");
    assert!(change(&mut h, "Bintang") < 0.05);
    key(&mut h, Modifiers::NONE, Key::Space);
    click(&mut h, "Animasi");
    shot(&mut h, "38-animasi-klip");
}

#[test]
fn pembaruan_ditawarkan_dan_bisa_ditunda() {
    let d = fresh("pembaruan");
    let data = vec![9u8; 50_000];
    let r = cancut::update::Release { version: "9.8.7".into(), file: format!("CanCut-Setup-9.8.7.{}", if cfg!(target_os = "macos") { "dmg" } else { "exe" }), size: data.len() as u64, sha256: cancut::update::hex(&<sha2::Sha256 as sha2::Digest>::digest(&data)), notes: "- Efek baru\n- Perbaikan".into() };
    let src = d.join("rilis");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::create_dir_all(d.join("data")).unwrap();
    std::fs::write(src.join(&r.file), &data).unwrap();
    // Tanpa alamat: tidak melakukan apa pun, dan pengaturannya menjelaskan.
    let mut h = start(&d);
    click_part(&mut h, "Pengaturan");
    assert!(h.query_by_label_contains("Belum aktif").is_some());
    shot(&mut h, "70-pembaruan-kosong");
    // Jendela terkecil: tombol Tutup tetap terlihat.
    h.set_size(vec2(1040.0, 640.0));
    h.run_steps(4);
    assert!(h.get_by_label("Tutup").rect().bottom() < 640.0);
    shot(&mut h, "70-pengaturan-kecil");
    drop(h);
    // Dengan alamat: dicek dan diunduh sendiri saat dibuka.
    let set = serde_json::json!({"update_url": src.display().to_string()});
    std::fs::write(d.join("data/settings.json"), set.to_string()).unwrap();
    std::fs::write(src.join(cancut::update::Device::HERE.list()), "rusak").unwrap();
    let mut h = start(&d);
    click_part(&mut h, "Pengaturan");
    until(&mut h, "galat pembaruan", |h| h.query_by_label_contains("tidak bisa dibaca").is_some());
    shot(&mut h, "71-pembaruan-gagal");
    std::fs::write(src.join(cancut::update::Device::HERE.list()), cancut::update::sign(&kunci().0, &r).unwrap()).unwrap();
    click(&mut h, "Cek sekarang");
    until(&mut h, "unduhan", |h| h.query_by_label_contains("sudah diunduh").is_some());
    assert_eq!(std::fs::read(d.join("cache/pembaruan").join(&r.file)).unwrap(), data);
    click(&mut h, "Lihat");
    assert!(h.query_by_label_contains("CanCut 9.8.7 siap dipasang").is_some());
    shot(&mut h, "72-pembaruan-siap");
    click(&mut h, "Nanti");
    assert!(h.query_by_label_contains("siap dipasang").is_none());
    // Tombolnya tetap ada di beranda dan di editor.
    assert!(h.query_by_label_contains("Versi 9.8.7 siap").is_some());
    click(&mut h, "Buat proyek");
    click_part(&mut h, "Versi 9.8.7 siap");
    assert!(h.query_by_label(if cfg!(target_os = "macos") { "Buka installer" } else { "Pasang dan buka ulang" }).is_some());
    shot(&mut h, "73-pembaruan-editor");
}

/// Tata letak HP: alat di bawah, lembar pengaturan, dan mengetik saat papan ketik memakan layar.
#[test]
fn tata_letak_hp() {
    let d = fresh("hp");
    let mut h = start_sized(&d, vec2(412.0, 860.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    shot(&mut h, "hp-1-proyek");
    project_with(&mut h, &[sync_clip(1280, 720, 30, 4)]);
    let id = h.state().p.media[0].id;
    h.state_mut().run(Command::AddClip { media: id, track: None, start: None, src_in: None, src_out: None });
    h.run_steps(3);
    if h.state().sheet.is_some() {
        click(&mut h, "Kembali ke timeline");
    }
    shot(&mut h, "hp-2-timeline");
    click(&mut h, "Tab Efek");
    shot(&mut h, "hp-3-efek");
    click(&mut h, "Tab Teks");
    click(&mut h, "Judul besar");
    assert!(h.state().sheet.is_none(), "timeline harus terlihat sesudah klip ditambah");
    // Jari menggeser klip terpilih. Saat diangkat, Android langsung menghapus posisi jarinya.
    shot(&mut h, "hp-4-judul");
    let title = |h: &H| h.state().p.clips().find(|c| matches!(c.content, Content::Text(_))).map(|c| (c.start, c.duration())).unwrap();
    let (s0, d0) = title(&h);
    let swipe = |h: &mut H, a: Pos2, b: Pos2| {
        h.event(Event::PointerMoved(a));
        h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.step();
        for i in 1..=8 {
            h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 8.0)));
            h.step();
        }
        h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.event(Event::PointerGone);
        h.run_steps(4);
    };
    let r = h.get_by_label("Klip Judul").rect();
    swipe(&mut h, r.center(), r.center() + vec2(70.0, 0.0));
    assert!(title(&h).0 > s0, "klip harus bergeser");
    let r = h.get_by_label("Klip Judul").rect();
    swipe(&mut h, Pos2::new(r.right() - 6.0, r.center().y), Pos2::new(r.right() - 46.0, r.center().y));
    assert!(title(&h).1 < d0, "ujung klip harus terpotong");
    click(&mut h, "Atur klip");
    // Papan ketik muncul: layar tinggal separuh.
    h.set_size(vec2(412.0, 520.0));
    h.run_steps(3);
    let text = |h: &H| h.state().p.clips().find_map(|c| if let Content::Text(t) = &c.content { Some(t.text.clone()) } else { None }).unwrap();
    let before = text(&h);
    h.get_by_role_and_label(Role::TextInput, "Isi teks").click();
    h.run_steps(4);
    h.event(Event::Text("Liburan ".into()));
    h.run_steps(4);
    key(&mut h, Modifiers::NONE, Key::Backspace);
    shot(&mut h, "hp-5-ketik");
    let now = text(&h);
    assert!(now.contains("Liburan") && now.len() == before.len() + 7, "{before} menjadi {now}");
    h.set_size(vec2(860.0, 400.0));
    h.run_steps(4);
    shot(&mut h, "hp-6-mendatar");
}

fn google_account(g: &google::Google, by_code: bool) -> Account {
    let mut a = Account::with(Server::at(&g.url), "", move |u| {
        let u = u.to_string();
        if !by_code {
            std::thread::spawn(move || google::Google::browser(&u));
        }
        Ok(())
    });
    a.by_code = by_code;
    a.set_builtin(Client { id: google::ID.into(), secret: google::SECRET.into() });
    a
}
fn wait_label(h: &mut H, part: &str) {
    let p = part.to_string();
    until(h, part, move |h| h.query_all_by_label_contains(&p).next().is_some());
}

/// Komputer: masuk, unggah, lalu HP dengan akun yang sama mengunduh dan membuka proyeknya.
#[test]
fn akun_google_dan_cloud() {
    let g = google::Google::start();
    let d = fresh("awan");
    let mut h = start_sized(&d.join("komputer"), vec2(1360.0, 820.0), google_account(&g, false));
    shot(&mut h, "80-beranda-kosong");
    // Tanpa akun, semuanya tetap bisa dipakai.
    project_with(&mut h, &[sync_clip(1280, 720, 30, 4)]);
    let id = h.state().p.media[0].id;
    h.state_mut().run(Command::AddClip { media: id, track: None, start: None, src_in: None, src_out: None });
    h.state_mut().run(Command::Rename { name: "Liburan".into() });
    h.run_steps(3);
    click(&mut h, &format!("Menu {}", ic::CARET_DOWN));
    click_part(&mut h, "Daftar proyek");
    let cover = d.join("komputer/data/sampul");
    until(&mut h, "sampul", |_| std::fs::read_dir(&cover).is_ok_and(|d| d.flatten().any(|f| f.path().extension().is_some_and(|x| x == "jpg"))));
    shot(&mut h, "81-beranda-sampul");
    // Mengunggah tanpa akun membuka dialog masuk.
    click(&mut h, "Unggah ke cloud");
    assert!(h.query_by_label("Masuk ke CanCut").is_some());
    shot(&mut h, "82-masuk");
    assert_eq!(g.lock().requests.len(), 0, "tidak ada yang dikirim sebelum pengguna masuk");
    click(&mut h, "Lanjutkan dengan Google");
    wait_label(&mut h, "Cloud masih kosong");
    assert!(h.query_by_label("Akun uji@contoh.id").is_some());
    click(&mut h, "Rak Beranda");
    click(&mut h, "Unggah ke cloud");
    until(&mut h, "unggahan", |_| !g.names("proyek-").is_empty());
    click(&mut h, "Rak Cloud");
    wait_label(&mut h, "Hapus dari cloud");
    until(&mut h, "sampul cloud", |_| std::fs::read_dir(d.join("komputer/data/sampul-awan")).is_ok_and(|d| d.count() > 0));
    shot(&mut h, "83-cloud");

    // HP: aplikasi dan datanya sendiri, akun yang sama, masuk dengan kode.
    let mut hp = start_sized(&d.join("hp"), vec2(412.0, 860.0), google_account(&g, true));
    shot(&mut hp, "84-hp-beranda");
    click(&mut hp, "Rak Saya");
    shot(&mut hp, "85-hp-saya");
    g.lock().waits = 100_000;
    click(&mut hp, "Masuk ke akun");
    click(&mut hp, "Lanjutkan dengan Google");
    wait_label(&mut hp, "GQVQ-JKEC");
    shot(&mut hp, "86-hp-kode");
    click(&mut hp, "Salin kode dan buka Google");
    g.lock().waits = 0;
    wait_label(&mut hp, "Liburan");
    shot(&mut hp, "87-hp-cloud");
    click(&mut hp, ic::CLOUD_ARROW_DOWN);
    wait_label(&mut hp, "Menu Liburan");
    shot(&mut hp, "88-hp-terunduh");
    click(&mut hp, "Proyek Liburan");
    assert!(hp.state().in_project);
    assert_eq!(hp.state().p.clips().count(), 1);
    assert!(std::path::Path::new(&hp.state().p.media[0].path).starts_with(d.join("hp")));
    shot(&mut hp, "89-hp-diedit");
    // Unggah otomatis baru berjalan setelah dinyalakan sendiri.
    let version = || g.lock().files.values().find(|f| f.name.starts_with("proyek-")).unwrap().modified.clone();
    let before = version();
    hp.state_mut().run(Command::Rename { name: "Liburan HP".into() });
    hp.run_steps(3);
    click(&mut hp, "Daftar proyek");
    std::thread::sleep(Duration::from_millis(300));
    hp.run_steps(5);
    assert_eq!(version(), before);
    click(&mut hp, "Rak Cloud");
    until(&mut hp, "daftar", |h| h.query_by_label_contains("Unggah otomatis").is_some());
    click(&mut hp, "Unggah otomatis setiap proyek ditutup");
    click(&mut hp, "Rak Edit");
    shot(&mut hp, "89b-hp-awal-isi");
    click(&mut hp, "Buka Liburan HP");
    click(&mut hp, "Daftar proyek");
    until(&mut hp, "unggah otomatis", |_| g.lock().files.values().any(|f| f.about.contains("Liburan HP")));
    // Komputer mendapat versi HP dan tetap punya datanya sendiri.
    click_part(&mut h, "Muat ulang");
    wait_label(&mut h, "Liburan HP");
    click(&mut h, "Unduh");
    wait_label(&mut h, "Menu Liburan HP");
    // Keluar: proyek lokal tetap ada, cloud tidak tersentuh.
    click(&mut h, "Akun uji@contoh.id");
    shot(&mut h, "90-akun");
    click(&mut h, "Keluar dari akun");
    assert!(h.query_by_label("Menu Liburan HP").is_some() && h.query_by_label("Masuk ke akun").is_some());
    assert_eq!(g.names("proyek-").len(), 1);
}

#[test]
fn beranda_sampah_dan_penyiapan_google() {
    let d = fresh("beranda");
    for (i, n) in ["Satu", "Dua", "Tiga", "Empat", "Lima", "Enam", "Tujuh", "Delapan"].iter().enumerate() {
        let p = Project::new(&format!("1{i}-a-0"), n);
        std::fs::create_dir_all(d.join("data/projects")).unwrap();
        std::fs::write(cancut::store::project_path(&d.join("data"), &p.id), serde_json::to_vec(&p).unwrap()).unwrap();
    }
    let mut h = start(&d);
    shot(&mut h, "91-beranda-isi");
    let r = h.get_by_role_and_label(Role::TextInput, "Nama yang dicari");
    r.click();
    h.run_steps(2);
    h.event(Event::Text("tuj".into()));
    h.run_steps(3);
    assert!(h.query_by_label("Menu Tujuh").is_some() && h.query_by_label("Menu Satu").is_none());
    click(&mut h, "Menu Tujuh");
    click_part(&mut h, "Ganti nama");
    let r = h.get_by_role_and_label(Role::TextInput, "Nama baru");
    r.click();
    h.run_steps(2);
    key(&mut h, Modifiers::COMMAND, Key::A);
    h.event(Event::Text("Tujuh belas".into()));
    h.run_steps(2);
    click(&mut h, "Simpan");
    click(&mut h, "Menu Tujuh belas");
    click_part(&mut h, "Gandakan");
    assert!(h.query_by_label("Menu Tujuh belas (salinan)").is_some());
    click(&mut h, "Menu Tujuh belas (salinan)");
    click(&mut h, &format!("{}  Hapus", ic::TRASH));
    click(&mut h, "Hapus");
    assert!(h.query_by_label("Menu Tujuh belas (salinan)").is_none());
    click(&mut h, "Rak Sampah");
    shot(&mut h, "92-sampah");
    click(&mut h, "Pulihkan");
    assert!(h.query_by_label("Sampah kosong").is_some());
    click(&mut h, "Rak Beranda");
    click(&mut h, "Menu Tujuh belas (salinan)");
    click(&mut h, &format!("{}  Hapus", ic::TRASH));
    click(&mut h, "Hapus");
    click(&mut h, "Rak Sampah");
    click(&mut h, "Kosongkan sampah");
    click(&mut h, "Hapus permanen");
    assert!(std::fs::read_dir(d.join("data/terhapus")).unwrap().next().is_none());
    // Login Google belum disiapkan pemilik CanCut: langkahnya ditampilkan, bukan galat.
    click(&mut h, "Masuk ke akun");
    assert!(h.query_by_label("Login Google belum diaktifkan").is_some() && h.query_by_label("Lanjutkan dengan Google").is_none());
    shot(&mut h, "93-penyiapan");
    let f = d.join("klien.json");
    std::fs::write(&f, r#"{"web":{}}"#).unwrap();
    h.state_mut().use_client(&f);
    h.run_steps(3);
    assert!(h.query_by_label_contains("situs web").is_some());
    std::fs::write(&f, format!(r#"{{"installed":{{"client_id":"{}","client_secret":"x"}}}}"#, google::ID)).unwrap();
    h.state_mut().use_client(&f);
    h.run_steps(3);
    // Google tidak terjangkau: pesannya jelas dan bisa dicoba lagi.
    assert!(h.query_by_label("Lanjutkan dengan Google").is_some());
}

/// Kartu di tampilan awal: file yang dipilih langsung tersusun dan panel alatnya terbuka.
#[test]
fn tampilan_awal_dan_alatnya() {
    use cancut::ui::Start;
    let d = fresh("awal");
    let v = sync_clip(640, 360, 30, 6);
    let img = dir("media").join("uji-foto-tegak.png");
    ff(&["-f", "lavfi", "-i", "testsrc2=s=600x800:d=1", "-frames:v", "1"], &img);
    let mut h = start(&d);
    shot(&mut h, "94-awal-gelap");
    // Batal memilih file tidak meninggalkan proyek kosong.
    h.state_mut().begin_with(Start::Agent, vec![]);
    h.run_steps(3);
    assert!(!h.state().in_project && h.query_by_label("Belum ada proyek").is_some());
    // Alat tanpa media langsung terbuka.
    click(&mut h, "Mulai Teks jadi suara");
    assert!(h.state().in_project);
    shot(&mut h, "95-teks-jadi-suara");
    let back = |h: &mut H| {
        click(h, &format!("Menu {}", ic::CARET_DOWN));
        click_part(h, "Daftar proyek");
        assert!(!h.state().in_project);
    };
    back(&mut h);
    // Urutan pilihan dipertahankan, dan ide untuk agent ikut terbawa tanpa langsung dikirim.
    let e = h.get_by_role_and_label(Role::TextInput, "Ide untuk Agent AI");
    e.click();
    h.run_steps(2);
    h.event(Event::Text("Buat pembuka singkat".into()));
    h.run_steps(2);
    h.state_mut().begin_with(Start::Agent, vec![img.clone(), v.clone()]);
    until(&mut h, "susunan", |h| h.state().p.clips().count() == 2);
    let first = h.state().p.clips().min_by_key(|c| c.start).unwrap().media_id().unwrap();
    assert_eq!(h.state().p.media(first).unwrap().kind, MediaKind::Image);
    shot(&mut h, "96-agent");
    back(&mut h);
    // Video vertikal mengubah kanvas; potong per adegan memakai klip pertama.
    h.state_mut().begin_with(Start::Tool(2), vec![v.clone()]);
    until(&mut h, "vertikal", |h| h.state().p.clips().count() == 1 && h.state().p.ratio == Ratio::Tall);
    shot(&mut h, "97-vertikal");
    back(&mut h);
    until(&mut h, "sampul", |_| std::fs::read_dir(d.join("data/sampul")).is_ok_and(|d| d.flatten().filter(|f| f.path().extension().is_some_and(|x| x == "jpg")).count() >= 2));
    shot(&mut h, "98-awal-isi");
    click(&mut h, "Alat berikutnya");
    assert!(h.query_by_label("Alat sebelumnya").is_some());
    click(&mut h, "Tampilkan sebagai daftar");
    click(&mut h, "Tema terang");
    h.run_steps(4);
    shot(&mut h, "99-awal-terang");
    click(&mut h, "Tampilkan sebagai kisi");
    click(&mut h, "Rak Lab AI");
    shot(&mut h, "99b-lab");
    click(&mut h, "Rak Beranda");
    h.set_size(vec2(1040.0, 640.0));
    h.run_steps(4);
    shot(&mut h, "99c-awal-kecil");

    // HP memakai data sendiri.
    let mut hp = start_sized(&d.join("hp"), vec2(412.0, 892.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    shot(&mut hp, "hp-7-awal");
    hp.state_mut().begin_with(Start::Photo, vec![img]);
    until(&mut hp, "foto", |h| h.state().p.clips().count() == 1);
    assert_eq!(hp.state().p.ratio, Ratio::Portrait);
    shot(&mut hp, "hp-8-foto");
    click(&mut hp, "Kembali ke timeline");
    click(&mut hp, "Daftar proyek");
    hp.state_mut().begin_with(Start::Tool(7), vec![v]);
    until(&mut hp, "efek", |h| h.state().p.clips().count() == 1 && h.state().p.media[0].kind == MediaKind::Video);
    shot(&mut hp, "hp-9-efek");
    click(&mut hp, "Kembali ke timeline");
    click(&mut hp, "Daftar proyek");
    for (rak, nama) in [("Rak Proyek", "hp-10-proyek"), ("Rak Lab AI", "hp-11-lab"), ("Rak Saya", "hp-12-saya"), ("Rak Edit", "hp-13-awal-isi")] {
        click(&mut hp, rak);
        shot(&mut hp, nama);
    }
    click(&mut hp, "Rak Saya");
    click(&mut hp, "Setelan aplikasi");
    // Dialognya bergeser ke tengah pada beberapa frame pertama.
    hp.run_steps(12);
    click(&mut hp, "Terang");
    click(&mut hp, "Tutup");
    click(&mut hp, "Rak Edit");
    shot(&mut hp, "hp-14-awal-terang");
    click(&mut hp, "Semua proyek");
    shot(&mut hp, "hp-15-proyek-terang");
    assert!(hp.query_all_by_label_contains("Menu ").count() >= 2);
}

/// Deretan alat bawah HP, garis putar di tengah, dan rasio seperti aplikasi asli.
#[test]
fn hp_menu_bawah_dan_rasio() {
    let d = fresh("hp-menu");
    let mut h = start_sized(&d, vec2(412.0, 892.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    click(&mut h, "Video baru");
    if h.state().sheet.is_some() {
        click(&mut h, "Kembali ke timeline");
    }
    shot(&mut h, "hp-10-kosong");
    // Tombol + menaruh klip di track utama; kanvas mengikuti klip pertama.
    h.state_mut().place_files(vec![color_clip("0x804020", 360, 640, 3.0), sync_clip(1280, 720, 30, 4)], false);
    until(&mut h, "klip masuk", |h| h.state().p.clips().count() == 2);
    assert_eq!(h.state().p.ratio, Ratio::Tall);
    assert_eq!(starts(&h), [(0.0, 3.0), (3.0, 4.0)]);
    // Overlay berdiri di atas video utama pada garis putar.
    h.state_mut().seek(ticks(1.0));
    h.state_mut().place_files(vec![color_clip("0x3060C0", 640, 360, 2.0)], true);
    until(&mut h, "overlay masuk", |h| h.state().p.clips().count() == 3);
    let p = h.state().p.clone();
    let (t, c) = p.find(h.state().selection[0]).unwrap();
    assert!(t.id != p.tracks[0].id && c.start == ticks(1.0) && c.transform.scale < 0.7);
    assert!(h.query_by_label("Tambah klip").is_some() && h.query_by_label("Tambahkan audio").is_some());
    shot(&mut h, "hp-11-overlay");
    // Alat klip menggantikan deretan utama, lalu kembali.
    for l in ["Potong", "Kecepatan", "Animasi", "Potong latar", "Gandakan"] {
        assert!(h.query_by_label(l).is_some(), "{l}");
    }
    click(&mut h, "Kecepatan");
    shot(&mut h, "hp-12-kecepatan");
    click(&mut h, "Kembali ke timeline");
    click(&mut h, "Kembali ke alat utama");
    assert!(h.state().selection.is_empty());
    // Jari menggeser timeline: garis putarnya tetap di tengah, waktunya yang berubah.
    let r = h.get_by_label("Tambah klip").rect();
    let from = Pos2::new(120.0, r.center().y + 130.0);
    let t0 = h.state().playhead;
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=8 {
        h.event(Event::PointerMoved(from - vec2(i as f32 * 10.0, 0.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: from - vec2(80.0, 0.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.event(Event::PointerGone);
    h.run_steps(4);
    assert!(h.state().playhead > t0 + TPS / 2, "{} {}", secs(t0), secs(h.state().playhead));
    // Rasio: bentuk-bentuk aslinya, dan "Asli" kembali mengikuti klip pertama.
    h.get_by_label("Rasio aspek").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Rasio aspek");
    shot(&mut h, "hp-13-rasio");
    click(&mut h, "Rasio 1:1");
    assert_eq!(h.state().p.ratio, Ratio::Square);
    click(&mut h, "Rasio Asli");
    assert!(h.state().p.follow && h.state().p.ratio == Ratio::Tall);
    click(&mut h, "Kembali ke timeline");
    // Edit memilih klip di garis putar; pilih banyak lalu layar terbagi.
    h.state_mut().seek(ticks(1.0));
    h.get_by_label("Edit").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Edit");
    assert_eq!(h.state().p.clip(h.state().selection[0]).unwrap().start, 0);
    shot(&mut h, "hp-14-edit");
    let ids: Vec<u64> = h.state().p.clips().map(|c| c.id).take(2).collect();
    h.state_mut().selection = ids;
    h.run_steps(3);
    click(&mut h, "Layar terbagi");
    shot(&mut h, "hp-15-layar");
    click(&mut h, "Layar 2 baris");
    assert_eq!(h.state().p.clips().filter(|c| c.start == 0).count(), 2);
    shot(&mut h, "hp-16-terbagi");
    click(&mut h, "Kembali ke alat utama");
    // Magnet, urungkan, cari alat, dan jalan pintas di jalur kosong.
    let on = h.state().settings.pack;
    click(&mut h, "Magnet track utama");
    assert_ne!(h.state().settings.pack, on);
    click(&mut h, "Urungkan");
    assert_eq!(h.state().p.clips().filter(|c| c.start == 0).count(), 1);
    click(&mut h, "Tambahkan audio");
    assert!(h.query_by_label("Kembali ke timeline").is_some());
    shot(&mut h, "hp-17-audio");
    click(&mut h, "Kembali ke timeline");
    click(&mut h, "Cari alat");
    h.run_steps(3);
    shot(&mut h, "hp-18-cari");
    reach(&mut h, "Alat Latar");
    assert!(h.query_by_label("Kanvas dan latar").is_some());
    shot(&mut h, "hp-19-latar");
    click(&mut h, "Kembali ke timeline");
    click(&mut h, "Buka Agent AI");
    shot(&mut h, "hp-20-ai");
    click(&mut h, "Kembali ke timeline");
    click(&mut h, "Ekspor");
    shot(&mut h, "hp-21-ekspor");
}

/// Panel baru di Windows: musik, subtitle dari file, retouch, tubuh, klip gabungan, dan ekspor tanpa gambar.
#[test]
fn panel_baru_dan_ekspor_suara() {
    let d = fresh("panel-baru");
    let mut h = start(&d);
    h.state_mut().settings.export_dir = d.to_string_lossy().into_owned();
    project_with(&mut h, &[face_png(), sync_clip(640, 360, 30, 4)]);
    click(&mut h, "Tambahkan potret.png");
    click_part(&mut h, "Tambahkan sync");
    assert!(h.query_all_by_label_contains("Bisukan").next().is_some(), "kepala track harus terlihat");
    // Musik dan efek suara.
    click(&mut h, "Tab Audio");
    click(&mut h, "Bagian Musik");
    shot(&mut h, "100-musik");
    let n = h.state().p.clips().count();
    click_part(&mut h, "Pakai ");
    until(&mut h, "musik masuk", |h| h.state().p.clips().count() > n);
    click(&mut h, "Bagian Efek suara");
    shot(&mut h, "101-efek-suara");
    click_part(&mut h, "Pakai ");
    until(&mut h, "efek masuk", |h| h.state().p.clips().count() > n + 1);
    for (i, b) in ["Cari daring", "Rekam suara", "Ketukan", "Hak cipta"].iter().enumerate() {
        click(&mut h, &format!("Bagian {b}"));
        shot(&mut h, &format!("102-audio-{i}"));
    }
    // Subtitle dari file, dicari, lalu diekspor.
    let f = d.join("uji.srt");
    std::fs::write(&f, "1\n00:00:00,500 --> 00:00:01,500\nHalo semuanya\n\n2\n00:00:02,000 --> 00:00:03,000\nselamat datang\n").unwrap();
    h.state_mut().use_captions(f);
    h.run_steps(3);
    assert_eq!(cancut::takarir::count(&h.state().p), 2);
    click(&mut h, "Tab Subtitle");
    for (i, b) in ["Daftar", "Lirik", "Rapikan ucapan", "Cari"].iter().enumerate() {
        click(&mut h, &format!("Bagian {b}"));
        if *b == "Cari" {
            h.get_by_role_and_label(Role::TextInput, "Cari ucapan").click();
            h.run_steps(2);
            h.event(Event::Text("slamat".into()));
            h.run_steps(4);
            assert!(h.query_all_by_label_contains("Buka selamat datang").next().is_some());
        }
        shot(&mut h, &format!("103-subtitle-{i}"));
    }
    click(&mut h, "Tab Teks");
    for b in ["Sepertiga bawah", "Kinetik", "Balon", "Sosial", "Momen"] {
        click(&mut h, &format!("Bagian {b}"));
        shot(&mut h, &format!("104-teks-{b}"));
    }
    // Retouch dan tubuh pada foto.
    let main = |h: &H| h.state().p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().clips.clone();
    let face = main(&h)[0].id;
    h.state_mut().selection = vec![face];
    h.state_mut().seek(ticks(1.0));
    h.run_steps(3);
    shot(&mut h, "105-sebelum");
    click(&mut h, "Retouch");
    let lib = h.state().lib.clone();
    click_part(&mut h, "Cari wajah");
    let m = h.state().p.media[0].clone();
    until(&mut h, "wajah", |_| lib.asset(&m).faces.read().unwrap().is_some());
    shot(&mut h, "105-retouch");
    click(&mut h, "Tubuh");
    shot(&mut h, "106-tubuh");
    click(&mut h, "Potong latar");
    shot(&mut h, "107-potong");
    // Klip gabungan.
    let ids: Vec<u64> = main(&h).iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), 2);
    h.state_mut().selection = ids;
    h.run_steps(2);
    click(&mut h, "Gabungkan klip");
    shot(&mut h, "108-menu-gabung");
    click_part(&mut h, "Klip gabungan");
    assert!(main(&h).iter().any(|c| matches!(c.content, Content::Group(_))));
    shot(&mut h, "109-gabungan");
    // Ekspor suara dan subtitle tanpa video.
    click(&mut h, &format!("{} Ekspor", ic::EXPORT));
    h.run_steps(6);
    click(&mut h, "Ekspor video");
    click(&mut h, "Ekspor suara");
    click(&mut h, "Ekspor subtitle");
    shot(&mut h, "110-ekspor-suara");
    let base = h.state().export.path.clone();
    click(&mut h, "Mulai ekspor");
    until(&mut h, "ekspor selesai", |h| !h.state().export.running());
    shot(&mut h, "111-selesai");
    assert!(!base.exists() && base.with_extension("mp3").exists() && base.with_extension("srt").exists());
    click(&mut h, "Tutup");
    // Konverter dari beranda.
    click(&mut h, &format!("Menu {}", ic::CARET_DOWN));
    click_part(&mut h, "Perkecil video");
    h.state_mut().convert_files(vec![sync_clip(640, 360, 30, 4)]);
    h.run_steps(3);
    shot(&mut h, "112-perkecil");
}
