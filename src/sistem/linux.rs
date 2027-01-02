//! SEMENTARA: hanya untuk tes di Linux, tidak dikirim.
use super::{News, VoiceInfo};
use anyhow::{Result, bail};
use std::{collections::HashMap, fs::File, path::{Path, PathBuf}, process::{Child, Command}, sync::Mutex, os::fd::OwnedFd};
pub const NAMA: &str = "Linux"; pub const PERANGKAT: &str = "komputer"; pub const IZIN_MIK: &str = "";
pub fn kartu_grafis() -> Vec<(u32, String)> { vec![] }
pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<usize> { std::os::unix::fs::FileExt::read_at(f, b, at) }
pub fn quiet(_: &mut Command) {} pub fn background(_: &mut Command) {}
pub fn program_file(n: &str) -> String { n.into() }
pub fn home() -> Option<PathBuf> { Some("/usr/local".into()) }
pub fn adopt(_: &Child) {}
pub fn pipe() -> Result<(File, File)> { let (r, w) = std::io::pipe()?; Ok((File::from(OwnedFd::from(r)), File::from(OwnedFd::from(w)))) }
pub fn free_bytes(_: &Path) -> Option<u64> { Some(50 << 30) }
pub fn data_dir() -> PathBuf { "/tmp/cancut-data".into() } pub fn cache_dir() -> PathBuf { data_dir().join("cache") } pub fn video_dir() -> PathBuf { data_dir().join("video") }
pub fn ui_fonts() -> [Option<(Vec<u8>, f32)>; 2] { [None, None] }
pub fn load_fonts(_: &mut cosmic_text::fontdb::Database) {} pub fn font(n: &str) -> &str { n }
pub fn pick(_: &str, _: &str, _: &[&str], _: bool) -> Option<Vec<PathBuf>> { None }
pub fn save_as(_: &str, _: &str, _: &str, _: Option<&Path>) -> Option<PathBuf> { None }
pub fn publish(p: &Path) -> Result<String> { Ok(p.display().to_string()) }
pub fn reveal(_: &str) {} pub fn browse(_: &str) -> Result<()> { Ok(()) } pub fn news() -> Vec<News> { vec![] }
pub fn papan_klip(_: &eframe::egui::Context) -> Result<Option<String>> { Ok(None) }
pub fn microphone() -> bool { true } pub fn busy(_: bool) {}
static R: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
pub fn secret_save(n: &str, s: &str) -> Result<()> { R.lock().unwrap().get_or_insert_default().insert(n.into(), s.into()); Ok(()) }
pub fn secret_load(n: &str) -> Option<String> { R.lock().unwrap().as_ref()?.get(n).cloned() }
pub fn secret_delete(n: &str) -> Result<()> { R.lock().unwrap().get_or_insert_default().remove(n); Ok(()) }
pub fn voices() -> Vec<VoiceInfo> { vec![] } pub fn speak(_: &Path, _: &str, _: &str, _: f32) -> Result<()> { bail!("x") }
pub fn install(_: &Path) -> Result<bool> { Ok(false) } pub fn install_on_exit(_: &Path) -> Result<()> { Ok(()) }
