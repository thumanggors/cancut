//! Penyedia AI: Anthropic, OpenAI, Gemini, OpenRouter, server lokal, dan CLI resmi berlangganan.
use crate::media::{spawn, tail};
use crate::secrets;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provider {
    ClaudeCli,
    CodexCli,
    Anthropic,
    OpenAi,
    Gemini,
    OpenRouter,
    Local,
}
use Provider::*;
impl Provider {
    pub const ALL: [Provider; 7] = [ClaudeCli, CodexCli, Anthropic, OpenAi, Gemini, OpenRouter, Local];
    pub fn id(self) -> &'static str {
        match self {
            ClaudeCli => "claude_cli",
            CodexCli => "codex_cli",
            Anthropic => "anthropic",
            OpenAi => "openai",
            Gemini => "gemini",
            OpenRouter => "openrouter",
            Local => "local",
        }
    }
    pub fn from_id(s: &str) -> Provider {
        Self::ALL.into_iter().find(|p| p.id() == s).unwrap_or(ClaudeCli)
    }
    pub fn label(self) -> &'static str {
        match self {
            ClaudeCli => "Claude Code (langganan)",
            CodexCli => "Codex (langganan)",
            Anthropic => "Anthropic (API key)",
            OpenAi => "OpenAI (API key)",
            Gemini => "Gemini (API key)",
            OpenRouter => "OpenRouter (API key)",
            Local => "Server lokal",
        }
    }
    pub fn is_cli(self) -> bool {
        matches!(self, ClaudeCli | CodexCli)
    }
    pub fn needs_key(self) -> bool {
        !self.is_cli() && self != Local
    }
    fn receiver(self) -> &'static str {
        match self {
            ClaudeCli | Anthropic => "Anthropic",
            CodexCli | OpenAi => "OpenAI",
            Gemini => "Google",
            OpenRouter => "OpenRouter dan penyedia model yang dipilih",
            Local => "server lokal Anda",
        }
    }
    pub fn default_model(self) -> &'static str {
        match self {
            ClaudeCli | CodexCli | Local => "",
            Anthropic => "claude-opus-5-6",
            OpenAi => "gpt-5.6-terra",
            Gemini => "gemini-3.8-flash",
            OpenRouter => "anthropic/claude-sonnet-5.6",
        }
    }
    fn base(self, local: &str) -> String {
        // Hanya di versi uji: di versi rilis, kunci tidak boleh bisa dibelokkan ke alamat lain.
        if cfg!(debug_assertions)
            && let Ok(u) = std::env::var(format!("CANCUT_{}_URL", self.id().to_uppercase()))
        {
            return u;
        }
        match self {
            Anthropic => "https://api.anthropic.com/v1".into(),
            OpenAi => "https://api.openai.com/v1".into(),
            Gemini => "https://generativelanguage.googleapis.com/v1beta/openai".into(),
            OpenRouter => "https://openrouter.ai/api/v1".into(),
            _ => local.trim_end_matches('/').to_string(),
        }
    }
}

#[derive(Clone)]
pub struct Client {
    pub provider: Provider,
    pub model: String,
    pub local_url: String,
}
#[derive(Clone, Debug)]
pub struct Message {
    pub user: bool,
    pub text: String,
    /// JPEG; hanya diisi setelah pengguna mengizinkan.
    pub images: Vec<Vec<u8>>,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
}

pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { A[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    s
}

/// Pengalihan tidak diikuti, supaya kunci dan isi percakapan tidak pindah ke alamat lain.
fn http(url: &str) -> ureq::Agent {
    ureq::Agent::config_builder().https_only(url.starts_with("https://")).max_redirects(0).http_status_as_error(false).timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(600))).build().into()
}
fn send(url: &str, headers: &[(&str, String)], body: Option<&Value>) -> Result<Value> {
    let a = http(url);
    let r = match body {
        Some(b) => {
            let mut q = a.post(url);
            for (k, v) in headers {
                q = q.header(*k, v);
            }
            q.send_json(b)
        }
        None => {
            let mut q = a.get(url);
            for (k, v) in headers {
                q = q.header(*k, v);
            }
            q.call()
        }
    };
    let mut r = r.map_err(|e| anyhow!("Tidak bisa terhubung: {e}"))?;
    let st = r.status().as_u16();
    let txt = r.body_mut().with_config().limit(50 << 20).read_to_string().unwrap_or_default();
    let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
    if !(200..300).contains(&st) {
        let e = v.pointer("/error/message").or_else(|| v.pointer("/0/error/message")).and_then(|m| m.as_str()).unwrap_or("").to_string();
        bail!(
            "{}{}",
            match st {
                401 | 403 => "API key ditolak. Periksa lagi kuncinya.",
                404 => "Model atau alamat tidak ditemukan.",
                402 => "Saldo tidak cukup.",
                429 => "Batas pemakaian tercapai. Coba lagi nanti.",
                300..=399 => "Server mengalihkan ke alamat lain. Isi langsung alamat tujuannya.",
                500.. => "Layanan AI sedang bermasalah.",
                _ => "Permintaan ditolak.",
            },
            if e.is_empty() { format!(" ({st})") } else { format!(" ({st}: {e})") }
        );
    }
    if v.is_null() {
        bail!("Jawaban server tidak bisa dibaca");
    }
    Ok(v)
}

/// Server dari sebuah alamat (skema, host, port), dan apakah server itu ada di perangkat ini sendiri.
fn origin(url: &str) -> Option<(String, bool)> {
    let u: ureq::http::Uri = url.trim().parse().ok()?;
    let host = u.host()?;
    let here = host.eq_ignore_ascii_case("localhost") || host.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok_and(|i| i.is_loopback());
    let at = u.authority()?.as_str().rsplit('@').next()?.to_ascii_lowercase();
    Some((format!("{}://{at}", u.scheme_str()?), here))
}
/// Kunci server lokal disimpan bersama alamatnya ("<server> <kunci>") dan hanya berlaku untuk server itu.
fn bound(saved: &str, url: &str) -> Option<String> {
    let (at, key) = saved.split_once(' ')?;
    (origin(url)?.0 == at).then(|| key.to_string())
}
fn models_url(provider: Provider, base: &str) -> String {
    if provider == Gemini {
        format!("{base}/models")
    } else {
        format!("{base}/models?limit=1000")
    }
}

impl Client {
    /// Kunci tersimpan untuk penyedia ini; untuk server lokal, hanya bila alamatnya masih sama.
    pub fn key(&self) -> Option<String> {
        let k = secrets::load(self.provider.id())?;
        if self.provider == Local { bound(&k, &self.local_url) } else { Some(k) }
    }
    pub fn save_key(&self, key: &str) -> Result<()> {
        if self.provider != Local {
            return secrets::save(self.provider.id(), key);
        }
        let (at, here) = origin(&self.local_url).context("Alamat server tidak valid")?;
        if !here && !at.starts_with("https://") {
            bail!("API key hanya bisa dipakai lewat https://, kecuali servernya di perangkat ini");
        }
        secrets::save(self.provider.id(), &format!("{at} {}", key.trim()))
    }
    /// Siapa yang menerima data, untuk ditampilkan saat meminta izin.
    pub fn receiver(&self) -> String {
        match origin(&self.local_url) {
            Some((at, false)) if self.provider == Local => format!("server {at}"),
            _ => self.provider.receiver().into(),
        }
    }
    fn headers(&self) -> Result<Vec<(&'static str, String)>> {
        let key = self.key();
        if self.provider.needs_key() && key.is_none() {
            bail!("API key {} belum diisi", self.provider.label());
        }
        Ok(match (self.provider, key) {
            (Anthropic, Some(k)) => vec![("x-api-key", k), ("anthropic-version", "2023-06-01".into())],
            (_, Some(k)) => vec![("authorization", format!("Bearer {k}"))],
            _ => vec![],
        })
    }
    pub fn models(&self) -> Result<Vec<String>> {
        if self.provider.is_cli() {
            return Ok(vec![]);
        }
        let url = models_url(self.provider, &self.provider.base(&self.local_url));
        let v = send(&url, &self.headers()?, None)?;
        let mut m: Vec<String> = v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()).map(|s| s.trim_start_matches("models/").to_string()).collect();
        m.sort();
        Ok(m)
    }
    /// Kirim percakapan dan terima satu jawaban teks.
    pub fn chat(&self, system: &str, msgs: &[Message], cancel: &AtomicBool) -> Result<(String, Usage)> {
        if self.provider.is_cli() {
            return self.cli(system, msgs, cancel);
        }
        if self.model.is_empty() {
            bail!("Pilih model dulu");
        }
        let base = self.provider.base(&self.local_url);
        let role = |m: &Message| if m.user { "user" } else { "assistant" };
        if self.provider == Anthropic {
            let m: Vec<Value> = msgs
                .iter()
                .map(|m| {
                    let mut c: Vec<Value> = m.images.iter().map(|i| json!({"type":"image","source":{"type":"base64","media_type":"image/jpeg","data":base64(i)}})).collect();
                    c.push(json!({"type":"text","text":m.text}));
                    json!({"role": role(m), "content": c})
                })
                .collect();
            let v = send(&format!("{base}/messages"), &self.headers()?, Some(&json!({"model": self.model, "max_tokens": 16000, "system": system, "messages": m})))?;
            let t: String = v["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
            let u = Usage { input: v["usage"]["input_tokens"].as_u64().unwrap_or(0), output: v["usage"]["output_tokens"].as_u64().unwrap_or(0) };
            if t.is_empty() {
                bail!("AI tidak memberi jawaban ({})", v["stop_reason"].as_str().unwrap_or("kosong"));
            }
            return Ok((t, u));
        }
        let mut m = vec![json!({"role":"system","content":system})];
        m.extend(msgs.iter().map(|m| {
            if m.images.is_empty() {
                return json!({"role": role(m), "content": m.text});
            }
            let mut c = vec![json!({"type":"text","text":m.text})];
            c.extend(m.images.iter().map(|i| json!({"type":"image_url","image_url":{"url":format!("data:image/jpeg;base64,{}", base64(i))}})));
            json!({"role": role(m), "content": c})
        }));
        let v = send(&format!("{base}/chat/completions"), &self.headers()?, Some(&json!({"model": self.model, "messages": m, "stream": false})))?;
        let t = v.pointer("/choices/0/message/content").and_then(|c| c.as_str()).unwrap_or("").to_string();
        if t.is_empty() {
            bail!("AI tidak memberi jawaban");
        }
        Ok((t, Usage { input: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0), output: v["usage"]["completion_tokens"].as_u64().unwrap_or(0) }))
    }

    /// Lewat program resmi yang sudah login. CanCut tidak pernah membuka file login-nya.
    fn cli(&self, system: &str, msgs: &[Message], cancel: &AtomicBool) -> Result<(String, Usage)> {
        let exe = cli_path(self.provider).ok_or_else(|| anyhow!("{} belum terpasang di komputer ini", self.provider.label()))?;
        // Folder kosong: CLI tidak punya file proyek apa pun untuk dibaca.
        let dir = crate::store::data_dir().join("agent");
        std::fs::create_dir_all(&dir)?;
        let mut c = cli_command(&exe);
        c.current_dir(&dir);
        let out = dir.join(format!("jawaban-{}.txt", crate::store::new_id()));
        if self.provider == ClaudeCli {
            c.args(["-p", "--output-format", "json", "--safe-mode", "--strict-mcp-config", "--no-session-persistence", "--tools", ""]);
        } else {
            c.args(["exec", "--sandbox", "read-only", "--skip-git-repo-check", "--ephemeral", "--ignore-user-config", "--disable", "shell_tool", "--disable", "unified_exec", "--disable", "apps", "--disable", "plugins", "--disable", "hooks", "--color", "never", "-o"]).arg(&out);
        }
        if !self.model.is_empty() {
            c.args(["--model", &self.model]);
        }
        if self.provider == CodexCli {
            c.arg("-");
        }
        let mut prompt = format!("{system}\n\nJangan memakai alat apa pun. Jawab langsung dengan JSON.\n");
        for m in msgs {
            prompt += &format!("\n=== {} ===\n{}\n", if m.user { "PENGGUNA/CANCUT" } else { "JAWABANMU SEBELUMNYA" }, m.text);
        }
        let mut r = spawn(c, true, true)?;
        let mut i = r.input.take().unwrap();
        std::thread::spawn(move || {
            let _ = i.write_all(prompt.as_bytes());
        });
        let mut o = r.output.take().unwrap();
        let rd = std::thread::spawn(move || {
            let mut s = vec![];
            let _ = o.read_to_end(&mut s);
            String::from_utf8_lossy(&s).into_owned()
        });
        let t = std::time::Instant::now();
        while r.child.try_wait()?.is_none() {
            if cancel.load(Relaxed) || t.elapsed() > Duration::from_secs(900) {
                let _ = r.child.kill();
                let _ = r.child.wait();
                bail!(if cancel.load(Relaxed) { "Dibatalkan" } else { "AI terlalu lama menjawab" });
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        let (ok, err) = r.wait()?;
        let text = rd.join().unwrap_or_default();
        if self.provider == CodexCli {
            let a = std::fs::read_to_string(&out).unwrap_or_default();
            let _ = std::fs::remove_file(&out);
            if !ok || a.trim().is_empty() {
                bail!("Codex gagal menjawab. Pastikan sudah login dengan perintah \"codex login\". {}", tail(&err));
            }
            return Ok((a, Usage::default()));
        }
        let v: Value = serde_json::from_str(text.trim()).map_err(|_| anyhow!("Claude Code gagal menjawab. Pastikan sudah login. {}", tail(&format!("{err}\n{text}"))))?;
        let a = v["result"].as_str().unwrap_or("").to_string();
        if !ok || v["is_error"].as_bool() == Some(true) || a.is_empty() {
            bail!("Claude Code: {}", if a.is_empty() { tail(&err) } else { a });
        }
        let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
        Ok((a, Usage { input: n("input_tokens") + n("cache_read_input_tokens") + n("cache_creation_input_tokens"), output: n("output_tokens") }))
    }
}

fn cli_command(exe: &PathBuf) -> Command {
    let mut c = Command::new(exe);
    crate::media::background(&mut c);
    // Pakai langganan yang sudah login, bukan API key dari lingkungan.
    for k in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "OPENAI_API_KEY", "CODEX_API_KEY", "CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        c.env_remove(k);
    }
    c
}
pub fn cli_path(p: Provider) -> Option<PathBuf> {
    let name = if p == ClaudeCli { "claude" } else { "codex" };
    if cfg!(debug_assertions)
        && let Ok(x) = std::env::var(format!("CANCUT_{}_EXE", name.to_uppercase()))
    {
        return Some(x.into());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).flat_map(|d| ["exe", "cmd"].map(|e| d.join(format!("{name}.{e}")))).find(|f| cfg!(windows) && f.is_file())
}
/// Tanya CLI-nya sendiri apakah sudah login. Hanya jawaban ya/tidak yang dipakai.
pub fn cli_logged_in(p: Provider) -> Result<bool> {
    let exe = cli_path(p).context("Belum terpasang")?;
    let mut c = cli_command(&exe);
    c.args(if p == ClaudeCli { ["auth", "status"] } else { ["login", "status"] });
    let mut r = spawn(c, false, true)?;
    let mut s = String::new();
    let _ = r.output.take().unwrap().read_to_string(&mut s);
    let ok = r.wait()?.0;
    Ok(ok && !s.replace(' ', "").contains("\"loggedIn\":false"))
}

// ---------- Harga ----------

/// Daftar harga publik OpenRouter (USD per token): masuk, keluar. Tidak mengirim data pengguna.
fn prices() -> &'static Mutex<Option<HashMap<String, (f64, f64)>>> {
    static P: OnceLock<Mutex<Option<HashMap<String, (f64, f64)>>>> = OnceLock::new();
    P.get_or_init(Default::default)
}
fn norm(s: &str) -> String {
    s.rsplit('/').next().unwrap_or(s).to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}
pub fn parse_prices(v: &Value) -> HashMap<String, (f64, f64)> {
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let f = |k: &str| m["pricing"][k].as_str()?.parse::<f64>().ok().filter(|v| *v >= 0.0);
            Some((norm(m["id"].as_str()?), (f("prompt")?, f("completion")?)))
        })
        .collect()
}
pub fn load_prices() -> Result<()> {
    if prices().lock().unwrap().is_some() {
        return Ok(());
    }
    let v = send(&format!("{}/models", OpenRouter.base("")), &[], None)?;
    *prices().lock().unwrap() = Some(parse_prices(&v));
    Ok(())
}
impl Client {
    /// Harga per token bila diketahui. Tidak pernah ditebak.
    pub fn price(&self) -> Option<(f64, f64)> {
        let g = prices().lock().unwrap();
        let t = g.as_ref()?;
        let n = norm(&self.model);
        t.get(&n).copied().or_else(|| {
            // Nama dengan tanggal, mis. "...-20251001", cocok ke nama dasarnya.
            let (a, b) = n.rsplit_once('-')?;
            (b.len() == 8 && b.chars().all(|c| c.is_ascii_digit())).then(|| t.get(a).copied()).flatten()
        })
    }
    pub fn cost_text(&self, u: Usage) -> String {
        let tok = format!("±{} token", thousands(u.input + u.output));
        match self.provider {
            ClaudeCli | CodexCli => format!("{tok}, memakai kuota langganan (tanpa biaya API)"),
            Local => format!("{tok}, gratis (server lokal)"),
            _ => match self.price() {
                Some((a, b)) => format!("{tok}, sekitar US${:.3}", (u.input as f64 * a + u.output as f64 * b).max(0.001)),
                None => format!("{tok}, harga model ini tidak diketahui"),
            },
        }
    }
}
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daftar_model_google_tidak_memakai_parameter_limit() {
        assert_eq!(
            models_url(
                Gemini,
                "https://generativelanguage.googleapis.com/v1beta/openai"
            ),
            "https://generativelanguage.googleapis.com/v1beta/openai/models"
        );
        assert_eq!(
            models_url(OpenAi, "https://api.openai.com/v1"),
            "https://api.openai.com/v1/models?limit=1000"
        );
    }

    #[test]
    fn kunci_terikat_ke_servernya() {
        assert_eq!(origin("http://LOCALHOST:11434/v1"), Some(("http://localhost:11434".into(), true)));
        assert_eq!(origin("http://[::1]:80/"), Some(("http://[::1]:80".into(), true)));
        assert_eq!(origin("https://nama@ai.x.id/v1"), Some(("https://ai.x.id".into(), false)));
        assert!(!origin("http://localhost.x.id/v1").unwrap().1 && !origin("http://127.0.0.1@x.id/v1").unwrap().1);
        assert_eq!((origin("bukan alamat"), origin("")), (None, None));
        let saved = "https://ai.x.id kunci";
        assert_eq!(bound(saved, "https://ai.x.id/v2").as_deref(), Some("kunci"));
        for other in ["https://lain.id/v1", "http://ai.x.id/v1", "https://ai.x.id:8443/v1", ""] {
            assert_eq!(bound(saved, other), None, "{other}");
        }
        // Kunci dari versi lama tidak mencatat servernya, jadi harus diisi ulang.
        assert_eq!(bound("kunci-lama", "https://ai.x.id/v1"), None);
        let c = |url: &str| Client { provider: Local, model: String::new(), local_url: url.into() };
        assert_eq!((c("http://127.0.0.1:1/v1").receiver(), c("https://ai.x.id/v1").receiver()), ("server lokal Anda".into(), "server https://ai.x.id".into()));
        assert!(c("http://ai.x.id/v1").save_key("k").is_err());
    }
}
