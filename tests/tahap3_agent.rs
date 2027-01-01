mod common;
use cancut::agent::*;
use cancut::llm::*;
use cancut::model::*;
use cancut::secrets;
use common::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Server tiruan yang meniru bentuk API Anthropic dan OpenAI; mencatat permintaan.
fn server(replies: Vec<String>) -> (String, Arc<Mutex<Vec<(String, String, Value)>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        let mut n = 0;
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut head, mut len) = (String::new(), 0);
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
                head += &line;
            }
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            let path = head.split_whitespace().nth(1).unwrap().to_string();
            let text = replies.get(n).cloned().unwrap_or_else(|| r#"{"say":"selesai","commands":[],"done":true}"#.into());
            log.lock().unwrap().push((path.clone(), head, serde_json::from_slice(&b).unwrap_or_default()));
            n += 1;
            let body = if path.ends_with("/messages") {
                json!({"content":[{"type":"text","text":text}],"usage":{"input_tokens":100,"output_tokens":20}})
            } else {
                json!({"choices":[{"message":{"role":"assistant","content":text}}],"usage":{"prompt_tokens":100,"completion_tokens":20}})
            }
            .to_string();
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    (url, seen)
}
fn until(a: &Agent, f: impl Fn(&Phase) -> bool) -> Phase {
    let t = Instant::now();
    loop {
        let p = a.phase();
        if f(&p) {
            return p;
        }
        assert!(t.elapsed() < Duration::from_secs(60), "terlalu lama: {p:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn setup(name: &str) -> (Arc<Agent>, u64) {
    let mut e = editor();
    let m = import(&mut e, &sync_clip(320, 180, 30, 4));
    let l = lib(name);
    (Agent::new(Arc::new(Mutex::new(e)), l), m)
}
fn task(provider: Provider, url: &str, consent: Consent) -> Arc<Task> {
    Arc::new(Task { client: Client { provider, model: "model-uji".into(), local_url: url.into() }, idea: "Video pembuka singkat".into(), consent, speech_model: "base".into(), language: "id".into() })
}

#[test]
fn ide_rencana_setuju_kerja_undo() {
    let (a, m) = setup("agent-alur");
    let plan = r#"Baik, ini rencananya:
```json
{"title":"Pembuka","script":"Bagian 1: angka bergerak.","steps":["Taruh klip","Tambah judul"],"duration":3,"notes":""}
```"#;
    let work1 = json!({"say":"Menyusun klip","commands":[
        {"cmd":"set_canvas","ratio":"9:16"},
        {"cmd":"add_clip","media":m,"start":0,"in":0,"out":3},
        {"cmd":"add_text","text":"Halo","start":0,"duration":2},
        {"cmd":"remove_media","media":m},
        {"cmd":"rename","name":"diretas"},
        {"cmd":"split_clip","clip":9999,"at":1}
    ],"done":true})
    .to_string();
    let (url, seen) = server(vec![plan.into(), work1, "bukan json".into(), json!({"say":"Video siap.","commands":[],"done":true}).to_string()]);
    let t = task(Provider::Local, &url, Consent::default());
    a.start_plan(t.clone());
    let Phase::Review(p) = until(&a, |p| !matches!(p, Phase::Planning)) else { panic!("{:?}", a.phase()) };
    assert_eq!(p.steps.len(), 2);
    // Belum disetujui: timeline harus masih kosong.
    assert_eq!(a.editor.lock().unwrap().project().clips().count(), 0);
    let depth = a.editor.lock().unwrap().undo_depth();
    a.approve(t, p);
    let end = until(&a, |p| matches!(p, Phase::Done(_) | Phase::Failed(_)));
    assert_eq!(end, Phase::Done("Video siap.".into()));
    {
        let e = a.editor.lock().unwrap();
        assert_eq!(e.project().ratio, Ratio::Tall);
        assert_eq!(e.project().clips().count(), 2);
        // Perintah di luar daftar ditolak: media dan nama proyek tetap.
        assert_eq!(e.project().media.len(), 1);
        assert_eq!(e.project().name, "Tes");
    }
    let bad: Vec<String> = a.state.lock().unwrap().log.iter().filter(|l| !l.ok).map(|l| l.text.clone()).collect();
    assert!(bad.iter().filter(|b| b.contains("tidak terdaftar")).count() == 2 && bad.len() == 3, "{bad:?}");
    assert_eq!(a.state.lock().unwrap().usage, Usage { input: 400, output: 80 });
    // Tiap perintah satu langkah undo, dan bisa dibatalkan sekaligus.
    assert_eq!(a.editor.lock().unwrap().undo_depth(), depth + 3);
    a.undo_all();
    assert_eq!(a.editor.lock().unwrap().project().clips().count(), 0);
    assert_eq!(a.editor.lock().unwrap().undo_depth(), depth);
    // Tanpa izin: tidak ada gambar, transkrip, maupun lokasi file yang dikirim.
    for (_, _, b) in seen.lock().unwrap().iter() {
        let s = b.to_string();
        assert!(!s.contains("image_url") && !s.contains("\"transcript\\\"") && !s.contains("target"), "{s}");
    }
}

#[test]
fn izin_gambar_dan_format_anthropic() {
    let (a, _) = setup("agent-izin");
    let p = a.editor.lock().unwrap().snapshot();
    a.lib.wait_proxy(&a.lib.asset(&p.media[0]), &Default::default()).unwrap();
    let (url, seen) = server(vec![r#"{"title":"A","script":"B","steps":["C"]}"#.into()]);
    // Server tiruan memakai nama kunci uji tersendiri, bukan kunci pengguna.
    unsafe { std::env::set_var("CANCUT_ANTHROPIC_URL", &url) };
    if secrets::load("anthropic").is_some() {
        println!("dilewati: sudah ada API key asli di komputer ini");
        return;
    }
    a.start_plan(task(Provider::Anthropic, "", Consent { transcript: false, frames: true }));
    let Phase::Failed(e) = until(&a, |p| !matches!(p, Phase::Planning)) else { panic!() };
    assert!(e.contains("belum diisi"), "{e}");
    assert!(seen.lock().unwrap().is_empty(), "tidak boleh mengirim apa pun tanpa kunci");
    let (url, seen) = server(vec![r#"{"title":"A","script":"B","steps":["C"]}"#.into()]);
    a.start_plan(task(Provider::Local, &url, Consent { transcript: false, frames: true }));
    assert!(matches!(until(&a, |p| !matches!(p, Phase::Planning)), Phase::Review(_)));
    let s = seen.lock().unwrap();
    assert_eq!(s[0].2["messages"][1]["content"].as_array().unwrap().iter().filter(|c| c["type"] == "image_url").count(), 2);
}

#[test]
fn kunci_di_credential_manager() {
    let n = format!("uji-{}", std::process::id());
    assert_eq!(secrets::load(&n), None);
    secrets::save(&n, "  rahasia-123 ").unwrap();
    assert_eq!(secrets::load(&n).as_deref(), Some("rahasia-123"));
    secrets::delete(&n).unwrap();
    assert_eq!(secrets::load(&n), None);
    secrets::delete(&n).unwrap();
}

#[test]
fn langganan_lewat_cli_resmi() {
    // Program tiruan yang meniru keluaran `claude -p --output-format json`.
    let d = dir("cli");
    #[cfg(windows)]
    let f = {
        let f = d.join("claude.cmd");
        std::fs::write(&f, "@echo off\r\nmore > nul\r\necho {\"is_error\":false,\"result\":\"{\\\"title\\\":\\\"T\\\",\\\"script\\\":\\\"S\\\",\\\"steps\\\":[\\\"x\\\"]}\",\"usage\":{\"input_tokens\":7,\"output_tokens\":3}}\r\n").unwrap();
        f
    };
    #[cfg(not(windows))]
    let f = {
        use std::os::unix::fs::PermissionsExt;
        let f = d.join("claude");
        std::fs::write(&f, "#!/bin/sh\ncat >/dev/null\nprintf '%s\\n' '{\"is_error\":false,\"result\":\"{\\\"title\\\":\\\"T\\\",\\\"script\\\":\\\"S\\\",\\\"steps\\\":[\\\"x\\\"]}\",\"usage\":{\"input_tokens\":7,\"output_tokens\":3}}'\n").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        f
    };
    unsafe { std::env::set_var("CANCUT_CLAUDE_EXE", &f) };
    unsafe { std::env::set_var("CANCUT_DATA", d.join("data")) };
    let c = Client { provider: Provider::ClaudeCli, model: String::new(), local_url: String::new() };
    let (t, u) = c.chat("sistem", &[Message { user: true, text: "hai".into(), images: vec![] }], &Default::default()).unwrap();
    assert_eq!(extract_json(&t).unwrap()["title"], "T");
    assert_eq!(u, Usage { input: 7, output: 3 });
}

#[test]
fn hening_subtitle_dan_biaya() {
    let (a, m) = setup("agent-hening");
    let p = a.editor.lock().unwrap().snapshot();
    let asset = a.lib.asset(&p.media[0]);
    a.lib.wait_ready(&asset, &Default::default()).unwrap();
    // Bunyi hanya 0,1 dtk di detik 1, 2, 3: sisanya dibuang.
    *asset.transcript.write().unwrap() = Some(Arc::new(vec![(ticks(0.95), ticks(1.15), "satu".into()), (ticks(2.0), ticks(2.1), "dua".into())]));
    let t = task(Provider::Local, "http://127.0.0.1:9", Consent::default());
    let id = a.execute(&t, &[json!({"cmd":"add_clip","media":m})]).unwrap()[0]["result"]["clip"].as_u64().unwrap();
    let r = a.execute(&t, &[json!({"cmd":"remove_silence","clip":id,"min_silence":0.3}), json!({"cmd":"auto_subtitle"})]).unwrap();
    assert!(r.iter().all(|r| r["ok"] == true), "{r:?}");
    let p = a.editor.lock().unwrap().snapshot();
    let v: Vec<&Clip> = p.tracks.iter().find(|t| t.kind == TrackKind::Video).unwrap().clips.iter().collect();
    assert_eq!(v.len(), 3, "{v:?}");
    assert!(p.duration() < ticks(1.3), "{}", secs(p.duration()));
    assert!(v.windows(2).all(|w| w[1].start - w[0].end() < TPS / 60));
    let subs: Vec<&str> = p.clips().filter_map(|c| c.text()).map(|t| t.text.as_str()).collect();
    assert_eq!(subs, ["satu", "dua"]);
    // Subtitle berisi ucapan, jadi teksnya hanya sampai ke AI bila diizinkan.
    let told = |transcript| describe_timeline(&p, Consent { transcript, frames: false }).to_string();
    assert!(!told(false).contains("satu") && told(false).contains("(subtitle)") && told(true).contains("satu"));
    // Agent tidak boleh menunjuk file di perangkat pengguna.
    for c in [json!({"cmd":"set_clip","clip":id,"set":{"lut":{"path":"C:/x.cube","amount":1.0}}}), json!({"cmd":"add_adjustment","set":{"lut":{"path":"C:/x.cube","amount":1.0}}})] {
        assert!(cancut::commands::parse_agent_command(&c).unwrap_err().to_string().contains("LUT"));
    }
    assert!(cancut::commands::parse_agent_command(&json!({"cmd":"set_clip","clip":id,"set":{"lut":null}})).is_ok());
    // Biaya: hanya memakai harga yang memang diketahui.
    let h = parse_prices(&json!({"data":[{"id":"anthropic/claude-opus-5.6","pricing":{"prompt":"0.000004","completion":"0.00002"}}]}));
    assert_eq!(h["claude-opus-5-6"], (0.000004, 0.00002));
    let c = Client { provider: Provider::Anthropic, model: "model-rahasia".into(), local_url: String::new() };
    assert!(c.cost_text(Usage { input: 1000, output: 10 }).contains("tidak diketahui"));
    assert_eq!(base64(b"halo!"), "aGFsbyE=");
}

/// Memakai kuota langganan sungguhan, jadi hanya dijalankan bila diminta: cargo test --test tahap3_agent -- --ignored
#[test]
#[ignore]
fn langganan_claude_sungguhan() {
    let (a, _) = setup("agent-claude");
    let mut t = Arc::into_inner(task(Provider::ClaudeCli, "", Consent::default())).unwrap();
    t.client.model = Provider::ClaudeCli.default_model().into();
    t.idea = "Video pembuka 3 detik dari klip uji, judul \"Halo\" di awal, lalu menghilang perlahan.".into();
    let t = Arc::new(t);
    a.start_plan(t.clone());
    let wait = |f: &dyn Fn(&Phase) -> bool| {
        let s = Instant::now();
        while !f(&a.phase()) {
            assert!(s.elapsed() < Duration::from_secs(240), "terlalu lama");
            std::thread::sleep(Duration::from_millis(100));
        }
        a.phase()
    };
    let p = match wait(&|p| !matches!(p, Phase::Planning)) {
        Phase::Review(p) => p,
        x => panic!("{x:?}"),
    };
    println!("  rencana: {} / {:?}", p.title, p.steps);
    a.approve(t, p);
    let end = wait(&|p| matches!(p, Phase::Done(_) | Phase::Failed(_)));
    for l in &a.state.lock().unwrap().log {
        println!("  {} {}", if l.ok { "ok" } else { "GAGAL" }, l.text);
    }
    println!("  akhir: {end:?} pemakaian {:?}", a.state.lock().unwrap().usage);
    assert!(matches!(end, Phase::Done(_)));
    let e = a.editor.lock().unwrap();
    assert!(e.project().clips().any(|c| c.media_id().is_some()) && e.project().clips().any(|c| c.text().is_some()));
}
