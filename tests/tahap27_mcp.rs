//! Server MCP: AI di luar CanCut membaca dan mengedit proyek yang terbuka.
mod common;
#[path = "common/mcp.rs"]
mod mcp;
use cancut::agent::*;
use cancut::commands::*;
use cancut::mcp::{Layar, Pelayan};
use cancut::model::*;
use common::*;
use mcp::Klien;
use serde_json::json;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Uji {
    a: Arc<Agent>,
    klip: u64,
    s: Pelayan,
    k: Klien,
    simpan: Arc<Mutex<Vec<Arc<Project>>>>,
}
fn layar(nama: &str) -> Layar {
    Layar { terbuka: true, model_suara: "base".into(), bahasa: "id".into(), folder: dir(nama).join("hasil"), ..Default::default() }
}
/// Proyek dengan satu klip 4 detik, dan server di port bebas.
fn siap(nama: &str, l: Layar) -> Uji {
    let mut e = editor();
    let m = import(&mut e, &sync_clip(320, 180, 30, 4));
    let klip = add(&mut e, m, 0.0, 0.0, 4.0);
    let a = Agent::new(Arc::new(Mutex::new(e)), lib(nama));
    let simpan: Arc<Mutex<Vec<Arc<Project>>>> = Default::default();
    let q = simpan.clone();
    let s = Pelayan::mulai(a.clone(), "kunci-uji", false, 0, l, move |p| q.lock().unwrap().push(p)).unwrap();
    let k = Klien { port: s.port, kunci: "kunci-uji".into() };
    Uji { a, klip, s, k, simpan }
}
impl Uji {
    fn p(&self) -> Arc<Project> {
        self.a.editor.lock().unwrap().snapshot()
    }
}
fn tunggu(apa: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(60), "terlalu lama: {apa}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn salam_dan_daftar_alat() {
    let u = siap("mcp-salam", layar("mcp-salam"));
    assert!(u.s.tamu().is_none());
    let r = u.k.salam("claude-code\n\u{7}");
    assert_eq!((r["protocolVersion"].as_str(), r["serverInfo"]["name"].as_str()), (Some("2025-06-18"), Some("cancut")));
    assert_eq!(u.s.tamu().unwrap().nama, "claude-code");
    // Versi yang tidak dikenal dijawab dengan versi terbaru milik server.
    assert_eq!(u.k.minta("initialize", json!({"protocolVersion": "1999-01-01"}))["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(u.k.kirim("", &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})), (202, String::new()));
    assert_eq!(u.k.minta("ping", json!({}))["result"], json!({}));
    let t = u.k.minta("tools/list", json!({}))["result"]["tools"].clone();
    let nama: Vec<&str> = t.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(nama, ["get_project", "list_commands", "edit_timeline", "undo_last_edit", "view_frames", "export_video", "export_status"]);
    assert!(t.as_array().unwrap().iter().all(|t| t["inputSchema"]["type"] == "object" && t["description"].is_string()));
    assert_eq!(u.k.minta("tidak/ada", json!({}))["error"]["code"], -32601);
    assert_eq!(u.k.minta("tools/call", json!({"name": "rm"}))["error"]["code"], -32602);
    let d = u.k.minta("tools/call", json!({"name": "list_commands"}))["result"]["content"][0]["text"].to_string();
    assert!(AGENT_COMMANDS.iter().all(|c| d.contains(c.0)) && d.contains("NAMA FILTER"));
}

#[test]
fn yang_tidak_berhak_ditolak() {
    let u = siap("mcp-tolak", layar("mcp-tolak"));
    let hapus = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "edit_timeline", "arguments": {"commands": [{"cmd": "delete_clips", "clips": [u.klip]}]}}});
    for kunci in ["", "salah", "kunci-uji2", "kunci-uj"] {
        assert_eq!(Klien { port: u.k.port, kunci: kunci.into() }.kirim("", &hapus).0, 401, "{kunci}");
    }
    assert_eq!(u.k.mentah("POST /mcp HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}").0, 401);
    for o in ["https://jahat.example", "null", "http://localhost.jahat.example", "http://127.0.0.1.jahat.example:80"] {
        assert_eq!(u.k.kirim(&format!("Origin: {o}\r\n"), &hapus).0, 403, "{o}");
    }
    assert_eq!(u.p().clips().count(), 1, "tidak ada yang berubah");
    assert_eq!(u.k.kirim("Origin: http://localhost:6274\r\n", &json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).0, 200);
    let k = "Authorization: Bearer kunci-uji\r\n";
    assert_eq!(u.k.mentah(&format!("GET /mcp HTTP/1.1\r\n{k}\r\n")).0, 405);
    assert_eq!(u.k.mentah(&format!("POST /lain HTTP/1.1\r\n{k}Content-Length: 0\r\n\r\n")).0, 404);
    assert_eq!(u.k.mentah(&format!("POST /mcp HTTP/1.1\r\n{k}\r\n")).0, 411);
    assert_eq!(u.k.mentah(&format!("POST /mcp HTTP/1.1\r\n{k}Content-Length: 99999999\r\n\r\n")).0, 413);
    assert_eq!(u.k.mentah(&format!("POST /mcp HTTP/1.1\r\n{k}Content-Length: 3\r\n\r\n{{x}}")).0, 400);
    assert_eq!(u.k.mentah(&format!("POST /mcp HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(20_000))).0, 431);
    assert_eq!(u.k.mentah("sampah\r\n\r\n").0, 400);
    assert_eq!(u.k.kirim("MCP-Protocol-Version: 2099-01-01\r\n", &hapus).0, 400);
    assert_eq!(u.k.kirim("", &json!([hapus])).0, 400);
}

#[test]
fn baca_edit_simpan_urungkan() {
    let u = siap("mcp-edit", layar("mcp-edit"));
    u.k.salam("uji");
    let v = u.k.alat("get_project", json!({})).unwrap();
    let klip: Vec<&serde_json::Value> = v["timeline"]["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).collect();
    assert!(klip.len() == 1 && klip[0]["id"] == u.klip, "{v}");
    assert!(!v.to_string().contains(&u.p().media[0].path), "lokasi file tidak ikut");
    // Yang gagal tidak menghentikan yang lain, dan satu panggilan diurungkan sekaligus.
    let awal = u.p();
    let r = u.k.edit(json!([{"cmd": "split_clip", "clip": u.klip, "at": 2.0}, {"cmd": "move_clip", "clip": 999, "start": 1}, {"cmd": "add_text", "text": "Halo", "start": 0.0, "duration": 2.0}])).unwrap();
    assert_eq!((r["applied"].as_u64(), r["failed"].as_u64()), (Some(2), Some(1)), "{r}");
    assert_eq!(u.p().clips().count(), 3);
    assert_eq!((u.a.phase(), u.s.tamu().unwrap().perintah), (Phase::Idle, 2));
    assert!(Arc::ptr_eq(u.simpan.lock().unwrap().last().unwrap(), &u.p()), "tersimpan tanpa menunggu layar");
    u.k.alat("undo_last_edit", json!({})).unwrap();
    assert_eq!(*u.p(), *awal);
    assert!(u.k.alat("undo_last_edit", json!({})).is_err());
    // Perubahan pengguna sesudah edit AI tidak boleh ikut hilang.
    u.k.edit(json!([{"cmd": "set_clip", "clip": u.klip, "set": {"volume": 0.5}}])).unwrap();
    u.a.editor.lock().unwrap().apply(&Command::Rename { name: "Milik saya".into() }, &NoServices).unwrap();
    assert!(u.k.alat("undo_last_edit", json!({})).unwrap_err().contains("Pengguna"));
    assert_eq!(u.p().name, "Milik saya");
}

#[test]
fn batas_dan_izin() {
    let mut l = layar("mcp-izin");
    l.terbuka = false;
    let u = siap("mcp-izin", l.clone());
    let awal = u.p();
    // Di beranda tidak ada yang bisa dibaca atau diubah.
    assert!(u.k.alat("get_project", json!({})).unwrap_err().contains("Belum ada proyek"));
    assert!(u.k.edit(json!([{"cmd": "delete_clips", "clips": [u.klip]}])).is_err());
    assert!(u.simpan.lock().unwrap().is_empty());
    l.terbuka = true;
    u.s.perbarui(l.clone());
    // Hanya perintah yang terdaftar.
    for c in [json!({"cmd": "remove_media", "media": 1}), json!({"cmd": "rename", "name": "x"}), json!({"cmd": "set_track", "track": 1, "locked": false}), json!({"cmd": "set_clip", "clip": u.klip, "set": {"lut": {"path": "/etc/passwd", "name": "x", "amount": 1.0}}}), json!(5)] {
        let r = u.k.edit(json!([c])).unwrap();
        assert_eq!(r["failed"], 1, "{c} {r}");
    }
    assert!(Arc::ptr_eq(&awal, &u.p()));
    assert!(u.k.edit(json!([])).is_err() && u.k.alat("edit_timeline", json!(null)).is_err());
    assert!(u.k.edit(json!(vec![json!({"cmd": "add_track", "kind": "audio"}); 201])).is_err());
    // Subtitle dan gambar hanya setelah diizinkan.
    u.k.edit(json!([{"cmd": "add_subtitles", "items": [{"start": 0.0, "end": 1.0, "text": "rahasia sekali"}]}])).unwrap();
    assert!(!u.k.alat("get_project", json!({})).unwrap().to_string().contains("rahasia sekali"));
    assert!(u.k.alat("view_frames", json!({"times": [0.5]})).unwrap_err().contains("belum mengizinkan"));
    l.izin.transcript = true;
    u.s.perbarui(l);
    assert!(u.k.alat("get_project", json!({})).unwrap().to_string().contains("rahasia sekali"));
    // Rencana agent yang sedang diperiksa pengguna tidak ditimpa.
    let rencana = Phase::Review(Plan { title: "A".into(), ..Default::default() });
    u.a.state.lock().unwrap().phase = rencana.clone();
    assert!(u.k.edit(json!([{"cmd": "add_track", "kind": "audio"}])).is_err());
    assert_eq!(u.a.phase(), rencana);
}

#[test]
fn dimatikan_menghentikan_pekerjaan() {
    let u = siap("mcp-henti", layar("mcp-henti"));
    u.a.atur_laju(Laju::Pelan);
    let (port, klip) = (u.k.port, u.klip);
    let t = std::thread::spawn(move || Klien { port, kunci: "kunci-uji".into() }.edit(json!([{"cmd": "set_clip", "clip": klip, "set": {"volume": 0.1}}, {"cmd": "set_clip", "clip": klip, "set": {"scale": 2.0}}])));
    tunggu("mulai", || u.s.mengedit() && u.a.langkah().is_some());
    // Satu pekerjaan dalam satu waktu.
    assert!(u.k.edit(json!([{"cmd": "add_track", "kind": "audio"}])).unwrap_err().contains("masih dikerjakan"));
    drop(u.s);
    assert!(t.join().unwrap().unwrap_err().contains("Dihentikan"));
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err(), "portnya ditutup");
    assert_eq!(u.a.editor.lock().unwrap().project().clip(klip).unwrap().transform.scale, 1.0);
    assert!(!u.a.busy() && !u.a.jeda.load(Relaxed));
}

#[test]
fn gambar_dan_ekspor() {
    let mut l = layar("mcp-ekspor");
    l.izin.frames = true;
    let u = siap("mcp-ekspor", l);
    let r = u.k.alat("view_frames", json!({"times": [0.5, 99.0]})).unwrap();
    assert_eq!((r.as_array().unwrap().len(), r[1]["type"].as_str(), r[1]["mimeType"].as_str()), (4, Some("image"), Some("image/jpeg")));
    assert!(r[1]["data"].as_str().unwrap().starts_with("/9j/"));
    assert!(u.k.alat("view_frames", json!({"times": [1, 2, 3, 4, 5]})).is_err());
    assert_eq!(u.k.alat("export_status", json!({})).unwrap()["state"], "none");
    for a in [json!({"size": 123}), json!({"fps": 7}), json!({"size": "besar"})] {
        assert!(u.k.alat("export_video", a).is_err());
    }
    u.k.alat("export_video", json!({"size": 480})).unwrap();
    tunggu("ekspor", || u.k.alat("export_status", json!({})).unwrap()["state"] != "running");
    let s = u.k.alat("export_status", json!({})).unwrap();
    assert_eq!((s["state"].as_str(), s["file"].as_str()), (Some("done"), Some("Tes MCP.mp4")), "{s}");
    let f = dir("mcp-ekspor").join("hasil/Tes MCP.mp4");
    assert_eq!(info(&f)["streams"][0]["height"], 480);
    std::fs::remove_file(f).unwrap();
}
