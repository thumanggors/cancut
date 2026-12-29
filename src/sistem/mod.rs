//! Semua yang berbeda antara Windows, Android, dan Linux berada di folder ini.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::*;
#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use self::android::*;

/// Benar di HP: file dipilih dan disimpan lewat aplikasi, bukan lewat jendela folder.
pub const PONSEL: bool = cfg!(target_os = "android");

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    /// Mis. "id-ID".
    pub language: String,
}
/// Kabar dari sistem yang tiba di luar giliran, misalnya hasil pilih file.
pub enum News {
    /// File yang dipilih; kosong bila dibatalkan.
    Picked(Vec<std::path::PathBuf>),
    /// Izin mikrofon baru saja diberikan (atau ditolak).
    Microphone(bool),
    /// Pesan kesalahan.
    Failed(String),
}
