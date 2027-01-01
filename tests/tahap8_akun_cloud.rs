//! Login Google dan cloud, diuji terhadap tiruan Google di komputer ini.
mod common;
#[path = "common/google.rs"]
mod google;
use cancut::akun::{Account, Client, Server};
use cancut::awan::{Cloud, Sent, sweep};
use cancut::commands::{ClipPatch, Command, NoServices};
use cancut::model::*;
use cancut::store::{Store, load_file, project_path};
use common::*;
use google::{Google, ID, SECRET};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const GO: &dyn Fn() -> bool = &|| false;

fn fresh(name: &str) -> PathBuf {
    let d = dir("awan").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("projects")).unwrap();
    d
}
fn account(g: &Google) -> Account {
    let mut a = Account::with(Server::at(&g.url), "", |u| {
        let u = u.to_string();
        std::thread::spawn(move || Google::browser(&u));
        Ok(())
    });
    a.set_builtin(Client { id: ID.into(), secret: SECRET.into() });
    a
}
/// Satu perangkat yang sudah masuk.
fn device(g: &Google, d: &Path) -> Cloud {
    let a = account(g);
    a.login_browser(GO).unwrap();
    Cloud::new(Arc::new(a), d.into())
}
fn noise(p: &Path, n: usize, seed: u32) {
    let mut x = seed | 1;
    let b: Vec<u8> = (0..n).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; (x >> 9) as u8 }).collect();
    std::fs::write(p, b).unwrap();
}
/// Proyek dengan dua media dan satu LUT di folder `d`.
fn project(d: &Path, id: &str, big: usize) -> Project {
    let (a, b, l) = (d.join("Liburan pantai.mp4"), d.join("musik.mp3"), d.join("warna.cube"));
    noise(&a, big, 7);
    noise(&b, 300_000, 9);
    std::fs::write(&l, "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n").unwrap();
    let mut e = cancut::commands::Editor::new(Project::new(id, "Liburan"));
    for (p, kind) in [(&a, MediaKind::Video), (&b, MediaKind::Audio)] {
        let media = Media { id: 0, path: p.to_string_lossy().into(), name: p.file_name().unwrap().to_string_lossy().into(), kind, duration: 5 * TPS, width: 640, height: 360, fps: 30.0, has_audio: true, hdr: false, size: std::fs::metadata(p).unwrap().len(), mtime: 5, credit: String::new() };
        let m = e.apply(&Command::AddMedia { media }, &NoServices).unwrap()["media"].as_u64().unwrap();
        let c = add(&mut e, m, 0.0, 0.0, 4.0);
        if kind == MediaKind::Video {
            e.apply(&Command::SetClip { clip: c, set: ClipPatch { lut: Some(Some(Lut { path: l.to_string_lossy().into(), amount: 0.8 })), ..Default::default() } }, &NoServices).unwrap();
        }
    }
    let p = Project { id: id.into(), ..(*e.snapshot()).clone() };
    std::fs::write(project_path(d, id), serde_json::to_vec(&p).unwrap()).unwrap();
    p
}
fn same_files(a: &Project, b: &Project) {
    for (x, y) in a.media.iter().zip(&b.media) {
        assert_eq!(hash(x.path.as_ref()), hash(y.path.as_ref()), "{}", x.name);
    }
    let lut = |p: &Project| p.clips().find_map(|c| c.lut.clone()).unwrap();
    assert_eq!(hash(lut(a).path.as_ref()), hash(lut(b).path.as_ref()));
    assert_eq!(lut(b).amount, 0.8);
}

#[test]
fn login_lewat_browser() {
    let g = Google::start();
    let a = account(&g);
    assert!(a.profile().is_none() && a.token().is_err());
    let p = a.login_browser(GO).unwrap();
    assert_eq!((p.name.as_str(), p.email.as_str()), ("Pengguna Uji", "uji@contoh.id"));
    // Izin sementara dipakai ulang, tidak diminta tiap kali.
    let n = g.count("/token");
    assert_eq!(a.token().unwrap(), a.token().unwrap());
    assert_eq!(g.count("/token"), n);
    a.logout().unwrap();
    assert!(a.profile().is_none() && a.token().is_err());
    assert_eq!(g.count("revoke"), 0, "keluar di sini tidak boleh mengeluarkan perangkat lain");
    // Ditolak pengguna, lalu izin penyimpanan tidak dicentang.
    g.lock().deny = true;
    assert!(a.login_browser(GO).unwrap_err().to_string().contains("ditolak"));
    g.lock().deny = false;
    g.lock().no_drive = true;
    assert!(a.login_browser(GO).unwrap_err().to_string().contains("belum dicentang"));
    assert!(a.profile().is_none());
}

#[test]
fn login_menolak_jawaban_palsu_dan_bisa_dibatalkan() {
    let g = Google::start();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut a = Account::with(Server::at(&g.url), "", move |u| Ok(tx.send(u.to_string())?));
    assert!(!a.ready() && a.login_browser(GO).unwrap_err().to_string().contains("belum disiapkan"));
    a.set_builtin(Client { id: ID.into(), secret: SECRET.into() });
    let t = Instant::now();
    let r = a.login_browser(&|| {
        if let Ok(u) = rx.try_recv() {
            // Halaman lain mencoba menyisipkan kodenya sendiri tanpa tanda yang benar.
            let back = u.split("redirect_uri=http%3A%2F%2F").nth(1).unwrap().split('&').next().unwrap().replace("%3A", ":");
            use std::io::{Read, Write};
            for q in ["/?code=JAHAT&state=salah", "/?code=JAHAT", "/favicon.ico"] {
                let mut s = std::net::TcpStream::connect(&back).unwrap();
                write!(s, "GET {q} HTTP/1.1\r\n\r\n").unwrap();
                // Dibaca di utas lain karena login menjawab dari utas ini.
                std::thread::spawn(move || {
                    let mut t = String::new();
                    s.read_to_string(&mut t).unwrap();
                    assert!(t.starts_with("HTTP/1.1 404"));
                });
            }
        }
        t.elapsed() > Duration::from_millis(1200)
    });
    assert!(r.unwrap_err().to_string().contains("Dibatalkan"));
    assert_eq!(g.count("/token"), 0, "kode palsu tidak boleh dipakai");
    a.set_builtin(Client { id: "lain.apps.googleusercontent.com".into(), secret: "x".into() });
    assert!(a.login_code(&|_| (), GO).is_err());
}

#[test]
fn login_dengan_kode_di_hp() {
    let g = Google::start();
    g.lock().waits = 3;
    let a = account(&g);
    let seen = Cell::new(None);
    a.login_code(&|c| seen.set(Some(c)), GO).unwrap();
    let c = seen.take().unwrap();
    assert_eq!((c.code.as_str(), c.url.as_str()), ("GQVQ-JKEC", "https://www.google.com/device"));
    assert_eq!(a.profile().unwrap().email, "uji@contoh.id");
    assert!(g.count("/token") >= 4);
    g.lock().deny = true;
    assert!(a.login_code(&|_| (), GO).unwrap_err().to_string().contains("ditolak"));
    // Login lama tetap berlaku bila yang baru gagal.
    assert!(a.profile().is_some());
    (g.lock().deny, g.lock().waits) = (false, 1000);
}

/// Brankas sistem hanya ada di dalam aplikasinya, jadi di emulator tes ini dilewati.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn login_bertahan_setelah_dibuka_ulang() {
    let g = Google::start();
    let vault = format!("google-tes-{}", std::process::id());
    let open = || Account::with(Server::at(&g.url), &vault, |u| { let u = u.to_string(); std::thread::spawn(move || Google::browser(&u)); Ok(()) });
    let a = open();
    a.set_client(Some(Client { id: ID.into(), secret: SECRET.into() })).unwrap();
    a.login_browser(GO).unwrap();
    drop(a);
    let a = open();
    let r = (a.ready(), a.own_client(), a.profile().map(|p| p.email), a.token().is_ok());
    // Izin dicabut di halaman akun Google: CanCut keluar sendiri dan menjelaskannya.
    g.lock().refresh.clear();
    let b = open();
    let e = b.token().unwrap_err().to_string();
    let after = (b.profile().is_none(), open().profile().is_none());
    a.forget().unwrap();
    assert_eq!(r, (true, true, Some("uji@contoh.id".into()), true));
    assert!(e.contains("berakhir"), "{e}");
    assert_eq!(after, (true, true));
    assert!(!open().ready());
}

#[test]
fn proyek_berpindah_antar_perangkat() {
    let g = Google::start();
    let (da, db) = (fresh("pindah-a"), fresh("pindah-b"));
    let a = device(&g, &da);
    let p = project(&da, "19a-1-0", 20 << 20);
    std::fs::create_dir_all(da.join("sampul")).unwrap();
    std::fs::write(da.join("sampul/19a-1-0.jpg"), b"gambar kecil").unwrap();
    // Sambungan putus dua kali di tengah unggahan, dan izinnya habis: tetap selesai tanpa mengulang dari awal.
    g.lock().drop_put = 2;
    let last = Cell::new(0.0f32);
    assert_eq!(a.upload(&p, false, GO, &|v| { assert!(v >= last.get() - 0.5 && v <= 1.0001); last.set(v) }).unwrap(), Sent::Done);
    assert!(last.get() > 0.999 && a.same(&p));
    let sent = g.lock().uploaded;
    assert!(sent < 24 << 20, "terlalu banyak yang diulang: {sent}");
    let all: Vec<_> = g.lock().files.values().cloned().collect();
    let text = String::from_utf8_lossy(&all.iter().find(|f| f.name == "proyek-19a-1-0").unwrap().data).into_owned();
    assert!(!text.contains(&da.to_string_lossy().replace('\\', "\\\\")) && !text.contains("pindah-a"), "lokasi folder pengguna tidak boleh ikut terkirim");
    // Unggah lagi tanpa perubahan media: hanya proyeknya yang dikirim.
    a.upload(&p, false, GO, &|_| ()).unwrap();
    assert!(g.lock().uploaded - sent < 100_000);

    // Perangkat kedua masuk sendiri dengan akun yang sama.
    let b = device(&g, &db);
    let (items, space) = b.list().unwrap();
    assert_eq!((items.len(), items[0].brief.name.as_str(), items[0].brief.clips), (1, "Liburan", 2));
    assert_eq!(space.unwrap().limit, Some(15_000_000_000));
    assert!(b.covers(&items) && std::fs::read(b.cover_path(&items[0]).unwrap()).unwrap() == b"gambar kecil");
    g.lock().drop_get = 2;
    g.lock().access.clear();
    let f = b.download(&items[0], GO, &|_| ()).unwrap();
    assert!(!project_path(&db, "19a-1-0").exists(), "belum masuk daftar sebelum lengkap");
    let (q, copy) = b.place(f, false).unwrap();
    assert!(!copy && q.id == p.id);
    same_files(&p, &q);
    assert!(q.media.iter().all(|m| m.path.starts_with(&*db.to_string_lossy())));
    assert_eq!(q.media[0].size, 20 << 20);

    // B mengubah dan mengunggah; A yang belum mengubah apa pun langsung mendapat versi B.
    let edit = |d: &Path, name: &str| {
        let mut p = load_file(&project_path(d, "19a-1-0")).unwrap();
        p.name = name.into();
        std::fs::write(project_path(d, "19a-1-0"), serde_json::to_vec(&p).unwrap()).unwrap();
        p
    };
    let r = edit(&db, "Versi HP");
    assert!(!b.same(&r));
    assert_eq!(b.upload(&r, false, GO, &|_| ()).unwrap(), Sent::Done);
    let n = g.count("alt=media");
    let i = a.list().unwrap().0.remove(0);
    let (q, copy) = a.place(a.download(&i, GO, &|_| ()).unwrap(), false).unwrap();
    assert_eq!((copy, q.name.as_str()), (false, "Versi HP"));
    assert_eq!(q.media[0].path, p.media[0].path, "media yang sudah ada dipakai lagi");
    assert_eq!(g.count("alt=media"), n + 1, "hanya proyeknya yang diunduh");

    // Keduanya mengubah: unggahan A ditahan, dan unduhan menjadi salinan.
    b.upload(&edit(&db, "HP lagi"), false, GO, &|_| ()).unwrap();
    let mine = edit(&da, "Versi komputer");
    assert_eq!(a.upload(&mine, false, GO, &|_| ()).unwrap(), Sent::Conflict);
    let i = a.list().unwrap().0.remove(0);
    assert_eq!(i.brief.name, "HP lagi", "yang ditahan tidak boleh mengubah cloud");
    let (q, copy) = a.place(a.download(&i, GO, &|_| ()).unwrap(), false).unwrap();
    assert!(copy && q.id != p.id && q.name == "HP lagi (dari cloud)");
    assert_eq!(load_file(&project_path(&da, "19a-1-0")).unwrap().name, "Versi komputer");
    assert_eq!(a.upload(&mine, true, GO, &|_| ()).unwrap(), Sent::Done);
    let l = a.list().unwrap().0;
    assert_eq!((l.len(), l[0].brief.name.as_str()), (1, "Versi komputer"));
}

#[test]
fn gangguan_dan_file_rusak() {
    let g = Google::start();
    let (da, db) = (fresh("rusak-a"), fresh("rusak-b"));
    let a = device(&g, &da);
    let p = project(&da, "19b-1-0", 12 << 20);
    // Drive penuh.
    g.lock().full = true;
    assert!(format!("{:#}", a.upload(&p, false, GO, &|_| ()).unwrap_err()).contains("penuh"));
    g.lock().full = false;
    // Dibatalkan di tengah: proyeknya tidak pernah tampak setengah jadi.
    g.lock().slow = true;
    let half = Cell::new(false);
    let e = a.upload(&p, false, &|| half.get(), &|v| half.set(v > 0.3)).unwrap_err();
    assert!(format!("{e:#}").contains("Dibatalkan"), "{e:#}");
    g.lock().slow = false;
    assert!(a.list().unwrap().0.is_empty());
    a.upload(&p, false, GO, &|_| ()).unwrap();

    let b = Cloud::new(a.account.clone(), db.clone());
    let i = b.list().unwrap().0.remove(0);
    let stop = Cell::new(false);
    assert!(b.download(&i, &|| stop.get(), &|v| stop.set(v > 0.1)).unwrap_err().to_string().contains("Dibatalkan"));
    // Media diubah di Drive tanpa mengubah ukurannya.
    let key = { let g = g.lock(); g.files.iter().find(|f| f.1.name.starts_with("media-") && f.1.data.len() == 12 << 20).unwrap().0.clone() };
    let good = g.lock().files[&key].clone();
    g.lock().files.get_mut(&key).unwrap().data[99] ^= 1;
    assert!(b.download(&i, GO, &|_| ()).unwrap_err().to_string().contains("rusak"));
    g.lock().files.remove(&key);
    assert!(b.download(&i, GO, &|_| ()).unwrap_err().to_string().contains("tidak ada di cloud"));
    let left: Vec<_> = std::fs::read_dir(db.join("awan")).unwrap().flatten().flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten()).map(|f| f.file_name()).filter(|n| n.to_string_lossy().contains("part") || n.to_string_lossy().contains("Liburan")).collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(!project_path(&db, "19b-1-0").exists());
    g.lock().files.insert(key, good);
    // Proyek jahat: id dan lokasi yang mencoba keluar folder.
    let set = |f: &dyn Fn(&str) -> String| {
        let mut g = g.lock();
        let x = g.files.values_mut().find(|f| f.name.starts_with("proyek-")).unwrap();
        x.data = f(std::str::from_utf8(&x.data).unwrap()).into_bytes();
    };
    let keep = { let g = g.lock(); String::from_utf8(g.files.values().find(|f| f.name.starts_with("proyek-")).unwrap().data.clone()).unwrap() };
    set(&|_| keep.replace("\"id\":\"19b-1-0\"", "\"id\":\"../../jahat\""));
    assert!(b.download(&i, GO, &|_| ()).unwrap_err().to_string().contains("tidak valid"));
    set(&|_| keep.replacen("awan:", "C:/Windows/", 1));
    assert!(b.download(&i, GO, &|_| ()).unwrap_err().to_string().contains("tidak valid"));
    set(&|_| keep.replace("\"cancut\":1", "\"cancut\":2"));
    assert!(b.download(&i, GO, &|_| ()).unwrap_err().to_string().contains("lebih baru"));
    set(&|_| keep.replace("Liburan pantai.mp4", "../../../keluar.mp4"));
    let (q, _) = b.place(b.download(&i, GO, &|_| ()).unwrap(), false).unwrap();
    assert!(q.media.iter().all(|m| Path::new(&m.path).canonicalize().unwrap().starts_with(db.canonicalize().unwrap())));
    // File asal hilang: dijelaskan, tidak diam-diam dilewati.
    std::fs::remove_file(da.join("musik.mp3")).unwrap();
    assert_eq!(a.upload(&p, false, GO, &|_| ()).unwrap(), Sent::Conflict);
    assert!(a.upload(&p, true, GO, &|_| ()).unwrap_err().to_string().contains("musik.mp3 tidak ditemukan"));
}

#[test]
fn hapus_cloud_dan_media_lokal() {
    let g = Google::start();
    let (da, db) = (fresh("hapus-a"), fresh("hapus-b"));
    let a = device(&g, &da);
    let p = project(&da, "19c-1-0", 400_000);
    // Dua proyek memakai media yang sama.
    let q = Project { id: "19c-2-0".into(), name: "Kedua".into(), media: p.media.clone(), ..p.clone() };
    a.upload(&p, false, GO, &|_| ()).unwrap();
    let n = g.lock().uploaded;
    a.upload(&q, false, GO, &|_| ()).unwrap();
    assert!(g.lock().uploaded - n < 100_000, "media yang sama tidak dikirim dua kali");
    let b = Cloud::new(a.account.clone(), db.clone());
    let items = b.list().unwrap().0;
    assert_eq!(items.len(), 2);
    for i in &items {
        b.place(b.download(i, GO, &|_| ()).unwrap(), false).unwrap();
    }
    a.remove(items.iter().find(|i| i.project == p.id).unwrap()).unwrap();
    assert_eq!((g.names("proyek-").len(), g.names("media-").len()), (1, 3));
    a.remove(items.iter().find(|i| i.project == q.id).unwrap()).unwrap();
    assert!(g.lock().files.is_empty());
    // Di perangkat: media unduhan hilang hanya setelah kedua proyek dihapus permanen.
    let s = Store::new(db.clone()).unwrap();
    let count = || std::fs::read_dir(db.join("awan")).map_or(0, |d| d.count());
    for (id, left) in [(&p.id, 3), (&q.id, 0)] {
        s.delete(id).unwrap();
        assert_eq!((sweep(&db), count()), (0, 3), "yang masih di sampah belum dihapus");
        s.purge(id).unwrap();
        sweep(&db);
        assert_eq!(count(), left);
    }
}

#[test]
fn sampah_nama_dan_salinan() {
    let d = fresh("sampah");
    let p = project(&d, "19d-1-0", 1000);
    let s = Store::new(d.clone()).unwrap();
    let id = s.duplicate(&p.id).unwrap();
    s.rename(&id, "Nama baru").unwrap();
    assert_eq!(s.load(&id).unwrap().name, "Nama baru");
    assert_eq!(s.list().len(), 2);
    s.delete(&id).unwrap();
    assert_eq!((s.list().len(), s.trash()[0].name.as_str()), (1, "Nama baru"));
    s.restore(&id).unwrap();
    assert_eq!((s.list().len(), s.trash().len()), (2, 0));
    s.delete(&id).unwrap();
    s.purge(&id).unwrap();
    assert!(s.trash().is_empty() && s.restore(&id).is_err() && s.purge(&id).is_err());
    assert_eq!(s.load(&p.id).unwrap(), p);
}
