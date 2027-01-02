//! Klien MCP kecil untuk tes: satu sambungan per permintaan.
#![allow(dead_code)]
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;

pub struct Klien {
    pub port: u16,
    pub kunci: String,
}
impl Klien {
    /// Kirim apa adanya; hasilnya (status, isi).
    pub fn mentah(&self, teks: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.write_all(teks.as_bytes()).unwrap();
        let mut b = String::new();
        s.read_to_string(&mut b).unwrap();
        let (k, isi) = b.split_once("\r\n\r\n").unwrap();
        (k.split(' ').nth(1).unwrap().parse().unwrap(), isi.into())
    }
    pub fn kirim(&self, tambah: &str, v: &Value) -> (u16, String) {
        let b = v.to_string();
        self.mentah(&format!("POST /mcp HTTP/1.1\r\nHost: x\r\nauthorization: Bearer {}\r\nContent-Length: {}\r\n{tambah}\r\n{b}", self.kunci, b.len()))
    }
    pub fn minta(&self, metode: &str, p: Value) -> Value {
        let (s, b) = self.kirim("", &json!({"jsonrpc": "2.0", "id": 1, "method": metode, "params": p}));
        assert_eq!(s, 200, "{b}");
        serde_json::from_str(&b).unwrap()
    }
    pub fn salam(&self, nama: &str) -> Value {
        self.minta("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": nama, "version": "1"}}))["result"].clone()
    }
    /// Pakai satu alat; `Err` bila alatnya menjawab galat.
    pub fn alat(&self, nama: &str, a: Value) -> Result<Value, String> {
        let r = self.minta("tools/call", json!({"name": nama, "arguments": a}))["result"].clone();
        let t = r["content"][0]["text"].as_str().unwrap_or_default();
        if r["isError"] == true { Err(t.into()) } else { Ok(serde_json::from_str(t).unwrap_or(r["content"].clone())) }
    }
    pub fn edit(&self, c: Value) -> Result<Value, String> {
        self.alat("edit_timeline", json!({"commands": c}))
    }
}
