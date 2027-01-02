//! Antarmuka dijalankan tanpa jendela, diklik seperti pengguna, dan dipotret.
//! Potret ada di target/tmp/ui/*.png.
mod common;
#[path = "common/google.rs"]
mod google;
#[path = "common/ai.rs"]
mod ai;
#[path = "common/gemini.rs"]
mod gemini;
#[path = "common/mcp.rs"]
mod mcp;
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

/// Layar Warna di 1920x1080 dengan 17 klip: semua panelnya tampil dan pengaturnya mengubah node terpilih.
#[test]
fn layar_warna_lengkap() {
    let d = fresh("layar-warna");
    let mut h = start_sized(&d, vec2(1920.0, 1080.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    let sumber = PathBuf::from("target/warna/contoh");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&sumber).map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default();
    v.sort();
    if v.is_empty() {
        v = (0..17).map(|i| sync_clip(320 + i * 16, 180, 30, 2)).collect();
    }
    project_with(&mut h, &v);
    let media: Vec<u64> = h.state().p.media.iter().map(|m| m.id).collect();
    for m in &media {
        h.state_mut().run(Command::AddClip { media: *m, track: None, start: None, src_in: None, src_out: None });
    }
    h.state_mut().seek(ticks(0.5));
    h.state_mut().buka_warna(true);
    until(&mut h, "scopes terisi", |h| h.state().scopes().1.is_some());
    let id = h.state().selection[0];
    for l in ["Node 01", "Roda Lift", "Roda Offset", "Kurva warna", "Grafik scopes", "Halaman Warna", "Cari pustaka", "Folder Semua media"] {
        assert!(h.query_by_label(l).is_some(), "tidak ada: {l}");
    }
    assert!(h.query_all_by_label_contains("Klip 0").count() >= 9);
    // Node kedua, lalu roda Gain mengubah node itu saja.
    click(&mut h, "Tambah node serial");
    let q = h.get_by_label("Roda Gain").rect().center();
    drag(&mut h, q, q + vec2(-20.0, -30.0));
    let g = h.state().p.clip(id).unwrap().grade.clone().unwrap();
    assert_eq!(g.primaries, Default::default(), "node pertama ikut berubah");
    let isi = cancut::simpul::isi(&g, 2).unwrap();
    assert!(isi.primaries.gain[1] > 1.02, "{:?}", isi.primaries);
    click(&mut h, "Tambah node paralel");
    let q = h.get_by_label("Kurva warna").rect().center();
    drag(&mut h, q, q + vec2(0.0, -40.0));
    let g = h.state().p.clip(id).unwrap().grade.clone().unwrap();
    assert!(cancut::simpul::semua(&g).len() == 3 && !cancut::simpul::isi(&g, 3).unwrap().curves[0].is_empty());
    until(&mut h, "gambar siap", |h| h.query_by_label_contains("Menyiapkan").is_none());
    until(&mut h, "kodek terbaca", |h| h.query_all_by_label_contains("H.26").count() == 17);
    shot(&mut h, "layar-warna");
    // Semuanya bisa diurungkan sampai bersih.
    for _ in 0..4 {
        key(&mut h, Modifiers::COMMAND, Key::Z);
    }
    assert!(h.state().p.clip(id).unwrap().grade.is_none());
    click(&mut h, "Halaman Edit");
    assert!(h.query_by_label("Roda Gain").is_none() && h.query_by_label("Tab Media").is_some());
    shot(&mut h, "kembali-ke-edit");
}

/// Tombol "Mode lanjutan" di laptop: di atas pratinjau, selalu ada, dan tidak menumpuk isi bilahnya.
#[test]
fn tombol_mode_lanjutan_di_atas_pratinjau() {
    let mut v: Vec<PathBuf> = std::fs::read_dir("target/warna/contoh").map(|d| d.map(|e| e.unwrap().path()).collect()).unwrap_or_default();
    v.sort();
    v.truncate(3);
    if v.is_empty() {
        v = vec![sync_clip(640, 360, 30, 6), sync_clip(320, 180, 30, 4)];
    }
    for (w, t) in [(1920.0, 1080.0), (1366.0, 768.0), (1040.0, 640.0)] {
        let d = fresh(&format!("mode-lanjutan-{w}"));
        let mut h = start_sized(&d, vec2(w, t), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
        assert!(h.query_by_label("Mode lanjutan").is_none(), "belum ada proyek yang terbuka");
        let di_atas = |h: &H, apa: &str| {
            let b = h.query_by_label("Mode lanjutan").unwrap_or_else(|| panic!("{w} {apa}: tombolnya tidak ada")).rect();
            let isi = [("Pemutar", "judul"), ("Meter suara", "meter"), ("Menu pemutar", "menu"), (ic::SPEAKER_SLASH, "suara mati")].map(|(l, n)| (n, h.get_by_label(l).rect()));
            for (n, r) in isi {
                assert!(!b.intersects(r), "{w} {apa}: menimpa {n}: {b:?} {r:?}");
                assert!((b.center().y - r.center().y).abs() < 6.0, "{w} {apa}: tidak sebaris dengan {n}");
            }
            assert!(b.left() > isi[0].1.right() && b.right() < isi[2].1.right() && b.width() >= 24.0, "{w} {apa}: {b:?}");
        };
        // Timeline kosong: tombolnya sudah ada dan layar Warna tetap bisa dibuka.
        click(&mut h, "Buat proyek");
        di_atas(&h, "kosong");
        click(&mut h, "Mode lanjutan");
        shot(&mut h, &format!("warna-kosong-{w}"));
        assert!(h.query_by_label("Halaman Warna").is_some());
        click(&mut h, "Halaman Edit");
        assert!(h.query_by_label("Halaman Warna").is_none());
        for f in &v {
            let n = h.state().p.media.len();
            h.state_mut().import(vec![f.clone()]);
            until(&mut h, "impor", |h| h.state().p.media.len() == n + 1);
        }
        let (lib, p) = (h.state().lib.clone(), h.state().p.clone());
        wait(&lib, &p);
        for m in &p.media {
            lib.wait_proxy(&lib.asset(m), &Default::default()).unwrap();
            h.state_mut().run(Command::AddClip { media: m.id, track: None, start: None, src_in: None, src_out: None });
        }
        let id = h.state().p.clips().next().unwrap().id;
        h.state_mut().selection = vec![];
        h.state_mut().seek(ticks(0.5));
        h.run_steps(5);
        di_atas(&h, "tanpa pilihan");
        // Panel Penyesuaian tidak lagi memuatnya: hanya ada satu, di atas pratinjau.
        h.state_mut().selection = vec![id];
        h.run_steps(3);
        click(&mut h, "Penyesuaian");
        di_atas(&h, "klip terpilih");
        assert_eq!(h.query_all_by_label_contains("Mode lanjutan").count(), 1);
        shot(&mut h, &format!("edit-{w}x{t}"));
        click(&mut h, "Mode lanjutan");
        assert!(h.query_by_label("Roda Gain").is_some() && h.query_by_label("Mode lanjutan").is_none());
        click(&mut h, "Halaman Edit");
        di_atas(&h, "kembali");
    }
}

/// Tombol dan sambungan di layar Warna, diklik satu per satu.
#[test]
fn layar_warna_node_dan_salin() {
    use cancut::simpul::{self, KELUAR, MASUK};
    let d = fresh("warna-node");
    let mut h = start_sized(&d, vec2(1600.0, 900.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    project_with(&mut h, &[sync_clip(640, 360, 30, 6), sync_clip(320, 180, 30, 4)]);
    let media: Vec<u64> = h.state().p.media.iter().map(|m| m.id).collect();
    for m in media {
        h.state_mut().run(Command::AddClip { media: m, track: None, start: None, src_in: None, src_out: None });
    }
    h.state_mut().seek(ticks(0.5));
    // Dibuka dari tombol di atas pratinjau, seperti pengguna.
    let (a, b) = { let v: Vec<u64> = h.state().p.clips().map(|c| c.id).collect(); (v[0], v[1]) };
    h.state_mut().selection = vec![a];
    h.run_steps(3);
    click(&mut h, "Mode lanjutan");
    assert!(h.query_by_label("Roda Gain").is_some());
    let g = |h: &H, id: u64| h.state().p.clip(id).unwrap().grade.clone().unwrap_or_default();
    let links = |h: &H| { let mut v = simpul::rangkaian(&g(h, a)).links; v.sort(); v };
    // Urungkan mengembalikan persis satu langkah, dan ulangi memasangnya lagi.
    let balik = |h: &mut H, sebelum: &Project, nama: &str| {
        let sesudah = h.state().p.clone();
        assert!(*sesudah.tracks != *sebelum.tracks, "{nama}: tidak mengubah apa pun");
        key(h, Modifiers::COMMAND, Key::Z);
        assert!(h.state().p.tracks == sebelum.tracks, "{nama}: urungkan tidak kembali");
        key(h, Modifiers::COMMAND, Key::Y);
        assert!(h.state().p.tracks == sesudah.tracks, "{nama}: ulangi tidak sama");
    };
    let mut lama_p = (*h.state().p).clone();
    macro_rules! balik { ($n:expr) => { balik(&mut h, &lama_p, $n); lama_p = (*h.state().p).clone(); } }
    key(&mut h, Modifiers::ALT, Key::S);
    balik!("tambah");
    assert_eq!(links(&h), [(MASUK, 1), (1, 2), (2, KELUAR)]);
    // Cabut 1 -> 2, lalu sambungkan lagi.
    let pusat = |h: &H, l: &str| h.get_by_label(l).rect().center();
    let q = pusat(&h, "Masukan node 02");
    drag(&mut h, q, q + vec2(-12.0, 90.0));
    assert_eq!(links(&h), [(MASUK, 1), (2, KELUAR)]);
    balik!("cabut");
    let (x, y) = (pusat(&h, "Keluaran node 01"), pusat(&h, "Masukan node 02"));
    drag(&mut h, x, y);
    assert_eq!(links(&h), [(MASUK, 1), (1, 2), (2, KELUAR)]);
    balik!("sambung");
    // Lingkaran ditolak dan tidak merusak yang ada.
    let (x, y) = (pusat(&h, "Keluaran node 02"), pusat(&h, "Masukan node 01"));
    drag(&mut h, x, y);
    assert_eq!(links(&h), [(MASUK, 1), (1, 2), (2, KELUAR)]);
    // Geser letak.
    let lama = simpul::rangkaian(&g(&h, a)).nodes[0].info.y;
    let q = pusat(&h, "Node 02");
    drag(&mut h, q, q + vec2(0.0, 40.0));
    assert!(simpul::rangkaian(&g(&h, a)).nodes[0].info.y > lama + 0.2);
    balik!("geser node");
    // Roda, mati, nyala.
    let q = pusat(&h, "Roda Lift");
    drag(&mut h, q, q + vec2(30.0, 0.0));
    balik!("roda");
    click(&mut h, "Matikan node");
    balik!("matikan");
    assert!(simpul::rangkaian(&g(&h, a)).nodes[0].info.off && h.query_by_label("Node 02 mati").is_some());
    click(&mut h, "Nyalakan node");
    balik!("nyalakan");
    // Beri nama lewat klik dua kali.
    let q = pusat(&h, "Node 02");
    // Satu kejadian = satu langkah simulasi (0,25 detik), jadi tiap klik dikirim utuh supaya terbaca sebagai klik ganda.
    h.hover_at(q);
    h.step();
    for _ in 0..2 {
        for pressed in [true, false] {
            h.input_mut().events.push(Event::PointerButton { pos: q, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        }
        h.step();
    }
    h.run_steps(3);
    assert!(h.query_by_label("Nama node").is_some(), "kolom nama tidak terbuka");
    h.event(Event::Text("Langit".into()));
    h.run_steps(2);
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(simpul::rangkaian(&g(&h, a)).nodes[0].info.name, "Langit");
    balik!("nama");
    click(&mut h, "Node 02");
    let q = pusat(&h, "Angka Kekuatan kurva merah");
    drag(&mut h, q, q - vec2(30.0, 0.0));
    balik!("kekuatan kurva");
    let q = pusat(&h, "Soft Clip Low: Batas bagian paling gelap");
    drag(&mut h, q, q + vec2(20.0, 0.0));
    balik!("soft clip");
    // Zoom hanya mengubah tampilan.
    let lebar = |h: &H| h.get_by_label("Pratinjau").rect().width();
    let pas = lebar(&h);
    click_part(&mut h, "% ");
    click(&mut h, "200%");
    assert!(lebar(&h) > pas * 1.5, "{} {pas}", lebar(&h));
    let x = h.get_by_label("Pratinjau").rect().left();
    let q = pusat(&h, "Garis waktu") - vec2(0.0, 120.0);
    drag(&mut h, q, q + vec2(60.0, 0.0));
    assert!(h.get_by_label("Pratinjau").rect().left() > x + 20.0);
    click_part(&mut h, "% ");
    click(&mut h, "Pas di layar");
    assert_eq!(lebar(&h), pas);
    assert!(h.state().p.tracks == lama_p.tracks);
    // Sebelum dan sesudah hanya mengubah tampilan.
    let p = h.state().p.clone();
    click(&mut h, "Sebelum dan sesudah");
    assert!(h.query_by_label("Sebelum dan sesudah").is_some() && *h.state().p == *p);
    click(&mut h, "Sebelum dan sesudah");
    // Salin ke klip kedua.
    click(&mut h, "Salin warna");
    click_part(&mut h, "Klip 02");
    assert_eq!(h.state().selection, [b]);
    click(&mut h, "Tempel warna");
    assert_eq!(g(&h, a), g(&h, b));
    balik!("tempel");
    // Delete menghapus node, bukan klipnya.
    click(&mut h, "Node 02");
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert!(h.state().p.clip(b).is_some() && simpul::semua(&g(&h, b)).len() == 1 && simpul::semua(&g(&h, a)).len() == 2);
    balik!("hapus");
    let _ = lama_p;
    // Putar mundur dan putar berulang.
    h.state_mut().seek(ticks(9.5));
    h.run_steps(2);
    click(&mut h, "Putar mundur");
    h.run_steps(2);
    assert!(h.state().playhead < ticks(9.5));
    click(&mut h, "Berhenti");
    let t = h.state().playhead;
    h.run_steps(4);
    assert!(h.state().playhead == t && t == h.state().p.clip(b).unwrap().start, "{}", secs(t));
    // Pilihan layar diingat; panel Edit memberi tahu bahwa klipnya memakai node.
    click_part(&mut h, "Klip 01");
    click(&mut h, "Halaman Edit");
    click(&mut h, "Penyesuaian");
    assert!(h.query_by_label_contains("memakai node").is_some());
    shot(&mut h, "warna-mode-biasa");
}

/// Mode lanjutan di HP: panel Penyesuaian berisi tab, dan roda mengatur node terpilih.
#[test]
fn layar_warna_di_hp() {
    let d = fresh("warna-hp");
    let mut h = start_sized(&d, vec2(412.0, 915.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    h.state_mut().new_project();
    h.state_mut().import(vec![sync_clip(640, 360, 30, 6)]);
    until(&mut h, "impor", |h| h.state().p.media.len() == 1);
    let m = h.state().p.media[0].id;
    if h.state().p.clips().next().is_none() {
        h.state_mut().run(Command::AddClip { media: m, track: None, start: None, src_in: None, src_out: None });
    }
    let id = h.state().p.clips().next().unwrap().id;
    let (lib, p) = (h.state().lib.clone(), h.state().p.clone());
    lib.wait_proxy(&lib.asset(&p.media[0]), &Default::default()).unwrap();
    h.state_mut().selection = vec![id];
    h.state_mut().side = cancut::ui::Side::Color;
    h.state_mut().sheet = Some(cancut::ui::Sheet::Clip);
    h.run_steps(4);
    shot(&mut h, "hp-warna-biasa");
    click_part(&mut h, "Mode lanjutan");
    shot(&mut h, "hp-warna-roda");
    let g = |h: &H| h.state().p.clip(id).unwrap().grade.clone().unwrap_or_default();
    let q = h.get_by_label("Roda Lift").rect();
    assert!(q.width() > 150.0, "{q:?}");
    drag(&mut h, q.center(), q.center() + vec2(40.0, 0.0));
    assert!(g(&h).primaries.lift[3] > 0.02, "{:?}", g(&h).primaries);
    click(&mut h, "Warna Node");
    click(&mut h, "Tambah node paralel");
    shot(&mut h, "hp-warna-node");
    assert_eq!(cancut::simpul::semua(&g(&h)).len(), 2);
    let lama = g(&h).curves.clone();
    click(&mut h, "Warna Kurva");
    let q = h.get_by_label("Kurva warna").rect().center();
    drag(&mut h, q, q - vec2(0.0, 40.0));
    assert!(g(&h).curves == lama && !cancut::simpul::isi(&g(&h), 2).unwrap().curves[0].is_empty());
    shot(&mut h, "hp-warna-kurva");
    click(&mut h, "Warna Scopes");
    until(&mut h, "scopes terisi", |h| h.state().scopes().1.is_some());
    shot(&mut h, "hp-warna-scopes");
    click_part(&mut h, "Mode biasa");
    assert!(h.query_by_label("Warna Node").is_none() && h.query_by_label_contains("memakai node").is_some());
}

/// Layar Warna di laptop kecil: tidak ada pengatur yang tumpang tindih atau keluar layar.
#[test]
fn layar_warna_jendela_kecil() {
    for (w, t) in [(1366.0, 768.0), (1040.0, 640.0)] {
        let d = fresh(&format!("warna-kecil-{w}"));
        let mut h = start_sized(&d, vec2(w, t), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
        project_with(&mut h, &[sync_clip(640, 360, 30, 6), sync_clip(320, 180, 30, 4)]);
        for m in h.state().p.media.iter().map(|m| m.id).collect::<Vec<_>>() {
            h.state_mut().run(Command::AddClip { media: m, track: None, start: None, src_in: None, src_out: None });
        }
        h.state_mut().seek(ticks(0.5));
        h.state_mut().buka_warna(true);
        until(&mut h, "scopes terisi", |h| h.state().scopes().1.is_some());
        click(&mut h, "Tambah node serial");
        shot(&mut h, &format!("warna-{w}"));
        let nama = ["Roda Lift", "Roda Gamma", "Roda Gain", "Roda Offset", "Terang Lift", "Kurva warna", "Grafik scopes", "Pratinjau", "Node 01", "Node 02", "Kontras", "Pivot", "Saturasi", "Rona", "Camp. terang", "Gain Y", "Gain B", "Offset R", "Soft Clip High Soft: Kelembutan di batas terang"];
        let v: Vec<_> = nama.iter().filter_map(|n| h.query_by_label(n).map(|x| (*n, x.rect()))).collect();
        assert!(v.len() >= nama.len() - 8, "{w}: {:?}", v.iter().map(|x| x.0).collect::<Vec<_>>());
        for (i, (n, a)) in v.iter().enumerate() {
            assert!(a.left() >= -0.5 && a.top() >= 0.0 && a.right() <= w + 0.5 && a.bottom() <= t && a.width() >= 14.0 && a.height() >= 9.0, "{w} {n}: {a:?}");
            for (m, b) in &v[i + 1..] {
                assert!(!a.shrink(1.0).intersects(b.shrink(1.0)), "{w}: {n} menimpa {m}: {a:?} {b:?}");
            }
        }
    }
}

/// Media masuk menurut urutan pilihan pengguna, bukan menurut file yang lebih dulu selesai dibaca.
#[test]
fn impor_mempertahankan_urutan_pilihan() {
    let mut h = start(&fresh("urutan-impor"));
    let foto = |n: &str| {
        let f = dir("urutan").join(n);
        image::RgbImage::from_pixel(32, 32, image::Rgb([200, 30, 30])).save(&f).unwrap();
        f
    };
    let v = vec![sync_clip(640, 360, 30, 6), foto("b.png"), sync_clip(320, 180, 30, 4), foto("a.png")];
    for _ in 0..3 {
        h.state_mut().new_project();
        h.state_mut().import(v.clone());
        until(&mut h, "semua media masuk", |h| h.state().p.media.len() == 4);
        let dapat: Vec<_> = h.state().p.media.iter().map(|m| PathBuf::from(&m.path)).collect();
        assert_eq!(dapat, v);
    }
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
    h.state_mut().seek(ticks(9.5));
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
    let r = cancut::update::Release { version: "9.8.7".into(), file: "CanCut-Setup-9.8.7.exe".into(), size: data.len() as u64, sha256: cancut::update::hex(&<sha2::Sha256 as sha2::Digest>::digest(&data)), notes: "- Efek baru\n- Perbaikan".into() };
    let src = d.join("rilis");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::create_dir_all(d.join("data")).unwrap();
    std::fs::write(src.join(&r.file), &data).unwrap();
    // Tanpa alamat dari pengguna dan tanpa cek otomatis: tidak melakukan apa pun, dan pengaturannya menjelaskan.
    std::fs::write(d.join("data/settings.json"), r#"{"auto_update":false}"#).unwrap();
    let mut h = start(&d);
    click_part(&mut h, "Pengaturan");
    let mati = egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Cek sekarang")).is_disabled();
    if cancut::update::default_address().is_empty() {
        assert!(h.query_by_label_contains("Belum aktif").is_some() && mati);
    } else {
        // Alamat bawaan rilis tertanam, jadi pembaruan sudah bisa dicek tanpa mengisi apa pun.
        assert!(cancut::update::default_address().starts_with("https://"));
        assert!(h.query_by_label_contains("Belum aktif").is_none() && !mati);
        assert!(h.query_by_label_contains("Belum dicek").is_some());
    }
    assert!(h.query_by_label_contains("siap").is_none() && !d.join("cache/pembaruan").exists());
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
    std::fs::write(src.join("pembaruan.json"), "rusak").unwrap();
    let mut h = start(&d);
    click_part(&mut h, "Pengaturan");
    until(&mut h, "galat pembaruan", |h| h.query_by_label_contains("tidak bisa dibaca").is_some());
    shot(&mut h, "71-pembaruan-gagal");
    std::fs::write(src.join("pembaruan.json"), cancut::update::sign(&kunci().0, &r).unwrap()).unwrap();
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
    assert!(h.query_by_label("Pasang dan buka ulang").is_some());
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
/// Issue #38: teks panjang tidak boleh mendorong "Buat suara" keluar layar.
#[test]
fn teks_panjang_tidak_menutup_buat_suara_di_hp() {
    let d = fresh("hp-suara");
    let mut h = start_sized(&d, vec2(412.0, 892.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    click(&mut h, "Video baru");
    if h.state().sheet.is_some() {
        click(&mut h, "Kembali ke timeline");
    }
    click(&mut h, "Tambahkan audio");
    h.get_by_label("Bagian Teks jadi suara").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Bagian Teks jadi suara");
    h.get_by_role_and_label(Role::TextInput, "Kalimat yang dibacakan").click();
    h.run_steps(4);
    h.event(Event::Paste((1..=40).map(|i| format!("Kalimat nomor {i} untuk dibacakan.\n")).collect()));
    h.run_steps(8);
    shot(&mut h, "hp-22-teks-jadi-suara");
    // Papan ketik ditutup, lalu dibuka: tombolnya selalu bisa dicapai, paling jauh dengan menggulir.
    for (tinggi, nama) in [(892.0, "hp-23-buat-suara"), (520.0, "hp-24-buat-suara-mengetik")] {
        h.set_size(vec2(412.0, tinggi));
        h.run_steps(4);
        h.get_by_label("Buat suara").scroll_to_me();
        h.run_steps(20);
        shot(&mut h, nama);
        let (t, atas) = (h.get_by_label("Buat suara").rect(), h.get_by_label_contains("Dibacakan oleh").rect());
        assert!(t.top() > 90.0 && t.bottom() < tinggi, "tombol di {t:?} pada layar setinggi {tinggi}");
        assert!(t.top() - atas.bottom() < 320.0, "kotak teks mendorong tombol sejauh {}", t.top() - atas.bottom());
    }
    // Tombolnya benar-benar bisa ditekan di sana, bukan hanya ada.
    let t = h.get_by_label("Buat suara").rect().center();
    h.hover_at(t);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: t, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    until(&mut h, "suara masuk timeline", |h| h.state().p.clips().count() == 1);
}

/// Nama kunci tiruan dipakai bersama satu proses, jadi tes suara Gemini berjalan bergantian.
static GILIRAN_GEMINI: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Teks yang dipilih di timeline juga bisa dibacakan Gemini, dan jalan ke pemasangan kuncinya jelas.
#[test]
fn suara_gemini_dari_teks_yang_dipilih() {
    let _giliran = GILIRAN_GEMINI.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { std::env::set_var("CANCUT_SUARA_GEMINI_KUNCI", format!("uji-panel-{}", std::process::id())) };
    let d = fresh("suara-gemini-panel");
    let mut h = start(&d);
    let ai = ai::Ai::baru(vec![]);
    let (_, [satu, _]) = siap_agent(&mut h, &ai);
    h.state_mut().selection = vec![satu];
    h.run_steps(4);
    if h.query_by_label("Teks jadi suara").is_none() {
        click(&mut h, "Halaman Gerak");
    }
    h.get_by_label("Teks jadi suara").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Teks jadi suara");
    h.run_steps(20);
    assert!(h.query_by_label_contains("Bacakan teks ini").is_some());
    h.get_by_label("Suara Gemini (AI)").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Suara Gemini (AI)");
    shot(&mut h, "96-gemini-panel-kanan");
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label_contains("Bacakan teks ini")).is_disabled(), "tanpa kunci belum bisa dibacakan");
    click_part(&mut h, "Pasang API key Gemini");
    shot(&mut h, "97-gemini-pasang-kunci");
    assert!(h.query_by_label_contains("Ambil API key gratis").is_some() && h.query_by_label("Tempel").is_some());
}

/// Enam langkah suara Gemini di layar HP: buka halaman kunci, Tempel, pilih suara, pilih gaya, tulis, Buat suara.
#[test]
fn suara_gemini_dari_kunci_sampai_timeline() {
    use gemini::{Balas, KUNCI, Tiruan};
    let _giliran = GILIRAN_GEMINI.lock().unwrap_or_else(|e| e.into_inner());
    let t = Tiruan::baru(vec![]);
    let nama = format!("uji-suara-{}", std::process::id());
    // Alamat tiruan dan nama kunci tersendiri: kunci pengguna di komputer ini tidak disentuh.
    unsafe {
        std::env::set_var("CANCUT_SUARA_GEMINI_URL", &t.url);
        std::env::set_var("CANCUT_SUARA_GEMINI_KUNCI", &nama);
    }
    struct Hapus(String);
    impl Drop for Hapus {
        fn drop(&mut self) {
            let _ = cancut::secrets::delete(&self.0);
        }
    }
    let _hapus = Hapus(nama.clone());
    let d = fresh("suara-gemini");
    let mut h = start_sized(&d, vec2(412.0, 892.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    click(&mut h, "Video baru");
    if h.state().sheet.is_some() {
        click(&mut h, "Kembali ke timeline");
    }
    click(&mut h, "Tambahkan audio");
    h.get_by_label("Bagian Teks jadi suara").scroll_to_me();
    h.run_steps(8);
    click(&mut h, "Bagian Teks jadi suara");
    // Bawaannya tetap suara perangkat.
    assert!(h.query_by_label_contains("Dibacakan oleh").is_some());
    click(&mut h, "Suara Gemini (AI)");
    shot(&mut h, "hp-60-gemini-kunci");
    assert!(h.query_by_label_contains("Ambil API key gratis").is_some() && h.query_by_label("Buat suara").is_none());
    // Tempelan yang datang tanpa menekan Tempel diabaikan.
    h.event(Event::Paste(KUNCI.into()));
    h.run_steps(5);
    assert!(t.lihat.lock().unwrap().is_empty() && cancut::secrets::load(&nama).is_none());
    // Salah salin: tidak dikirim ke mana pun.
    click(&mut h, "Tempel");
    h.event(Event::Paste("halo ini bukan kunci".into()));
    until(&mut h, "pesan salah salin", |h| h.query_by_label_contains("bukan API key").is_some());
    assert!(t.lihat.lock().unwrap().is_empty());
    // Kunci ditolak: pesannya jelas dan kuncinya tidak disimpan.
    click(&mut h, "Tempel");
    h.event(Event::Paste("AQ.kunci-salah_0123456789".into()));
    until(&mut h, "kunci ditolak", |h| h.query_by_label_contains("API key ditolak").is_some());
    assert_eq!(cancut::secrets::load(&nama), None);
    click(&mut h, "Tempel");
    h.event(Event::Paste(format!("{KUNCI}\n")));
    until(&mut h, "kunci tersimpan", |h| h.query_by_label_contains("API key Gemini tersimpan").is_some());
    assert_eq!(cancut::secrets::load(&nama).as_deref(), Some(KUNCI));
    assert!(t.teks().is_empty(), "memeriksa kunci tidak memakai jatah suara");
    // Pilih suara dan gaya.
    h.get_by_label("Pilihan suara").click();
    h.run_steps(4);
    shot(&mut h, "hp-61-gemini-suara");
    click(&mut h, "Puck (riang)");
    h.get_by_label("Gaya bicara").click();
    h.run_steps(4);
    click(&mut h, "Ceria");
    // Contoh: syaratnya ditampilkan dulu, dan belum ada teks yang terkirim.
    click(&mut h, "Dengar contoh");
    shot(&mut h, "hp-62-gemini-syarat");
    assert!(h.query_by_label_contains("18 tahun").is_some() && t.teks().is_empty());
    click(&mut h, "Setuju dan lanjutkan");
    until(&mut h, "contoh diminta", |_| t.teks().len() == 1);
    h.get_by_role_and_label(Role::TextInput, "Kalimat yang dibacakan").click();
    h.run_steps(4);
    h.event(Event::Paste("Selamat datang di dapur kami.".into()));
    h.run_steps(8);
    h.get_by_label("Buat suara").scroll_to_me();
    h.run_steps(20);
    shot(&mut h, "hp-63-gemini-siap");
    let b = h.get_by_label("Buat suara").rect();
    assert!(b.top() > 90.0 && b.bottom() < 892.0, "{b:?}");
    click(&mut h, "Buat suara");
    until(&mut h, "suara masuk timeline", |h| h.state().p.clips().count() == 1);
    {
        let v = t.lihat.lock().unwrap();
        let a = &v.last().unwrap().isi;
        assert_eq!((a["input"][0]["content"][0]["text"].as_str(), a["generation_config"]["speech_config"][0]["voice"].as_str()), (Some("Selamat datang di dapur kami."), Some("Puck")));
        assert!(!a["input"][0]["content"][0]["annotations"][0]["style"].as_str().unwrap().is_empty());
    }
    // Jatah habis: pesannya jelas, dan tidak diam-diam memakai suara perangkat.
    t.balas.lock().unwrap().push(Balas::Tolak(429, "quota_exceeded", "x"));
    h.get_by_role_and_label(Role::TextInput, "Kalimat yang dibacakan").click();
    h.run_steps(4);
    h.event(Event::Text(" Lagi.".into()));
    h.run_steps(4);
    click(&mut h, "Buat suara");
    until(&mut h, "jatah habis", |h| h.query_by_label_contains("Jatah Gemini").is_some());
    shot(&mut h, "hp-64-gemini-jatah");
    assert_eq!(h.state().p.clips().count(), 1);
    // Kunci tidak ada di file mana pun, termasuk proyek, setelan, dan log.
    for f in walk(&d) {
        let b = std::fs::read(&f).unwrap_or_default();
        assert!(!b.windows(KUNCI.len()).any(|w| w == KUNCI.as_bytes()), "{f:?}");
    }
    // Menghapus kunci suara tidak menyentuh kunci lain.
    let lain = format!("{nama}-lain");
    cancut::secrets::save(&lain, "tetap").unwrap();
    let _lain = Hapus(lain.clone());
    reach(&mut h, "Hapus kunci");
    until(&mut h, "kunci dihapus", |h| h.query_by_label_contains("Ambil API key gratis").is_some());
    assert_eq!((cancut::secrets::load(&nama), cancut::secrets::load(&lain).as_deref()), (None, Some("tetap")));
}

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

/// Proyek 6 detik dengan dua judul, tersambung ke AI tiruan.
fn siap_agent(h: &mut H, ai: &ai::Ai) -> (u64, [u64; 2]) {
    project_with(h, &[sync_clip(320, 180, 30, 6)]);
    let s = h.state_mut();
    s.settings.provider = "local".into();
    s.settings.local_url = ai.url.clone();
    s.settings.models.insert("local".into(), "model-uji".into());
    s.settings.agent_laju = "pelan".into();
    let m = s.p.media[0].id;
    let mut e = s.editor.lock().unwrap();
    let mut buat = |c: Command| e.apply(&c, &cancut::commands::NoServices).unwrap()["clip"].as_u64().unwrap();
    let k = buat(Command::AddClip { media: m, track: None, start: Some(0.0), src_in: None, src_out: None });
    let t = [("Satu", 0.0), ("Dua", 3.0)].map(|(t, a)| buat(Command::AddText { text: t.into(), start: a, duration: 2.0, track: None, style: Default::default(), x: 0.0, y: 0.0 }));
    drop(e);
    h.run_steps(4);
    (k, t)
}
fn tulis_perintah(h: &mut H, teks: &str) {
    h.get_by_role_and_label(Role::TextInput, "Perintah untuk agent").focus();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Perintah untuk agent").type_text(teks);
    h.run_steps(3);
    click(h, "Kerjakan");
}
fn agent_diam(h: &H) -> bool {
    !h.state().agent.busy()
}

#[test]
fn agent_langsung_dengan_kursor() {
    use serde_json::json;
    let d = fresh("agent-langsung");
    let mut h = start(&d);
    let ai = ai::Ai::baru(vec![]);
    let (k, [_, dua]) = siap_agent(&mut h, &ai);
    ai.tambah(json!({"say": "Teks kedua diperkecil dan suaranya dikecilkan.", "commands": [{"cmd": "set_text", "clip": dua, "set": {"size": 0.04}}, {"cmd": "set_clip", "clip": k, "set": {"volume": 0.3}}, {"cmd": "add_text", "text": "Baru", "start": 5, "duration": 1}], "done": true}));
    click(&mut h, "Tab Agent AI");
    // Timeline sudah berisi, jadi yang ditawarkan perintah langsung; alur video utuh tetap ada.
    assert!(h.query_by_role_and_label(Role::TextInput, "Ide video").is_none());
    click(&mut h, "Video utuh");
    assert!(h.query_by_role_and_label(Role::TextInput, "Ide video").is_some());
    click(&mut h, "Perintah langsung");
    shot(&mut h, "70-agent-perintah");
    tulis_perintah(&mut h, "perkecil teks kedua dan suara videonya");
    // Langkah 1: kursor ke klip di timeline, garis putar ikut, lalu ke slider ukuran.
    until(&mut h, "kursor di timeline", |h| h.state().agent.langkah().is_some_and(|l| l.nomor == 1 && l.maju > 0.36));
    let (di, ket) = h.state().kursor_agent().unwrap();
    let klip = h.get_by_label_contains("Klip Dua").rect();
    assert!(klip.contains(di), "{di:?} {klip:?}");
    assert!(ket.contains("1/3") && ket.contains("Ubah teks"), "{ket}");
    assert_eq!(h.state().selection, [dua]);
    assert!((ticks(3.0)..ticks(5.0)).contains(&h.state().playhead));
    until(&mut h, "kursor di slider", |h| h.state().agent.langkah().is_some_and(|l| l.nomor == 1 && l.maju > 0.86));
    let di = h.state().kursor_agent().unwrap().0;
    let slider = h.get_by_role_and_label(Role::Slider, "Ukuran").rect();
    assert!(slider.expand(3.0).contains(di), "{di:?} {slider:?}");
    // Jeda: kursor diam, perubahan belum terjadi, dan tombolnya berganti.
    click(&mut h, "Jeda agent");
    let l = h.state().agent.langkah().unwrap();
    shot(&mut h, "71-agent-slider");
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(h.state().agent.langkah().unwrap().maju, l.maju);
    assert!(h.state().p.clip(dua).unwrap().text().unwrap().size != 0.04);
    click(&mut h, "Lanjutkan agent");
    // Langkah 2 membuka bagian Audio sendiri.
    until(&mut h, "volume", |h| h.state().agent.langkah().is_some_and(|l| l.nomor == 2 && l.maju > 0.86));
    assert_eq!(h.state().p.clip(dua).unwrap().text().unwrap().size, 0.04);
    let di = h.state().kursor_agent().unwrap().0;
    assert!(h.get_by_role_and_label(Role::Slider, "Volume").rect().expand(3.0).contains(di));
    shot(&mut h, "72-agent-volume");
    until(&mut h, "selesai", agent_diam);
    assert_eq!(h.state().p.clips().count(), 4);
    assert!(h.query_by_label_contains("Teks kedua diperkecil dan suaranya").is_some());
    shot(&mut h, "73-agent-jawaban");
    // Lanjutan, dan urungkan per permintaan.
    ai.tambah(json!({"say": "Lebih kecil lagi.", "commands": [{"cmd": "set_text", "clip": dua, "set": {"size": 0.02}}], "done": true}));
    click(&mut h, "Langsung jadi");
    assert_eq!(h.state().settings.agent_laju, "langsung");
    tulis_perintah(&mut h, "lebih kecil lagi");
    until(&mut h, "lanjutan", agent_diam);
    assert!(ai.pesan(1).contains("perkecil teks kedua dan suara videonya"));
    click_part(&mut h, "Urungkan permintaan terakhir");
    assert_eq!(h.state().p.clip(dua).unwrap().text().unwrap().size, 0.04);
    click_part(&mut h, "Urungkan permintaan terakhir");
    assert_eq!((h.state().p.clips().count(), h.state().p.clip(k).unwrap().volume), (3, 1.0));
    // Mengirim teks ucapan tetap harus diizinkan dulu.
    let n = ai.jumlah();
    open(&mut h, "Data yang boleh dikirim");
    reach(&mut h, "Teks ucapan dari video");
    tulis_perintah(&mut h, "ringkas isinya");
    assert!(!h.state().agent.busy() && ai.jumlah() == n);
    click(&mut h, "Izinkan dan lanjut");
    until(&mut h, "diizinkan", |h| ai.jumlah() == n + 1 && agent_diam(h));
}

#[test]
fn agent_langsung_di_hp() {
    use serde_json::json;
    let d = fresh("agent-hp");
    let mut h = start_sized(&d, vec2(412.0, 892.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    let ai = ai::Ai::baru(vec![]);
    let (_, [satu, dua]) = siap_agent(&mut h, &ai);
    ai.tambah(json!({"say": "Kedua teks dikecilkan.", "commands": [{"cmd": "set_text", "clip": satu, "set": {"size": 0.04}}, {"cmd": "set_text", "clip": dua, "set": {"size": 0.04}}], "done": true}));
    if h.state().sheet.is_some() {
        click(&mut h, "Kembali ke timeline");
    }
    click(&mut h, "Buka Agent AI");
    shot(&mut h, "hp-70-agent");
    let layar = eframe::egui::Rect::from_min_size(Default::default(), vec2(412.0, 892.0));
    for x in ["Kerjakan", "Periksa proyek"] {
        assert!(layar.contains_rect(h.get_by_label(x).rect()), "{x}");
    }
    tulis_perintah(&mut h, "kecilkan semua teks");
    // Lembar agent menyingkir supaya timeline terlihat; langkah, Jeda, dan Hentikan tetap ada.
    until(&mut h, "kursor di timeline", |h| h.state().agent.langkah().is_some_and(|l| l.nomor == 1 && (0.3..0.4).contains(&l.maju)));
    assert!(h.state().sheet.is_none());
    for x in ["Jeda agent", "Hentikan agent"] {
        let r = h.get_by_label(x).rect();
        assert!(layar.contains_rect(r) && r.width() >= 36.0 && r.height() >= 36.0, "{x} {r:?}");
    }
    assert!(h.query_by_label_contains("1/2").is_some());
    click(&mut h, "Jeda agent");
    shot(&mut h, "hp-71-agent-timeline");
    click(&mut h, "Lanjutkan agent");
    until(&mut h, "kursor di slider", |h| h.state().agent.langkah().is_some_and(|l| l.nomor == 1 && l.maju > 0.86));
    click(&mut h, "Jeda agent");
    let di = h.state().kursor_agent().unwrap().0;
    let slider = h.get_by_role_and_label(Role::Slider, "Ukuran").rect();
    assert!(layar.contains(di) && slider.expand(3.0).contains(di), "{di:?} {slider:?}");
    shot(&mut h, "hp-72-agent-slider");
    click(&mut h, "Lanjutkan agent");
    until(&mut h, "langkah kedua", |h| h.state().agent.langkah().is_some_and(|l| l.nomor == 2 && l.maju > 0.1));
    click(&mut h, "Hentikan agent");
    until(&mut h, "berhenti", agent_diam);
    let p = h.state().p.clone();
    assert!(p.clip(satu).unwrap().text().unwrap().size == 0.04 && p.clip(dua).unwrap().text().unwrap().size != 0.04);
    // Setelah selesai, lembar agent terbuka lagi dengan jawabannya.
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::TextInput, "Perintah untuk agent").is_some());
    shot(&mut h, "hp-73-agent-berhenti");
    click_part(&mut h, "Urungkan permintaan terakhir");
    assert!(h.state().p.clip(satu).unwrap().text().unwrap().size != 0.04);
}

#[test]
fn periksa_proyek_tanpa_ai() {
    use serde_json::json;
    let d = fresh("periksa");
    let mut h = start(&d);
    let ai = ai::Ai::baru(vec![]);
    let (k, _) = siap_agent(&mut h, &ai);
    h.state_mut().editor.lock().unwrap().apply(&Command::SetClip { clip: k, set: cancut::commands::ClipPatch { muted: Some(true), ..Default::default() } }, &cancut::commands::NoServices).unwrap();
    click(&mut h, "Tab Agent AI");
    click(&mut h, "Periksa proyek");
    until(&mut h, "hasil", |h| h.query_by_label_contains("tidak terdengar").is_some());
    assert_eq!(ai.jumlah(), 0, "pemeriksaannya tidak memakai AI");
    shot(&mut h, "74-agent-periksa");
    h.state_mut().selection.clear();
    click(&mut h, "Lihat masalah 1");
    assert_eq!(h.state().selection, [k]);
    ai.tambah(json!({"say": "Suaranya sudah dinyalakan.", "commands": [{"cmd": "set_clip", "clip": k, "set": {"muted": false}}], "done": true}));
    click_part(&mut h, "Minta agent memperbaiki");
    until(&mut h, "diperbaiki", |h| agent_diam(h) && !h.state().p.clip(k).unwrap().muted);
    assert!(ai.pesan(0).contains("suara_mati"));
    click(&mut h, "Periksa proyek");
    until(&mut h, "bersih", |h| h.query_by_label_contains("Tidak ada masalah").is_some());
}
/// Tombolnya hanya ada bila folder CapCut dipasang (versi beta); di sini folder tiruan di target/.
#[cfg(windows)]
#[test]
fn kirim_ke_capcut_percobaan() {
    let d = fresh("capcut");
    let mut h = start(&d);
    project_with(&mut h, &[sync_clip(640, 360, 30, 6)]);
    let media = h.state().p.media[0].id;
    let k = h.state_mut().editor.lock().unwrap().apply(&Command::AddClip { media, track: None, start: Some(0.0), src_in: None, src_out: None }, &cancut::commands::NoServices).unwrap()["clip"].as_u64().unwrap();
    h.state_mut().editor.lock().unwrap().apply(&Command::SetClip { clip: k, set: serde_json::from_value(serde_json::json!({"fade_in": 0.5, "fx": [{"kind": "blur", "amount": 0.4}]})).unwrap() }, &cancut::commands::NoServices).unwrap();
    h.run_steps(3);
    let menu = format!("Menu {}", ic::CARET_DOWN);
    click(&mut h, &menu);
    assert!(h.query_by_label_contains("Ekspor video…").is_some() && h.query_by_label_contains("CapCut").is_none(), "versi biasa tidak menampilkannya");
    click(&mut h, &menu);
    // Versi yang tidak dikenal: pengiriman mati, paket cadangan tetap bisa.
    let c = d.join("CapCut");
    let r = cancut::capcut::folder_draft(&c);
    std::fs::create_dir_all(&r).unwrap();
    std::fs::create_dir_all(c.join("Apps/11.0.0.1")).unwrap();
    std::fs::write(r.join("root_meta_info.json"), "{}").unwrap();
    h.state_mut().capcut.tempat = Some(c.clone());
    h.state_mut().settings.export_dir = d.join("hasil").display().to_string();
    let buka = |h: &mut H| {
        h.run_steps(3);
        click(h, &menu);
        click_part(h, "Kirim ke CapCut (percobaan)");
    };
    buka(&mut h);
    assert!(h.query_by_label_contains("11.0.0").is_some());
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Buat proyek CapCut")).is_disabled());
    shot(&mut h, "75-capcut-ditolak");
    click(&mut h, "Simpan paket cadangan");
    until(&mut h, "paket", |h| h.query_by_label_contains("Paket cadangan siap").is_some());
    assert!(std::fs::read_dir(d.join("hasil")).unwrap().flatten().next().unwrap().path().join("BACA SAYA.txt").is_file());
    click(&mut h, "Tutup");
    // Versi yang dikenal: yang tidak terbawa disebutkan sebelum dikirim.
    std::fs::rename(c.join("Apps/11.0.0.1"), c.join("Apps/10.1.0.4336")).unwrap();
    buka(&mut h);
    assert!(h.query_by_label_contains("Efek (1 klip)").is_some() && h.query_by_label_contains("Fade gambar dan suara (1 klip)").is_some());
    shot(&mut h, "76-capcut");
    assert_eq!(std::fs::read_dir(&r).unwrap().count(), 1, "membuka dialog tidak menulis apa pun");
    click(&mut h, "Buat proyek CapCut");
    until(&mut h, "terkirim", |h| h.query_by_label_contains("Proyek CapCut dibuat").is_some());
    shot(&mut h, "77-capcut-jadi");
    assert_eq!(std::fs::read_dir(&r).unwrap().flatten().filter(|e| e.path().join("draft_content.json").is_file()).count(), 1);
    assert_eq!(std::fs::read(r.join("root_meta_info.json")).unwrap(), b"{}");
}
/// Warna aksen dipilih di Pengaturan, langsung terlihat, tersimpan, dan dipakai lagi saat dibuka ulang.
#[test]
fn warna_aksen_dari_pengaturan() {
    use cancut::ui::theme::{DARK, LIGHT, pal};
    let d = fresh("aksen");
    // Pengaturan dari versi lama, belum punya kolom aksen.
    std::fs::create_dir_all(d.join("data")).unwrap();
    std::fs::write(d.join("data/settings.json"), r#"{"theme":"dark","auto_update":false}"#).unwrap();
    let simpan = |d: &std::path::Path| serde_json::from_slice::<serde_json::Value>(&std::fs::read(d.join("data/settings.json")).unwrap()).unwrap();
    {
        let mut h = start(&d);
        project_with(&mut h, &[sync_clip(640, 360, 30, 6)]);
        let media = h.state().p.media[0].id;
        h.state_mut().run(Command::AddClip { media, track: None, start: None, src_in: None, src_out: None });
        h.run_steps(3);
        assert_eq!(pal(&h.ctx).accent, DARK.accent);
        click(&mut h, ic::GEAR);
        shot(&mut h, "78-aksen-bawaan");
        click(&mut h, "Aksen Ungu");
        assert_ne!(pal(&h.ctx).accent, DARK.accent);
        assert_eq!(simpan(&d)["aksen"], "#B06CF5");
        shot(&mut h, "79-aksen-ungu");
        // Warna bebas: tarik di kotak pemilih warna. Tombol salin bawaan egui memakai emoji,
        // yang di aplikasi diambil dari huruf sistem dan di tes ini tidak ada.
        h.ctx.set_missing_glyph_policy(eframe::egui::MissingGlyphPolicy::Tofu);
        click(&mut h, "Warna aksen bebas");
        h.run_steps(4);
        shot(&mut h, "80-aksen-bebas");
        let r = h.get_by_label("Warna aksen bebas").rect();
        drag(&mut h, r.left_bottom() + vec2(60.0, 140.0), r.left_bottom() + vec2(200.0, 110.0));
        let bebas = h.state().settings.aksen.clone();
        assert!(bebas != "#B06CF5" && cancut::ui::theme::urai_aksen(&bebas).is_some(), "{bebas}");
        assert_eq!(simpan(&d)["aksen"], bebas.as_str());
        key(&mut h, Modifiers::NONE, Key::Escape);
        if h.query_by_label("Aksen Jingga").is_none() {
            click(&mut h, ic::GEAR);
        }
        click(&mut h, "Aksen Jingga");
        click(&mut h, "Tutup");
        shot(&mut h, "81-aksen-gelap");
        click(&mut h, ic::SUN);
        assert_ne!(pal(&h.ctx).accent, LIGHT.accent);
        shot(&mut h, "82-aksen-terang");
    }
    let mut h = start_sized(&d, vec2(412.0, 892.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    assert_eq!((h.state().settings.aksen.as_str(), h.state().settings.theme.as_str()), ("#F58A3C", "light"));
    // Alat tes memasang tema gelapnya sendiri sesudah aplikasi dibuat.
    h.ctx.set_theme(eframe::egui::Theme::Light);
    h.run_steps(2);
    let jingga = pal(&h.ctx).accent;
    assert_ne!(jingga, LIGHT.accent);
    h.state_mut().show_settings = true;
    h.run_steps(4);
    shot(&mut h, "hp-aksen");
    let layar = h.ctx.content_rect();
    for (nama, _) in cancut::ui::theme::AKSEN {
        assert!(layar.contains_rect(h.get_by_label(&format!("Aksen {nama}")).rect()), "{nama} keluar layar");
    }
    click(&mut h, "Aksen Toska");
    assert_eq!(pal(&h.ctx).accent, LIGHT.accent);
    assert_eq!(simpan(&d)["aksen"], "");
}
/// Keyframe tanpa membuka menu: pasang, geser, lompat, hapus, lalu kurva bebas yang ditarik.
/// Letak kotak di pratinjau dibandingkan dengan video hasil ekspornya.
#[test]
fn keyframe_mudah_dan_kurva_bebas() {
    let d = fresh("keyframe");
    let mut h = start(&d);
    project_with(&mut h, &[color_clip("0x202020", 640, 360, 2.0), color_clip("0x00FF00", 640, 360, 2.0)]);
    let (dasar, hijau) = (h.state().p.media[0].id, h.state().p.media[1].id);
    let lakukan = |h: &mut H, j: serde_json::Value| h.state_mut().editor.lock().unwrap().apply(&serde_json::from_value(j).unwrap(), &cancut::commands::NoServices).unwrap();
    lakukan(&mut h, serde_json::json!({"cmd":"add_clip","media":dasar,"start":0}));
    let v2 = lakukan(&mut h, serde_json::json!({"cmd":"add_track","kind":"video"}))["track"].as_u64().unwrap();
    let k = lakukan(&mut h, serde_json::json!({"cmd":"add_clip","media":hijau,"track":v2,"start":0}))["clip"].as_u64().unwrap();
    lakukan(&mut h, serde_json::json!({"cmd":"set_clip","clip":k,"set":{"scale":0.2,"x":-0.3}}));
    h.run_steps(3);
    let klip = move |h: &H| h.state().p.clip(k).unwrap().clone();
    // Tanpa klip terpilih: ada penjelasannya, dan proyek tidak berubah.
    h.state_mut().selection.clear();
    h.run_steps(2);
    click(&mut h, "Pasang keyframe");
    assert!(h.query_all_by_label_contains("Pilih dulu klip").count() > 0);
    h.state_mut().selection = vec![k];
    h.state_mut().seek(0);
    h.run_steps(2);
    click(&mut h, "Pasang keyframe");
    assert_eq!(klip(&h).keys.len(), 5);
    // Geser garis putar, tarik kotaknya di pratinjau: keyframe kedua muncul sendiri.
    h.state_mut().seek(ticks(1.5));
    h.run_steps(3);
    let r = h.get_by_label("Pratinjau").rect();
    drag(&mut h, r.center() - vec2(r.width() * 0.3, 0.0), r.center() + vec2(r.width() * 0.3, 0.0));
    let x = klip(&h).keys[&Prop::X].clone();
    assert!(x.len() == 2 && (x[1].v - 0.3).abs() < 0.03, "{x:?}");
    // Lompat antar-keyframe.
    h.state_mut().seek(ticks(0.8));
    h.run_steps(2);
    click(&mut h, "Keyframe sebelumnya");
    assert_eq!(h.state().playhead, 0);
    click(&mut h, "Keyframe berikutnya");
    assert_eq!(h.state().playhead, ticks(1.5));
    assert!(egui_kittest::kittest::NodeT::accesskit_node(&h.get_by_label("Keyframe berikutnya")).is_disabled());
    // Kurva bebas untuk titik pertama, lewat grafik di panel kanan.
    reach(&mut h, "Grafik keyframe");
    if h.query_by_label("Gerak setelah titik").is_none() {
        click_part(&mut h, "Grafik keyframe");
    }
    h.run_steps(6);
    h.get_by_label("Gerak setelah titik").scroll_to_me();
    h.run_steps(8);
    let diam: Vec<f32> = (0..45).map(|i| klip(&h).value(Prop::X, ticks(i as f64 / 30.0))).collect();
    h.get_by_value("Halus").click();
    h.run_steps(3);
    click(&mut h, "Kurva bebas");
    assert!(klip(&h).keys[&Prop::X][0].bezier.is_some());
    assert!(diam.iter().enumerate().all(|(i, v)| (klip(&h).value(Prop::X, ticks(i as f64 / 30.0)) - v).abs() < 1e-5), "gerak tidak berubah sebelum ditarik");
    h.get_by_label("Kurva gerak bebas").scroll_to_me();
    h.run_steps(8);
    let q = h.get_by_label("Kurva gerak bebas").rect();
    let (lebar, c) = ((q.width() - 48.0).min(300.0), q.center());
    let titik = |x: f32, y: f32| c + vec2((x - 0.5) * lebar, (0.5 - y) * 92.0);
    drag(&mut h, titik(1.0 / 3.0, 0.0), titik(0.9, 0.1));
    let b = klip(&h).keys[&Prop::X][0].bezier.unwrap().0;
    assert!((b[0] - 0.9).abs() < 0.03 && (b[1] - 0.1).abs() < 0.03 && (b[2] - 0.667).abs() < 0.01, "{b:?}");
    shot(&mut h, "83-keyframe-kurva");
    // Jendela terkecil: bilah alat tidak bertumpuk.
    h.set_size(vec2(1040.0, 640.0));
    h.run_steps(4);
    shot(&mut h, "84-keyframe-jendela-kecil");
    let (kiri, kanan) = (h.get_by_label("Gabungkan klip").rect(), h.get_by_label("Rekam suara").rect());
    assert!(kiri.right() <= kanan.left(), "{kiri:?} menimpa {kanan:?}");
    h.set_size(vec2(1360.0, 820.0));
    h.run_steps(4);
    // Satu tarikan = satu langkah urungkan.
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!((klip(&h).keys[&Prop::X][0].bezier.unwrap().0[0] - 1.0 / 3.0).abs() < 1e-5);
    key(&mut h, Modifiers::COMMAND, Key::Y);
    // Pratinjau dan ekspor: letak kotak hijau sama.
    let hijau_di = |i: &image::RgbaImage, r: [u32; 4]| {
        let y = r[1] + r[3] / 2;
        let v: Vec<f64> = (0..r[2]).filter(|x| { let p = i.get_pixel(r[0] + x, y); p[1] > 150 && p[0] < 110 && p[2] < 110 }).map(f64::from).collect();
        assert!(!v.is_empty(), "kotak hijau tidak terlihat");
        v.iter().sum::<f64>() / v.len() as f64 / r[2] as f64
    };
    let saat = [0.3, 0.8, 1.2, 1.4];
    let mut layar = vec![];
    // Bingkai pilihan digambar di atas kotaknya, jadi pilihannya dilepas dulu.
    h.state_mut().selection.clear();
    for t in saat {
        h.state_mut().seek(ticks(t));
        h.run_steps(6);
        let i = h.render().unwrap();
        let r = h.get_by_label("Pratinjau").rect();
        layar.push(hijau_di(&i, [r.left() as u32, r.top() as u32, r.width() as u32, r.height() as u32]));
    }
    let out = d.join("hasil.mp4");
    let s = cancut::export::Settings { path: out.clone(), short: 360, fps: 30, codec: cancut::export::Codec::H264, video_kbps: 8000, audio_kbps: 128, engine: None };
    cancut::export::run(&h.state().p.clone(), &h.state().lib.clone(), &s, &Default::default()).unwrap();
    for (t, a) in saat.iter().zip(layar) {
        let f = d.join(format!("bingkai-{t}.png"));
        ff(&["-i", &out.to_string_lossy(), "-vf", &format!("select=eq(n\\,{})", (t * 30.0_f64).round()), "-frames:v", "1"], &f);
        let i = image::open(&f).unwrap().into_rgba8();
        let b = hijau_di(&i, [0, 0, i.width(), i.height()]);
        assert!((a - b).abs() < 0.006, "t={t}: pratinjau {a:.4}, ekspor {b:.4}");
    }
    // Hapus keyframe di garis putar; yang terakhir dihapus tidak membuat gambar melompat.
    h.state_mut().selection = vec![k];
    h.state_mut().seek(0);
    h.run_steps(2);
    click(&mut h, "Hapus keyframe");
    let x = klip(&h).value(Prop::X, 0);
    h.state_mut().seek(ticks(1.5));
    h.run_steps(2);
    click(&mut h, "Hapus keyframe");
    assert!(klip(&h).keys.is_empty() && (klip(&h).transform.x - x).abs() < 1e-5 && x > 0.25);
    // Tema terang dan layar HP: tombolnya terlihat tanpa membuka menu.
    for lebar in [412.0, 360.0, 320.0] {
        let mut hp = start_sized(&d.join(format!("hp{lebar}")), vec2(lebar, 800.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
        project_with(&mut hp, &[color_clip("0x00FF00", 640, 360, 2.0)]);
        let id = hp.state().p.media[0].id;
        hp.state_mut().run(Command::AddClip { media: id, track: None, start: None, src_in: None, src_out: None });
        hp.run_steps(3);
        let k = hp.state().p.clips().next().unwrap().id;
        (hp.state_mut().selection, hp.state_mut().sheet) = (vec![k], None);
        hp.state_mut().seek(ticks(1.0));
        hp.run_steps(3);
        click(&mut hp, "Pasang keyframe");
        assert_eq!(hp.state().p.clip(k).unwrap().keys.len(), 5);
        hp.state_mut().seek(0);
        hp.run_steps(3);
        let putar = hp.get_all_by_label("Putar").map(|n| n.rect()).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
        let v = ["Layar penuh", "Keyframe sebelumnya", "Pasang keyframe", "Keyframe berikutnya"].map(|n| hp.get_by_label(n).rect());
        assert!(v.windows(2).all(|w| w[0].right() <= w[1].left() + 1.0) && v[3].right() <= putar.left() + 1.0, "{lebar}: {v:?} {putar:?}");
        click(&mut hp, "Keyframe berikutnya");
        assert_eq!(hp.state().playhead, ticks(1.0));
        shot(&mut hp, &format!("hp-keyframe-{lebar}"));
    }
}
/// Scopes membaca gambar pratinjau sesudah koreksi warna, dan tidak menyentuh GPU selama mati atau tidak terlihat.
#[test]
fn scopes_dari_pratinjau() {
    use cancut::skop::{Jenis, ukuran};
    let d = fresh("scopes");
    let mut h = start(&d);
    project_with(&mut h, &[color_clip("0x606060", 640, 360, 2.0), sync_clip(640, 360, 30, 6)]);
    let (abu, warna) = (h.state().p.media[0].id, h.state().p.media[1].id);
    h.state_mut().run(Command::AddClip { media: abu, track: None, start: Some(0.0), src_in: None, src_out: None });
    h.state_mut().run(Command::AddClip { media: warna, track: None, start: Some(2.0), src_in: None, src_out: None });
    h.run_steps(3);
    let k = h.state().p.clips().next().unwrap().id;
    h.state_mut().selection = vec![k];
    h.state_mut().seek(ticks(0.5));
    h.run_steps(5);
    click(&mut h, "Penyesuaian");
    // Mati secara bawaan: digambar, digeser, dan diputar tanpa satu salinan pun.
    for i in 0..20 {
        h.state_mut().seek(ticks(i as f64 * 0.05));
        h.step();
    }
    assert_eq!(h.state().scopes().0, 0);
    assert!(h.query_by_label("Grafik scopes").is_none());
    click(&mut h, "Scopes");
    until(&mut h, "histogram", |h| h.state().scopes().1.is_some());
    // Puncak histogram = warna titik yang sama di layar.
    let puncak = |h: &H| {
        let (w, t) = ukuran(Jenis::Histogram);
        let r = h.state().scopes().1.unwrap();
        assert_eq!(r.jenis, Jenis::Histogram);
        (0..w).max_by_key(|x| (0..t).filter(|y| r.gambar[(y * w + x) * 4 + 1] > 0).count()).unwrap() as i32
    };
    let di_layar = |h: &mut H| {
        let r = h.get_by_label("Pratinjau").rect();
        // Di luar bingkai pilihan dan garis bantu.
        let q = r.center() + vec2(r.width() * 0.2, r.height() * 0.2);
        h.render().unwrap().get_pixel(q.x as u32, q.y as u32)[1] as i32
    };
    h.run_steps(20);
    let (a, b) = (puncak(&h), di_layar(&mut h));
    assert!((a - b).abs() <= 1, "histogram {a}, layar {b}");
    assert!((90..=102).contains(&a), "{a}");
    // Koreksi warna: grafiknya ikut bergeser.
    let n = h.state().scopes().0;
    h.state_mut().run(serde_json::from_value(serde_json::json!({"cmd":"set_clip","clip":k,"set":{"color":{"exposure":0.4}}})).unwrap());
    until(&mut h, "histogram baru", move |h| h.state().scopes().0 > n);
    std::thread::sleep(Duration::from_millis(120));
    h.run_steps(20);
    let (a2, b2) = (puncak(&h), di_layar(&mut h));
    assert!(a2 > a + 20 && (a2 - b2).abs() <= 1, "histogram {a} -> {a2}, layar {b2}");
    // Gambar diam tidak disalin berulang-ulang.
    let n = h.state().scopes().0;
    for _ in 0..40 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(h.state().scopes().0 <= n + 1, "gambar yang sama disalin lagi");
    // Ketiga grafik, dengan gambar berwarna.
    let k2 = h.state().p.clips().max_by_key(|c| c.start).unwrap().id;
    h.state_mut().selection = vec![k2];
    h.state_mut().seek(ticks(3.5));
    h.run_steps(5);
    for (j, _, nama) in Jenis::ALL {
        click(&mut h, nama);
        until(&mut h, nama, move |h| h.state().scopes().1.is_some_and(|r| r.jenis == j));
        shot(&mut h, &format!("85-scopes-{}", nama.to_lowercase()));
    }
    let j: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("data/settings.json")).unwrap()).unwrap();
    assert_eq!(j["scopes"], "vectorscope");
    // Pindah tab: panelnya tidak terlihat, jadi pembacaannya berhenti dan simpanannya dilepas.
    click(&mut h, "Animasi");
    h.run_steps(10);
    let n = h.state().scopes().0;
    for i in 0..15 {
        h.state_mut().seek(ticks(3.0 + i as f64 * 0.05));
        h.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(h.state().scopes().0, n);
    assert!(h.state().scopes().1.is_none());
    click(&mut h, "Penyesuaian");
    click(&mut h, "Scopes");
    h.run_steps(10);
    let j: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("data/settings.json")).unwrap()).unwrap();
    assert_eq!(j["scopes"], "");
    // HP: lembar Warna.
    let mut hp = start_sized(&d.join("hp"), vec2(412.0, 892.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    project_with(&mut hp, &[sync_clip(640, 360, 30, 6)]);
    let id = hp.state().p.media[0].id;
    hp.state_mut().run(Command::AddClip { media: id, track: None, start: None, src_in: None, src_out: None });
    hp.run_steps(3);
    let k = hp.state().p.clips().next().unwrap().id;
    (hp.state_mut().selection, hp.state_mut().sheet) = (vec![k], None);
    hp.run_steps(3);
    hp.get_by_label("Warna").scroll_to_me();
    hp.run_steps(8);
    click(&mut hp, "Warna");
    click(&mut hp, "Scopes");
    until(&mut hp, "scopes hp", |h| h.state().scopes().1.is_some());
    click(&mut hp, "Waveform");
    until(&mut hp, "waveform hp", |h| h.state().scopes().1.is_some_and(|r| r.jenis == Jenis::Waveform));
    shot(&mut hp, "hp-scopes");
}

/// Outro logo: mati sampai dicentang, tampil di pemutar, tidak bisa disentuh, dan kalimat "tanpa watermark" selalu benar.
#[test]
fn outro_dinyalakan_pengguna() {
    let d = fresh("outro");
    let mut h = start(&d);
    project_with(&mut h, &[sync_clip(640, 360, 30, 6)]);
    let id = h.state().p.media[0].id;
    h.state_mut().run(Command::AddClip { media: id, track: None, start: Some(0.0), src_in: Some(0.0), src_out: Some(3.0) });
    h.run_steps(3);
    assert!(h.state().p.outro.is_none());
    h.state_mut().seek(ticks(99.0));
    assert_eq!(h.state().playhead, ticks(3.0));
    // Pilihan yang sama juga ada di panel kanan; yang di dialog ada di tengah jendela.
    let di_dialog = |h: &mut H, l: &str| {
        h.get_all_by_label(l).min_by(|a, b| (a.rect().center().x - 680.0).abs().total_cmp(&(b.rect().center().x - 680.0).abs())).unwrap().click();
        h.run_steps(3);
    };
    click_part(&mut h, " Ekspor");
    h.run_steps(12);
    assert!(h.query_all_by_label_contains("tanpa watermark").count() == 1);
    assert!(h.query_by_label("Letak logo").is_none());
    di_dialog(&mut h, "Tambahkan outro logo CanCut");
    assert!(h.query_all_by_label_contains("tanpa watermark").count() == 0);
    assert!(h.query_all_by_label_contains("dengan outro CanCut").count() == 1);
    di_dialog(&mut h, "Bawah");
    assert_eq!(h.state().p.outro.map(|o| o.letak), Some(cancut::outro::Letak::Bawah));
    di_dialog(&mut h, "Tengah");
    shot(&mut h, "86-outro-ekspor");
    click(&mut h, "Batal");
    // Proyeknya tetap 3 detik; pemutar sampai 5,5 detik.
    assert_eq!((h.state().p.duration(), h.state().p.media.len()), (ticks(3.0), 1));
    h.state_mut().seek(ticks(99.0));
    assert_eq!(h.state().playhead, ticks(5.5));
    h.state_mut().selection.clear();
    h.state_mut().seek(ticks(4.4));
    let latar = |h: &mut H| {
        let r = h.get_by_label("Pratinjau").rect();
        let g = h.render().unwrap();
        let p = g.get_pixel(r.left() as u32 + 6, r.top() as u32 + 6);
        [p[0] as i32, p[1] as i32, p[2] as i32]
    };
    let t = Instant::now();
    while !near(latar(&mut h), [8, 16, 25], 3) {
        assert!(t.elapsed().as_secs() < 20, "outro tidak tampil: {:?}", latar(&mut h));
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(3);
    }
    shot(&mut h, "87-outro-pemutar");
    // Logo di pemutar bukan klip: diklik tidak memilih apa pun.
    let q = h.get_by_label("Pratinjau").rect().center();
    h.hover_at(q);
    h.drag_at(q);
    h.drop_at(q);
    h.run_steps(3);
    assert!(h.state().selection.is_empty());
    // Isi baru saat garis putar di dalam outro ditaruh di ujung video, bukan di tengah outro.
    key(&mut h, Modifiers::COMMAND, Key::T);
    h.run_steps(3);
    let mulai: Vec<_> = h.state().p.clips().filter(|c| c.text().is_some()).map(|c| c.start).collect();
    assert_eq!(mulai, [ticks(3.0)]);
    h.state_mut().undo();
    // Tersimpan bersama proyeknya, dan bisa diurungkan.
    h.state_mut().run(Command::SetOutro { outro: None });
    h.run_steps(3);
    assert_eq!(h.state().playhead, ticks(3.0));
    h.state_mut().undo();
    h.run_steps(3);
    assert!(h.state().p.outro.is_some());
    // HP 360 titik: semua pilihannya muat.
    let mut hp = start_sized(&d.join("hp"), vec2(360.0, 780.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    project_with(&mut hp, &[sync_clip(640, 360, 30, 6)]);
    let id = hp.state().p.media[0].id;
    hp.state_mut().run(Command::AddClip { media: id, track: None, start: Some(0.0), src_in: Some(0.0), src_out: Some(3.0) });
    hp.run_steps(3);
    click(&mut hp, "Ekspor");
    hp.run_steps(12);
    hp.get_by_label("Tambahkan outro logo CanCut").scroll_to_me();
    hp.run_steps(8);
    click(&mut hp, "Tambahkan outro logo CanCut");
    for l in ["Atas", "Tengah", "Bawah"] {
        let r = hp.get_by_label(l).rect();
        assert!(r.left() >= 0.0 && r.right() <= 360.0, "{l} {r:?}");
    }
    shot(&mut hp, "hp-outro-ekspor");
    hp.get_by_label("Batal").scroll_to_me();
    hp.run_steps(8);
    click(&mut hp, "Batal");
    hp.state_mut().seek(ticks(4.4));
    hp.run_steps(30);
    std::thread::sleep(Duration::from_millis(300));
    shot(&mut hp, "hp-outro-pemutar");
}

/// MKV yang membawa subtitle: pengguna diberi tahu, lalu memilih satu dan isinya menjadi teks di timeline.
#[test]
fn subtitle_di_dalam_mkv_diambil_lewat_layar() {
    let d = fresh("subtitle-mkv");
    let (a, b) = (d.join("a.srt"), d.join("b.srt"));
    std::fs::write(&a, "1\n00:00:00,500 --> 00:00:01,500\nHalo semua\n\n2\n00:00:02,000 --> 00:00:03,000\nSampai jumpa\n").unwrap();
    std::fs::write(&b, "1\n00:00:00,500 --> 00:00:01,500\nHello all\n").unwrap();
    let f = d.join("film.mkv");
    ff(&["-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=4", "-i", a.to_str().unwrap(), "-i", b.to_str().unwrap(), "-map", "0", "-map", "1", "-map", "2", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:s", "srt", "-metadata:s:s:0", "language=ind", "-metadata:s:s:1", "language=eng"], &f);
    let mut h = start(&d);
    project_with(&mut h, &[f]);
    until(&mut h, "kabar subtitle", |h| h.query_by_label_contains("membawa 2 subtitle").is_some());
    let m = h.state().p.media[0].id;
    h.state_mut().run(Command::AddClip { media: m, track: None, start: Some(0.0), src_in: None, src_out: None });
    click(&mut h, "Tab Subtitle");
    reach(&mut h, "Ambil subtitle dari dalam video");
    until(&mut h, "pilihan subtitle", |h| h.query_by_label("2. Inggris").is_some());
    shot(&mut h, "90-subtitle-mkv");
    click(&mut h, "1. Indonesia");
    until(&mut h, "teks di timeline", |h| h.state().p.clips().filter(|c| c.text().is_some()).count() == 2);
    let p = h.state().p.clone();
    let v: Vec<(f64, String)> = p.clips().filter_map(|c| Some((secs(c.start), c.text()?.text.clone()))).collect();
    assert_eq!(v, [(0.5, "Halo semua".into()), (2.0, "Sampai jumpa".into())]);
    shot(&mut h, "91-subtitle-mkv-jadi");
}

/// Gambar kecil node dan deretan klip memuat pengaturan dasar dan LUT, dan pratinjau di layar sama dengan mesin ekspor.
#[test]
fn layar_warna_gambar_kecil_dan_simpan() {
    let d = fresh("warna-kecil-lut");
    let ukuran = vec2(1600.0, 900.0);
    let buka = |d: &std::path::Path| start_sized(d, ukuran, Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    let mut h = buka(&d);
    let polos = dir("media").join("polos-jingga.png");
    image::RgbImage::from_pixel(640, 360, image::Rgb([192, 96, 48])).save(&polos).unwrap();
    project_with(&mut h, &[polos]);
    let m = h.state().p.media[0].id;
    h.state_mut().run(Command::AddClip { media: m, track: None, start: None, src_in: None, src_out: None });
    let c = h.state().p.clips().next().unwrap().id;
    h.state_mut().seek(ticks(0.5));
    h.state_mut().buka_warna(true);
    h.run_steps(3);
    click(&mut h, "Tambah node serial");
    let tengah = |h: &mut H, l: &str, turun: f32| {
        let r = h.get_by_label_contains(l).rect();
        let i = h.render().unwrap();
        let q = i.get_pixel(r.center().x as u32 + 9, (r.top() + r.height() * turun) as u32).0;
        [q[0] as i32, q[1] as i32, q[2] as i32]
    };
    // Tukar merah dan biru, supaya LUT mudah dikenali.
    let lut = dir("media").join("tukar.cube");
    std::fs::write(&lut, "LUT_3D_SIZE 2\n0 0 0\n0 0 1\n0 1 0\n0 1 1\n1 0 0\n1 0 1\n1 1 0\n1 1 1\n").unwrap();
    let periksa = |h: &mut H, apa: &str| {
        shot(h, "warna-gambar-kecil");
        h.run_steps(20);
        let p = h.state().p.clone();
        let q = px(&cancut::export::Renderer::new(&p, &h.state().lib.clone(), 640, 360).unwrap().still(ticks(0.5)).unwrap(), 640, 340, 180);
        for (l, turun) in [("Pratinjau", 0.5), ("Klip 01", 0.5), ("Node 01", 0.35), ("Node 02", 0.35)] {
            let a = tengah(h, l, turun);
            println!("{apa} {l}: {a:?} mesin {q:?}");
            assert!(near(a, q, 4), "{apa} {l}: layar {a:?}, mesin ekspor {q:?}");
        }
        q
    };
    let awal = periksa(&mut h, "awal");
    let set = |v: serde_json::Value| Command::SetClip { clip: c, set: serde_json::from_value(v).unwrap() };
    h.state_mut().run(set(serde_json::json!({"color": {"brightness": 0.3}})));
    let terang = periksa(&mut h, "dasar");
    assert!(!near(awal, terang, 10), "{awal:?} {terang:?}");
    h.state_mut().run(set(serde_json::json!({"lut": {"path": lut, "amount": 1.0}})));
    let tukar = periksa(&mut h, "lut");
    assert!(tukar[2] > tukar[0] + 40, "{tukar:?}");

    // Simpan, tutup, buka lagi: rangkaian dan gambarnya sama.
    let r = h.get_by_label("Roda Gain").rect().center();
    drag(&mut h, r, r + vec2(-20.0, 10.0));
    let lama = h.state().p.clone();
    let f = cancut::store::project_path(&d.join("data"), &lama.id);
    until(&mut h, "tersimpan", |_| cancut::store::load_file(&f).is_ok_and(|p| p == *lama));
    let sebelum = tengah(&mut h, "Pratinjau", 0.5);
    drop(h);
    let mut h = buka(&d);
    click(&mut h, "Pulihkan");
    assert_eq!(*h.state().p, *lama);
    // Pilihan layar Warna ikut diingat.
    h.state_mut().seek(ticks(0.5));
    until(&mut h, "layar Warna terbuka lagi", |h| h.query_by_label("Node 02").is_some());
    h.run_steps(20);
    let q = tengah(&mut h, "Pratinjau", 0.5);
    assert!(near(sebelum, q, 2), "{sebelum:?} {q:?}");

    // Kembali ke layar Edit dengan scopes mati: tidak ada gambar yang disalin dari GPU.
    click(&mut h, "Halaman Edit");
    h.run_steps(5);
    let n = h.state().scopes().0;
    for t in 1..8 {
        h.state_mut().seek(ticks(t as f64 * 0.2));
        h.run_steps(3);
    }
    assert_eq!(h.state().scopes().0, n);
}

/// Tombol ulang memutar klip terpilih dari awal lagi saat sampai di ujungnya.
#[test]
fn layar_warna_mengulang_klip() {
    let d = fresh("warna-ulang");
    let mut h = start_sized(&d, vec2(1600.0, 900.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    project_with(&mut h, &[sync_clip(320, 180, 30, 4)]);
    let m = h.state().p.media[0].id;
    for i in 0..2 {
        h.state_mut().run(Command::AddClip { media: m, track: None, start: Some(i as f64), src_in: Some(0.0), src_out: Some(1.0) });
    }
    h.state_mut().buka_warna(true);
    h.run_steps(3);
    click_part(&mut h, "Klip 01");
    click(&mut h, "Ulangi klip");
    h.state_mut().seek(ticks(0.7));
    h.state_mut().toggle_play();
    let (mut balik, mut lalu, mulai) = (0, ticks(0.7), Instant::now());
    while mulai.elapsed() < Duration::from_secs(20) && balik < 2 {
        h.step();
        let kini = h.state().playhead;
        assert!(kini < ticks(1.4), "melewati klip: {}", secs(kini));
        balik += (kini + ticks(0.3) < lalu) as u32;
        lalu = kini;
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(balik, 2, "klip tidak diulang");
    click(&mut h, "Berhenti");
}

/// Pengukur, dijalankan dengan sengaja: waktu tiap gambar layar saat roda digeser.
#[test]
#[ignore]
fn ukur_menggeser_roda() {
    let d = fresh("warna-ukur");
    let mut h = start_sized(&d, vec2(1920.0, 1080.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    project_with(&mut h, &[sync_clip(1920, 1080, 30, 6)]);
    let m = h.state().p.media[0].id;
    for i in 0..17 {
        h.state_mut().run(Command::AddClip { media: m, track: None, start: Some(i as f64), src_in: Some(0.0), src_out: Some(1.0) });
    }
    h.state_mut().seek(ticks(0.5));
    h.state_mut().buka_warna(true);
    until(&mut h, "scopes terisi", |h| h.state().scopes().1.is_some());
    for i in 0..2 {
        click(&mut h, ["Tambah node serial", "Tambah node paralel"][i]);
    }
    h.run_steps(60);
    let catat = |apa: &str, h: &mut H, gerak: bool| {
        let q = h.get_by_label("Roda Gamma").rect().center();
        let mut v: Vec<f64> = vec![];
        if gerak {
            h.event(Event::PointerMoved(q));
            h.event(Event::PointerButton { pos: q, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
            h.step();
        }
        for i in 0..200 {
            if gerak {
                h.event(Event::PointerMoved(q + 30.0 * eframe::egui::Vec2::angled(i as f32 * 0.13)));
            }
            let t = Instant::now();
            h.step();
            v.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        if gerak {
            h.event(Event::PointerButton { pos: q, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            h.step();
        }
        v.sort_by(f64::total_cmp);
        println!("{apa}: tengah {:.1} ms, 95% {:.1} ms, terlama {:.1} ms", v[100], v[190], v[199]);
    };
    catat("diam", &mut h, false);
    catat("roda digeser", &mut h, true);
    catat("roda digeser lagi", &mut h, true);
}

/// Dinyalakan dari panel di layar HP, lalu AI luar mengedit proyek yang sedang terlihat.
#[test]
fn mcp_dari_panel() {
    let d = fresh("mcp");
    let mut h = start_sized(&d, vec2(412.0, 860.0), Account::with(Server::at("http://127.0.0.1:9"), "", |_| Ok(())));
    project_with(&mut h, &[sync_clip(320, 180, 30, 4)]);
    h.state_mut().tab = cancut::ui::Tab::Agent;
    h.state_mut().sheet = Some(cancut::ui::Sheet::Tools);
    h.run_steps(5);
    open(&mut h, "Hubungkan AI luar (MCP)");
    assert!(!h.state().mcp_nyala(), "mati sampai dinyalakan");
    reach(&mut h, "Izinkan AI luar mengedit");
    assert!(h.state().mcp_nyala());
    h.run_steps(5);
    use egui_kittest::kittest::NodeT;
    let kunci = h.get_by_label_contains("Kunci: ").accesskit_node().value().or(h.get_by_label_contains("Kunci: ").accesskit_node().label()).unwrap().trim_start_matches("Kunci: ").to_string();
    h.get_by_label_contains("Kunci: ").scroll_to_me();
    h.run_steps(8);
    shot(&mut h, "mcp-hp");
    let t = std::thread::spawn(move || {
        let k = mcp::Klien { port: cancut::mcp::PORT, kunci };
        k.salam("claude-code");
        let m = k.alat("get_project", serde_json::json!({})).unwrap()["media"][0]["media"].clone();
        k.edit(serde_json::json!([{"cmd": "add_clip", "media": m, "start": 0}, {"cmd": "add_text", "text": "Dari AI", "start": 0.0, "duration": 3.0}])).unwrap()
    });
    until(&mut h, "edit dari luar", |h| h.state().p.clips().count() == 2);
    h.state_mut().sheet = None;
    until(&mut h, "kabar", |h| h.query_by_label_contains("claude-code mengerjakan 2 perintah edit").is_some());
    assert_eq!(t.join().unwrap()["applied"], 2);
    shot(&mut h, "mcp-hasil");
}
